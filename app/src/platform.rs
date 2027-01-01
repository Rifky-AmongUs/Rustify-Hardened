//! Platform primitives: COM STA lifetime, the blocking message loop,
//! timers, the single-instance mutex, and window restore/focus.
//!
//! Self-contained by design: this module does not depend on any other
//! crate module. All Win32 interaction lives behind SAFETY-annotated
//! raw blocks stating the invariant each call relies on.

use std::sync::OnceLock;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WPARAM,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, FindWindowW, GetMessageW, IsIconic, IsWindow, KillTimer, PostMessageW,
    PostQuitMessage, RegisterWindowMessageW, SetForegroundWindow, SetTimer, ShowWindow,
    TranslateMessage, MSG, SW_RESTORE, SW_SHOW,
};

/// Registered window message used to ask the running (primary) instance to
/// restore/show itself. A second launch `PostMessageW`s this to the primary
/// window instead of `ShowWindow`ing it across processes: a hidden-to-tray
/// window must run its full visibility/memory restore sequence on its own
/// STA thread (WebView2 COM objects are thread-affine), which a cross-process
/// `ShowWindow` cannot do. The primary handles it in its `WndProc` (see
/// `window.rs`, which matches on the value returned here).
pub fn restore_message_id() -> u32 {
    static RESTORE_MESSAGE: OnceLock<u32> = OnceLock::new();
    *RESTORE_MESSAGE.get_or_init(|| {
        // SAFETY: `w!(...)` is a static null-terminated wide literal; the
        // returned id (0 on failure) is stable process-wide and identical in
        // every process that registers the same string.
        unsafe { RegisterWindowMessageW(w!("Rustify.RestoreInstance")) }
    })
}

/// Registered window message used internally to ask our own main window
/// to latch quit (tray "Quit" path: the authoritative latch lives in
/// `MainWindow`, reachable only from its `WndProc` on the STA thread).
/// `window.rs` matches on this id and invokes the `quit_requested`
/// handler installed by `app.rs`.
pub fn quit_message_id() -> u32 {
    static QUIT_MESSAGE: OnceLock<u32> = OnceLock::new();
    *QUIT_MESSAGE.get_or_init(|| {
        // SAFETY: `w!(...)` is a static null-terminated wide literal; the
        // returned id (0 on failure) is stable process-wide.
        unsafe { RegisterWindowMessageW(w!("Rustify.QuitInstance")) }
    })
}

/// Ask the running primary instance (found by window class) to restore
/// itself by posting [`restore_message_id`] to it. Best-effort: returns
/// `false` when no primary window was found or the post failed, in which
/// case the caller should fall back to [`restore_and_focus`].
pub fn request_existing_instance_restore() -> bool {
    // SAFETY: `w!("RustifyMainWindow")` is a static null-terminated class
    // name; null title matches any title. Class, not title: the title
    // carries the version, and a newer build must still find an older
    // running instance (and vice versa).
    let existing = (unsafe { FindWindowW(w!("RustifyMainWindow"), PCWSTR::null()) }).unwrap_or_default();
    if existing.0.is_null() {
        return false;
    }
    let message_id = restore_message_id();
    if message_id == 0 {
        return false;
    }
    // SAFETY: `existing` was just returned by FindWindowW for the primary
    // instance; PostMessageW only queues the message (no dereference of Rust
    // memory) and fails cleanly if the window vanished in the race window.
    unsafe { PostMessageW(Some(existing), message_id, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// RAII guard for COM initialization in STA mode on the calling thread.
///
/// `CoInitializeEx` with `COINIT_APARTMENTTHREADED` must be paired with
/// exactly one `CoUninitialize` on the same thread, which `Drop` performs
/// when (and only when) initialization succeeded.
pub struct ComStaGuard {
    initialized: bool,
}

impl ComStaGuard {
    /// Initialize COM as STA (`COINIT_APARTMENTTHREADED`) on this thread.
    ///
    /// Both `S_OK` and `S_FALSE` are success (`HRESULT::is_ok()`) and both
    /// require a matching `CoUninitialize`, so both set `initialized`.
    /// Failure HRESULTs (including `RPC_E_CHANGED_MODE` when the thread is
    /// already MTA) propagate as `Err` with `initialized == false`, so no
    /// `CoUninitialize` will be issued for a failed initialization.
    pub fn init() -> Result<Self, windows::core::Error> {
        // SAFETY: pvReserved=None per contract; STA flag valid; HRESULT checked before marking initialized.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_ok() {
            Ok(Self { initialized: true })
        } else {
            Err(windows::core::Error::from_hresult(hr))
        }
    }
}

impl Drop for ComStaGuard {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: Paired with successful init on this thread; exactly one call, at drop on same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Run the pure blocking message loop for the calling thread.
///
/// Blocks in `GetMessageW` with no polling, sleeping, or spinning, so the
/// thread consumes 0% CPU while idle. Exits when `GetMessageW` returns 0
/// (`WM_QUIT` retrieved) or -1 (error), and returns the `WM_QUIT` exit
/// code carried in `msg.wParam` as `i32`.
pub fn run_message_loop() -> i32 {
    let mut msg = MSG::default();
    loop {
        // SAFETY: msg owned by this fn for loop duration; hwnd=None reads this thread's STA queue.
        let result = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if result.0 == 0 || result.0 == -1 {
            break;
        }
        // SAFETY: msg filled by successful GetMessageW above, still owned by this fn; call only reads it.
        let _ = unsafe { TranslateMessage(&msg) };
        // SAFETY: msg filled by successful GetMessageW above, still owned by this fn; call only reads it.
        let _ = unsafe { DispatchMessageW(&msg) };
    }
    msg.wParam.0 as i32
}

/// Ask the calling thread's message loop to quit with exit code 0.
/// Tray Quit fallback when the window latch cannot be reached.
pub fn request_quit() {
    // SAFETY: Posts WM_QUIT to calling thread's queue; this app's loop runs on the calling thread.
    unsafe { PostQuitMessage(0) };
}

/// Arm a timer that delivers `WM_TIMER` to `hwnd`'s window procedure.
///
/// Returns `true` on success (`SetTimer` returned a non-zero timer ID).
#[allow(dead_code)] // Phase 3 memory-policy timers.
pub fn set_timer(hwnd: HWND, id: usize, elapsed_ms: u32) -> bool {
    // SAFETY: hwnd is the live main window; a None TIMERPROC means default WM_TIMER delivery to its proc.
    let timer_id = unsafe { SetTimer(Some(hwnd), id, elapsed_ms, None) };
    timer_id != 0
}

/// Disarm the timer identified by `id` on `hwnd`. Result is ignored.
#[allow(dead_code)] // Phase 3 memory-policy timers.
pub fn kill_timer(hwnd: HWND, id: usize) {
    // SAFETY: hwnd is the live main window; killing a nonexistent timer is a Win32 no-op.
    let _ = unsafe { KillTimer(Some(hwnd), id) };
}

/// Owning wrapper for a named-mutex `HANDLE`; closed exactly once on drop.
pub struct MutexHandle(HANDLE);

#[allow(dead_code)] // `handle()` is part of the Phase 4 tray/restore surface.
impl MutexHandle {
    /// Return the raw handle. The caller must not close it independently;
    /// ownership stays with this wrapper.
    pub fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for MutexHandle {
    fn drop(&mut self) {
        // SAFETY: Handle created by CreateMutexW in acquire_single_instance, owned solely here, closed once at drop.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Outcome of attempting to become the single running instance.
#[allow(dead_code)] // The `Primary` handle is held for lifetime, not read.
pub enum SingleInstance {
    /// This process created the mutex and owns the instance.
    Primary(MutexHandle),
    /// Another instance already owns the mutex. The `HWND` is the existing
    /// main window found by title, or the default (null) handle if the
    /// window could not be found (rare race); callers must tolerate a null
    /// handle, which `restore_and_focus` treats as a no-op.
    Existing(HWND),
}

/// Acquire the single-instance token named `Local\Rustify.SingleInstance`.
///
/// The mutex name is the upstream name and must not change. On success,
/// `GetLastError() == ERROR_ALREADY_EXISTS` distinguishes a duplicate
/// instance from the primary one that created the mutex. Creation failure
/// propagates as `Err`; the caller logs it and proceeds without a token.
pub fn acquire_single_instance() -> Result<SingleInstance, windows::core::Error> {
    // SAFETY: None attributes = default security; w!(...) is a valid NUL-terminated wide name for the call.
    let handle = unsafe { CreateMutexW(None, true, w!("Local\\Rustify.SingleInstance")) }?;
    // Captured immediately after `CreateMutexW` returns, before any other
    // Win32 call can overwrite the thread's last-error code.
    // SAFETY: GetLastError only reads the thread-local last-error value; captured immediately after CreateMutexW above, before any other Win32 call.
    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_exists {
        // Close the duplicate handle instead of leaking it for the life of
        // this process: wrapping and dropping it closes it exactly once.
        drop(MutexHandle(handle));
        // SAFETY: w!(...) is a valid NUL-terminated class name; null title
        // matches any title (the title carries the version, see above).
        let existing = unsafe { FindWindowW(w!("RustifyMainWindow"), PCWSTR::null()) }.unwrap_or_default();
        // NOTE: kept for parity; the caller prefers
        // `request_existing_instance_restore` (posted message) and only
        // falls back to `restore_and_focus(existing)` when posting fails.
        Ok(SingleInstance::Existing(existing))
    } else {
        Ok(SingleInstance::Primary(MutexHandle(handle)))
    }
}

/// Bring an existing window to the foreground, restoring it if minimized.
///
/// No-op for a null `hwnd` (existing instance whose window was not found).
/// Best-effort only: `SetForegroundWindow` may fail due to Windows
/// foreground restrictions when called from a different process/thread.
pub fn restore_and_focus(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    // SAFETY: hwnd non-null (checked above); IsWindow only queries validity and is safe on any handle value.
    let is_window = unsafe { IsWindow(Some(hwnd)) }.as_bool();
    if !is_window {
        return;
    }
    // SAFETY: hwnd passed IsWindow check above; nothing between the check and this call destroys it.
    let is_iconic = unsafe { IsIconic(hwnd) }.as_bool();
    if is_iconic {
        // SAFETY: hwnd is valid and iconic, so SW_RESTORE restores it from minimized state.
        let _ = unsafe { ShowWindow(hwnd, SW_RESTORE) };
    } else {
        // SAFETY: hwnd is valid and non-iconic, so SW_SHOW makes it visible.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
    }
    // SAFETY: hwnd valid (checked above); foreground activation is best-effort, result ignored.
    let _ = unsafe { SetForegroundWindow(hwnd) };
}
