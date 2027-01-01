//! Application wiring: startup sequence, single-instance handling, the
//! quit-latch, and ownership of the COM guard / instance token / WebView2
//! host for the process lifetime.
//!
//! Phase 3: native window + WebView2 host + memory policy. The tray
//! (`tray.rs`, Phase 4) will enter through `Core::request_quit` and the
//! restore message; until then the window is the only surface (close hides
//! to tray exactly as locked, `WM_ENDSESSION` quits, quit exits).
//!
//! Threading: everything (window proc, WebView2 callbacks, timers) runs on
//! the single STA UI thread. `Core` is therefore `Rc`-shared among
//! callbacks with a `RefCell<TrimPolicy>` and `Cell` scalars — no locks, no
//! aliasing tricks. The borrow rule is: never hold the policy
//! borrow while calling into WebView2/window code; event handlers first
//! compute the policy action (borrow released), then apply it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, CW_USEDEFAULT, SW_HIDE, SW_SHOW};

use crate::config;
use crate::logging;
use crate::memory::{self, MemoryAction, TrimPolicy};
use crate::platform::{self, SingleInstance};
use crate::tray::{TrayCallbacks, TrayIcon};
use crate::webview::{self, WebViewConfig, WebViewHost};
use crate::window::{
    MainWindow, WindowEvents, APPCOMMAND_BROWSER_BACKWARD, APPCOMMAND_BROWSER_FORWARD,
};

fn deadline_ms(deadline: Instant) -> u32 {
    deadline
        .checked_duration_since(Instant::now())
        .map(|d| (d.as_millis() as u64).clamp(1, u32::MAX as u64) as u32)
        .unwrap_or(1)
}

/// Shared state behind the window/WebView2 callbacks (STA thread only).
struct Core {
    data_dir: std::path::PathBuf,
    policy: RefCell<TrimPolicy>,
    webview: RefCell<Option<WebViewHost>>,
    /// Tray icon (v4). Set once at startup; dropped before loop exit so
    /// `NIM_DELETE` removes it cleanly. `RefCell` only because callbacks
    /// capture `Rc<Core>` and tray handling needs `&TrayIcon`. (Quit
    /// behaviour: tray Quit in `run()` sets the mirror latch, then asks the
    /// window to latch via a posted `WM_CLOSE`-equivalent quit path —
    /// see `tray_quit` note in `run()`.)
    tray: RefCell<Option<TrayIcon>>,
    /// Main-window handle, filled in right after creation (callbacks only
    /// ever fire afterwards, on the STA thread).
    hwnd: Cell<HWND>,
    /// Whether *we* currently consider the window hidden-to-tray. Tracked
    /// explicitly because `WM_SHOWWINDOW` needs to know whether a show is a
    /// restore (run the wake sequence) or already visible (no-op).
    hidden: Cell<bool>,
    /// Quit-latch mirror. The authoritative latch lives in `MainWindow`
    /// (`window.rs`); this mirror lets callbacks created before the window
    /// exists (and the WebView2 audio callback) gate timers identically.
    /// Set together with the window latch by `request_quit`/session-end.
    quit_latched: Cell<bool>,
    /// Shared handle to the `MainWindow` (STA-thread only), installed in
    /// `run()` right after creation so navigation/shell callbacks can
    /// issue window commands (fullscreen maximize/restore). `Rc<RefCell<…>>`
    /// because callbacks capture `Rc<Core>` clones.
    window_cell: Rc<RefCell<Option<MainWindow>>>,
    /// True when page fullscreen maximized the window (so leaving
    /// fullscreen restores it; a window the user maximized themselves
    /// stays maximized).
    fullscreen_maximized: Cell<bool>,
    /// Quit watchdog armed (single-shot).
    quit_watchdog_armed: Cell<bool>,
}

impl Core {
    fn new(data_dir: std::path::PathBuf) -> Self {
        Self {
            data_dir,
            policy: RefCell::new(TrimPolicy::new()),
            webview: RefCell::new(None),
            tray: RefCell::new(None),
            hwnd: Cell::new(HWND::default()),
            hidden: Cell::new(false),
            quit_latched: Cell::new(false),
            window_cell: Rc::new(RefCell::new(None)),
            fullscreen_maximized: Cell::new(false),
            quit_watchdog_armed: Cell::new(false),
        }
    }

    fn hwnd(&self) -> HWND {
        self.hwnd.get()
    }

    fn with_webview<T>(&self, f: impl FnOnce(&WebViewHost) -> T) -> Option<T> {
        let guard = self.webview.borrow();
        guard.as_ref().map(f)
    }

    fn set_webview(&self, host: WebViewHost) {
        *self.webview.borrow_mut() = Some(host);
    }

    /// (Re)arm or cancel the memory-policy timer from the current deadline.
    /// No-op (after killing) once quit was requested: timers must never be
    /// able to fire — and thereby appear to override the quit — afterwards.
    fn rearm_timer(&self) {
        let hwnd = self.hwnd();
        if hwnd.0.is_null() {
            return;
        }
        if self.quit_latched.get() {
            platform::kill_timer(hwnd, memory::TIMER_ID);
            return;
        }
        match self.policy.borrow().next_deadline() {
            Some(deadline) => {
                platform::set_timer(hwnd, memory::TIMER_ID, deadline_ms(deadline));
            }
            None => platform::kill_timer(hwnd, memory::TIMER_ID),
        }
    }

    fn apply_action(&self, action: MemoryAction) {
        match action {
            MemoryAction::None => {}
            MemoryAction::Park => {
                if self.with_webview(|host| host.park()).is_some() {
                    logging::log("memory=park (policy)");
                }
            }
            MemoryAction::Wake => {
                if self.with_webview(|host| host.wake()).is_some() {
                    logging::log("memory=wake (policy)");
                }
            }
        }
    }

    /// Quit entry point (tray Quit; session-end below). Sets the quit
    /// latch FIRST — mirror here and (via `window.request_quit()` in the
    /// caller that owns `MainWindow`, same STA thread immediately after) —
    /// kills the policy timer, and only then tears down. Single-shot:
    /// repeat calls are no-ops, so timers/events can never block exit once
    /// quit was requested. This ordering is the Phase 4 lock-in: latch ->
    /// kill timers -> save -> post quit.
    fn request_quit(&self) {
        if self.quit_latched.replace(true) {
            return;
        }
        logging::log("quit_requested");
        let hwnd = self.hwnd();
        if !hwnd.0.is_null() {
            platform::kill_timer(hwnd, memory::TIMER_ID);
        }
    }

    /// Tray "Quit": latch first (mirror + kill timer), persist placement,
    /// then latch the window + post quit directly (see body). Ordering
    /// guarantee: latch (mirror) happens before any `PostQuitMessage`,
    /// so no timer can fire in between.
    fn tray_quit(&self) {
        // Latch first (mirror + kill timer), persist placement, then quit
        // directly on this STA thread. This used to post an internal
        // message and let the window proc post WM_QUIT; Rifky's 1 Jan
        // 2027 test showed tray Quit not exiting, and the roundtrip was
        // an unnecessary failure point between the menu click and
        // PostQuitMessage. Core owns the window via `window_cell` now,
        // so latch the window itself here; if that borrow is somehow
        // held, PostQuitMessage alone still ends the loop.
        self.request_quit();
        let hwnd = self.hwnd();
        if !hwnd.0.is_null() {
            config::save_window_state(hwnd, &self.data_dir);
        }
        // Remove the tray icon now if we can (the quit click usually
        // arrives while the tray borrow is held by the message handler,
        // so this is best-effort; process exit cleans up regardless).
        if let Ok(mut tray) = self.tray.try_borrow_mut() {
            drop(tray.take());
        }
        self.arm_quit_watchdog();
        match self.window_cell.try_borrow_mut() {
            Ok(mut guard) => match guard.as_mut() {
                Some(window) => window.request_quit(),
                None => platform::request_quit(),
            },
            Err(_) => platform::request_quit(),
        }
        logging::log("tray_quit_posted");
    }

    /// Full AGENTS hide sequence from `WM_CLOSE`: save placement ->
    /// `ShowWindow(SW_HIDE)` -> `put_IsVisible(FALSE)` ->
    /// `MemoryUsageTargetLevel(LOW)`. The last three are exactly
    /// `WebViewHost::hide_to_tray`. Placement is saved first (upstream
    /// behaviour; must happen while the window is still placed).
    fn hide_to_tray(&self) {
        let hwnd = self.hwnd();
        logging::log("close_button_hidden");
        config::save_window_state(hwnd, &self.data_dir);
        self.policy.borrow_mut().on_hidden();
        self.hidden.set(true);
        if self.with_webview(|host| host.hide_to_tray(hwnd)).is_none() {
            // WebView2 not ready/failed: still hide the window so close
            // never leaves a zombie window behind.
            // SAFETY: `hwnd` is our own main window (stored at creation);
            // hiding it has no precondition.
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        self.rearm_timer();
    }

    /// Full AGENTS restore sequence (explicit `NORMAL` ->
    /// `put_IsVisible(TRUE)` -> show), via the restore message or
    /// `WM_SHOWWINDOW`. Idempotent when already visible: policy only wakes
    /// when parked, and the COM sequence is harmless to repeat.
    /// Minimized windows need `SW_RESTORE` (`SW_SHOW` alone does not
    /// un-minimize) — e.g. after taskbar minimize or a future minimize
    /// command; this pre-dates Task 2 and is fixed independently.
    fn restore(&self) {
        let hwnd = self.hwnd();
        let action = self.policy.borrow_mut().on_shown(Instant::now());
        self.apply_action(action);
        self.hidden.set(false);
        if self.with_webview(|host| host.restore(hwnd)).is_none() {
            // SAFETY: same main-window invariant as the hide fallback.
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SW_RESTORE};
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
            }
        }
        self.rearm_timer();
    }

    fn on_timer(&self, hwnd: HWND, id: usize) {
        if id != memory::TIMER_ID {
            return;
        }
        if self.quit_latched.get() {
            platform::kill_timer(hwnd, id);
            return;
        }
        let action = self.policy.borrow_mut().poll(Instant::now());
        if action != MemoryAction::None {
            self.apply_action(action);
        }
        self.rearm_timer();
    }

    fn on_audio_changed(&self, playing: bool) {
        let action = self
            .policy
            .borrow_mut()
            .on_audio_changed(Instant::now(), playing);
        self.apply_action(action);
        logging::log(format!(
            "audio={}",
            if playing { "playing" } else { "paused" }
        ));
        self.rearm_timer();
    }

    fn on_page_loaded(&self) {
        self.policy.borrow_mut().on_page_loaded(Instant::now());
        self.rearm_timer();
    }

    /// Guarantee process exit after Quit. Clean teardown (message loop
    /// exit, tray removal, COM release) normally finishes in well under
    /// a second, but Rifky's testing showed intermittent quits where the
    /// process lingered and a relaunch resurrected the half-dead window
    /// via single-instance. Placement is already saved and the tray
    /// icon removal attempted before this is armed, so a forced exit
    /// loses nothing. 2s is far beyond clean teardown, short enough
    /// that a hung quit still feels instant.
    fn arm_quit_watchdog(&self) {
        if self.quit_watchdog_armed.replace(true) {
            return;
        }
        logging::log("quit_watchdog_armed timeout_ms=2000");
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(2000));
            // Still alive: teardown hung somewhere (loop, controller or
            // COM release). Exit unconditionally.
            std::process::exit(0);
        });
    }

    /// Page fullscreen (Spotify fullscreen button): maximize the host
    /// window around the fullscreen element; restore on exit only if
    /// we were the ones who maximized it.
    fn on_fullscreen_changed(&self, fullscreen: bool) {
        let guard = self.window_cell.borrow();
        let Some(win) = guard.as_ref() else {
            return;
        };
        if fullscreen && !win.is_maximized() {
            win.maximize();
            self.fullscreen_maximized.set(true);
        } else if !fullscreen && self.fullscreen_maximized.replace(false) {
            win.restore_window();
        }
    }

    fn on_session_ending(&self) {
        logging::log("session_ending");
        // Latch first (kills timers), then persist placement. The window
        // proc itself posts WM_QUIT right after this handler returns.
        self.request_quit();
        let hwnd = self.hwnd();
        if !hwnd.0.is_null() {
            config::save_window_state(hwnd, &self.data_dir);
        }
        // Remove the tray icon now if we can (the quit click usually
        // arrives while the tray borrow is held by the message handler,
        // so this is best-effort; process exit cleans up regardless).
        if let Ok(mut tray) = self.tray.try_borrow_mut() {
            drop(tray.take());
        }
        self.arm_quit_watchdog();
    }

    /// Route a tray callback message to the installed tray icon.
    /// Returns `true` when consumed (skip `DefWindowProcW`).
    fn on_tray_message(
        &self,
        msg: u32,
        wparam: windows::Win32::Foundation::WPARAM,
        lparam: windows::Win32::Foundation::LPARAM,
    ) -> bool {
        let guard = self.tray.borrow();
        match guard.as_ref() {
            Some(tray) => tray.handle_message(msg, wparam, lparam),
            None => false,
        }
    }
}

pub fn run() -> i32 {
    let data_dir = config::default_data_dir();
    logging::init(&data_dir.join("rustify.log"));
    logging::log(format!(
        "start pid={} version={} data_dir={}",
        std::process::id(),
        env!("CARGO_PKG_VERSION"),
        data_dir.display()
    ));
    // Window config is loaded after the single-instance check below:
    // a second launch only asks the primary to restore itself and
    // exits, so it should not pay for config IO first.
    // Single instance (Phase 2, verified): a second launch asks the primary
    // to restore itself via posted message — so the WebView2 restore
    // sequence runs on the primary's STA thread — and exits 0. The direct
    // cross-process ShowWindow fallback only fires if posting fails
    // (window-only restore, no COM sequence).
    let instance = match platform::acquire_single_instance() {
        Ok(SingleInstance::Existing(hwnd)) => {
            logging::log("another instance is already running");
            if !platform::request_existing_instance_restore() {
                platform::restore_and_focus(hwnd);
            }
            return 0;
        }
        Ok(token @ SingleInstance::Primary(_)) => Some(token),
        Err(error) => {
            logging::log(format!("single_instance_error={error}"));
            None
        }
    };

    // Register the inter-instance messages up front so their IDs are
    // stable (non-zero) before the first WndProc dispatch; `window.rs`
    // matches on these values and a 0 sentinel would alias WM_NULL.
    let _ = platform::restore_message_id();
    let _ = platform::quit_message_id();

    let window_config = config::load(&data_dir);

    let com_guard = match platform::ComStaGuard::init() {
        Ok(guard) => guard,
        Err(error) => {
            logging::log(format!("com_init_error={error}"));
            return 1;
        }
    };

    let core = Rc::new(Core::new(data_dir.clone()));

    // --- Window event handlers (STA thread only) ------------------------
    let events = {
        let c = core.clone();
        let bounds_core = core.clone();
        let close_core = core.clone();
        let shown_core = core.clone();
        let timer_core = core.clone();
        let restore_core = core.clone();
        let session_core = core.clone();
        let tray_core = core.clone();
        let app_command_core = core.clone();
        let _ = c; // (single owner below; kept clones are explicit)
        WindowEvents {
            bounds_changed: Some(Box::new(move |width: i32, height: i32| {
                bounds_core.with_webview(|host| host.set_bounds(width, height));
            })),
            close_requested: Some(Box::new(move |_hwnd: HWND| {
                close_core.hide_to_tray();
            })),
            shown: Some(Box::new(move |_hwnd: HWND| {
                // WM_SHOWWINDOW (wParam != 0 in window.rs): only a real
                // restore (we think we're hidden) runs the wake sequence.
                if shown_core.hidden.get() {
                    shown_core.restore();
                }
            })),
            timer: Some(Box::new(move |hwnd: HWND, id: usize| {
                if id == webview::ENV_RECREATE_TIMER_ID {
                    if let Some(host) = timer_core.webview.borrow().as_ref() {
                        webview::on_env_recreate_timer(host);
                    }
                    return;
                }
                timer_core.on_timer(hwnd, id);
            })),
            session_ending: Some(Box::new(move |_hwnd: HWND| {
                session_core.on_session_ending();
            })),
            restore_requested: Some(Box::new(move |_hwnd: HWND| {
                restore_core.restore();
            })),
            tray_message: Some(Box::new(
                move |_hwnd: HWND,
                      msg: u32,
                      wparam: windows::Win32::Foundation::WPARAM,
                      lparam: windows::Win32::Foundation::LPARAM| {
                    tray_core.on_tray_message(msg, wparam, lparam)
                },
            )),
            app_command: Some(Box::new(move |command: u16| {
                // Mouse back/forward buttons: same history navigation
                // as Alt+Left/Right in the webview accelerator handler.
                // Consumed only when navigation was actually issued.
                match command {
                    APPCOMMAND_BROWSER_BACKWARD => app_command_core
                        .with_webview(|host| host.go_back())
                        .unwrap_or(false),
                    APPCOMMAND_BROWSER_FORWARD => app_command_core
                        .with_webview(|host| host.go_forward())
                        .unwrap_or(false),
                    _ => false,
                }
            })),
            quit_requested: {
                let qc = core.clone();
                Some(Box::new(move |_hwnd: HWND| {
                    // Mirror latch here; the authoritative MainWindow latch
                    // is set by `window.rs` right after this handler.
                    qc.request_quit();
                }))
            },
        }
    };

    let (x, y) = window_config
        .position
        .unwrap_or((CW_USEDEFAULT, CW_USEDEFAULT));
    let window = match MainWindow::new(
        events,
        x,
        y,
        window_config.width,
        window_config.height,
        window_config.maximized,
    ) {
        Ok(window) => window,
        Err(error) => {
            logging::log(format!("window_create_error={error}"));
            return 1;
        }
    };
    core.hwnd.set(window.hwnd());
    *core.window_cell.borrow_mut() = Some(window);

    // --- WebView2 host ---------------------------------------------------
    let browser_arguments = webview::BROWSER_ARGUMENTS.to_string();
    logging::log(format!("browser_args={browser_arguments}"));

    // DevTools are permanently disabled in this fork, in every build
    // profile. There is no bench/CDP feature to re-enable them.
    let devtools_enabled = false;

    let (client_w, client_h) = {
        let guard = core.window_cell.borrow();
        guard.as_ref().expect("window installed").client_size()
    };

    let audio_core = core.clone();
    let loaded_core = core.clone();
    let fullscreen_core = core.clone();
    let host_config = WebViewConfig {
        user_data_folder: data_dir.join("WebView2"),
        browser_arguments,
        devtools_enabled,
        start_url: webview::START_URL.to_string(),
        initial_bounds: (client_w.max(1), client_h.max(1)),
        on_audio_changed: Rc::new(move |playing: bool| {
            audio_core.on_audio_changed(playing);
        }),
        on_page_loaded: Rc::new(move || {
            loaded_core.on_page_loaded();
        }),
        on_fullscreen_changed: Rc::new(move |fullscreen: bool| {
            fullscreen_core.on_fullscreen_changed(fullscreen);
        }),
    };

    let host = match WebViewHost::new(core.hwnd(), host_config) {
        Ok(host) => host,
        Err(error) => {
            logging::log(format!("webview_host_error={error}"));
            return 1;
        }
    };
    core.set_webview(host);

    // Show the window before installing the tray icon: environment
    // creation is already running async, and Shell_NotifyIcon can block
    // briefly, so the user sees the window (dark background, no white
    // flash) as early as possible. The message loop is not running yet,
    // so no close-to-tray can be processed before the tray exists.
    {
        let guard = core.window_cell.borrow();
        let win = guard.as_ref().expect("window installed");
        win.show();
    }

    // --- Tray icon (Phase 4) ---------------------------------------------
    // Show -> restore (full sequence) ; Quit -> latch-first (see Core).
    let show_core = core.clone();
    let quit_core = core.clone();
    let tray_callbacks = TrayCallbacks {
        on_show: Rc::new(move || {
            show_core.restore();
        }),
        on_quit: Rc::new(move || {
            quit_core.tray_quit();
        }),
    };
    match TrayIcon::install(core.hwnd(), tray_callbacks) {
        Ok(tray) => {
            *core.tray.borrow_mut() = Some(tray);
            logging::log("tray_installed");
        }
        Err(error) => {
            // Non-fatal: window still works; close still hides (no way back
            // except relaunch-restore, which still works via posted msg).
            logging::log(format!("tray_install_failed={error}"));
        }
    }

    // Black-first-paint fix (other half): if the async controller already
    // completed before the window was shown, its initial bounds/visibility
    // predate the show. Re-assert from a fresh client-rect read now that
    // the window is visible; no-op when the controller isn't ready yet
    // (on_webview_ready asserts instead when it completes).
    core.with_webview(|host| host.assert_visible_bounds());
    {
        let guard = core.window_cell.borrow();
        let win = guard.as_ref().expect("window installed");
        let (width, height) = win.client_size();
        logging::log(format!("window_ready client={width}x{height}"));
    }

    let exit_code = platform::run_message_loop();

    let window = core
        .window_cell
        .borrow_mut()
        .take()
        .expect("window installed");
    if !window.quit_latched() {
        logging::log("message_loop_ended_without_quit_latch");
    }
    // Remove the tray icon before exit (Drop also does NIM_DELETE; explicit
    // take here makes the ordering visible and avoids a ghost icon).
    drop(core.tray.borrow_mut().take());
    config::save_window_state(window.hwnd(), &core.data_dir);
    let _ = instance;
    let _ = com_guard;
    exit_code
}
