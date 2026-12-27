//! Memory-usage policy for the WebView2 host.
//!
//! Adapted from upstream's trim timings (hydrate 30 s, pause-debounce 25 s)
//! with the Phase 3 decisions applied:
//! - Park (`MemoryUsageTargetLevel::LOW`) only when hidden-to-tray or paused
//!   (hydrate counts as paused: no audio has played yet).
//! - Wake (`NORMAL`) on show and on playback start.
//! - **No periodic trim while actively playing.** There is deliberately no
//!   periodic deadline at all: dues exist only while paused, and a play
//!   transition cancels every pending due. (Upstream/Reworked fired an
//!   unconditional 120 s Normal-pulse→Low trim even during playback; the
//!   Phase 0 baseline log shows that behaviour, and it is intentionally
//!   not carried over.)
//!
//! The policy is pure time/event logic (`Instant` passed in) so it is unit
//! testable without a window or WebView. The app drives it from `WM_TIMER`
//! (see `app.rs`): poll on timer fire, re-arm for `next_deadline()`, and
//! never arm a timer once the quit latch is set.

use std::time::{Duration, Instant};

/// `WM_TIMER` id used for memory-policy deadlines.
pub const TIMER_ID: usize = 1;

pub const HYDRATE_DELAY: Duration = Duration::from_secs(30);
pub const PAUSE_DEBOUNCE: Duration = Duration::from_secs(25);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryAction {
    /// Nothing to do.
    None,
    /// Set `MemoryUsageTargetLevel::LOW` (paused/hidden only).
    Park,
    /// Set `MemoryUsageTargetLevel::NORMAL` (show/play).
    Wake,
}

#[derive(Debug, Default)]
pub struct TrimPolicy {
    playing: bool,
    parked: bool,
    hydrate_due: Option<Instant>,
    pause_due: Option<Instant>,
}

impl TrimPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(dead_code)] // Phase 4 tray label / diagnostics.
    pub fn playing(&self) -> bool {
        self.playing
    }

    #[allow(dead_code)] // Phase 4 tray label / diagnostics.
    pub fn parked(&self) -> bool {
        self.parked
    }

    /// WebView finished loading a page: schedule the hydrate park in case
    /// nothing starts playing (a login page never plays audio).
    pub fn on_page_loaded(&mut self, now: Instant) {
        if !self.playing {
            self.hydrate_due = Some(now + HYDRATE_DELAY);
        }
    }

    /// Audio-playing state changed. Returns `Wake` only on a transition
    /// into playing from the parked state; duplicate events are `None`.
    pub fn on_audio_changed(&mut self, now: Instant, playing: bool) -> MemoryAction {
        if self.playing == playing {
            return MemoryAction::None;
        }
        self.playing = playing;
        if playing {
            // Play cancels every pending park deadline — nothing may park
            // while actively playing.
            self.pause_due = None;
            self.hydrate_due = None;
            if self.parked {
                self.parked = false;
                return MemoryAction::Wake;
            }
            MemoryAction::None
        } else {
            self.pause_due = Some(now + PAUSE_DEBOUNCE);
            MemoryAction::None
        }
    }

    /// Window was hidden to tray (the app separately runs the full AGENTS
    /// hide sequence, including LOW). The policy just records the parked
    /// state and drops all deadlines while hidden.
    pub fn on_hidden(&mut self) {
        self.parked = true;
        self.hydrate_due = None;
        self.pause_due = None;
    }

    /// Window was restored/shown again. Returns `Wake` if policy believed
    /// it was parked. Deadlines restart from the current playing state.
    pub fn on_shown(&mut self, now: Instant) -> MemoryAction {
        let was_parked = self.parked;
        self.parked = false;
        self.hydrate_due = None;
        self.pause_due = if self.playing {
            None
        } else {
            Some(now + PAUSE_DEBOUNCE)
        };
        if was_parked {
            MemoryAction::Wake
        } else {
            MemoryAction::None
        }
    }

    /// Timer fired: park if a pause/hydrate deadline has passed. While
    /// playing this always returns `None` and clears every due (belt and
    /// braces — dues are already cancelled on the play transition).
    pub fn poll(&mut self, now: Instant) -> MemoryAction {
        if self.playing {
            self.hydrate_due = None;
            self.pause_due = None;
            return MemoryAction::None;
        }
        let hydrate_hit = self.hydrate_due.map(|due| now >= due).unwrap_or(false);
        let pause_hit = self.pause_due.map(|due| now >= due).unwrap_or(false);
        if hydrate_hit || pause_hit {
            self.hydrate_due = None;
            self.pause_due = None;
            self.parked = true;
            return MemoryAction::Park;
        }
        MemoryAction::None
    }

    /// Earliest pending deadline, if any. Always `None` while playing —
    /// the app must not arm a memory timer in that state.
    pub fn next_deadline(&self) -> Option<Instant> {
        if self.playing {
            return None;
        }
        match (self.hydrate_due, self.pause_due) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn hydrate_parks_when_nothing_plays() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        policy.on_page_loaded(start);
        assert_eq!(
            policy.poll(start + Duration::from_secs(29)),
            MemoryAction::None
        );
        assert_eq!(
            policy.poll(start + Duration::from_secs(30)),
            MemoryAction::Park
        );
        assert!(policy.parked());
        // Already parked: further polls are no-ops, no periodic re-park.
        assert_eq!(
            policy.poll(start + Duration::from_secs(300)),
            MemoryAction::None
        );
        assert_eq!(policy.next_deadline(), None);
    }

    #[test]
    fn play_before_hydrate_cancels_it() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        policy.on_page_loaded(start);
        assert_eq!(
            policy.on_audio_changed(start + Duration::from_secs(10), true),
            MemoryAction::None
        );
        assert_eq!(
            policy.poll(start + Duration::from_secs(120)),
            MemoryAction::None
        );
        assert_eq!(policy.next_deadline(), None);
    }

    #[test]
    fn pause_parks_after_debounce() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        assert_eq!(policy.on_audio_changed(start, true), MemoryAction::None);
        let paused_at = start + Duration::from_secs(5);
        assert_eq!(
            policy.on_audio_changed(paused_at, false),
            MemoryAction::None
        );
        assert_eq!(
            policy.poll(paused_at + Duration::from_secs(24)),
            MemoryAction::None
        );
        assert_eq!(
            policy.poll(paused_at + Duration::from_secs(25)),
            MemoryAction::Park
        );
    }

    #[test]
    fn quick_resume_cancels_pause_park() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        policy.on_audio_changed(start, true);
        policy.on_audio_changed(start + Duration::from_secs(5), false);
        policy.on_audio_changed(start + Duration::from_secs(20), true);
        assert_eq!(
            policy.poll(start + Duration::from_secs(60)),
            MemoryAction::None
        );
        assert!(!policy.parked());
    }

    #[test]
    fn play_after_park_wakes() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        policy.on_page_loaded(start);
        assert_eq!(
            policy.poll(start + Duration::from_secs(30)),
            MemoryAction::Park
        );
        assert_eq!(
            policy.on_audio_changed(start + Duration::from_secs(31), true),
            MemoryAction::Wake
        );
        assert!(!policy.parked());
    }

    #[test]
    fn no_periodic_trim_while_playing() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        policy.on_audio_changed(start, true);
        for secs in [30, 120, 600, 3600] {
            assert_eq!(
                policy.poll(start + Duration::from_secs(secs)),
                MemoryAction::None,
                "poll at +{secs}s while playing must never park"
            );
        }
        assert_eq!(policy.next_deadline(), None);
    }

    #[test]
    fn duplicate_audio_events_are_noops() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        assert_eq!(policy.on_audio_changed(start, true), MemoryAction::None);
        assert_eq!(
            policy.on_audio_changed(start + Duration::from_secs(1), true),
            MemoryAction::None
        );
        assert_eq!(
            policy.on_audio_changed(start + Duration::from_secs(2), false),
            MemoryAction::None
        );
        assert_eq!(
            policy.on_audio_changed(start + Duration::from_secs(3), false),
            MemoryAction::None
        );
        // Only one pause deadline (from the first transition at +2s).
        assert_eq!(
            policy.poll(start + Duration::from_secs(26)),
            MemoryAction::None
        );
        assert_eq!(
            policy.poll(start + Duration::from_secs(27)),
            MemoryAction::Park
        );
    }

    #[test]
    fn hidden_then_shown_wakes_and_rearms() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        policy.on_audio_changed(start, true);
        policy.on_hidden();
        assert!(policy.parked());
        assert_eq!(policy.next_deadline(), None);
        assert_eq!(
            policy.on_shown(start + Duration::from_secs(60)),
            MemoryAction::Wake
        );
        assert!(policy.playing());
        assert!(!policy.parked());
        // Playing after restore: still no deadlines.
        assert_eq!(policy.next_deadline(), None);
    }

    #[test]
    fn shown_while_paused_rearms_pause_deadline() {
        let start = t0();
        let mut policy = TrimPolicy::new();
        policy.on_hidden();
        assert_eq!(
            policy.on_shown(start + Duration::from_secs(10)),
            MemoryAction::Wake
        );
        assert_eq!(
            policy.next_deadline(),
            Some(start + Duration::from_secs(10) + PAUSE_DEBOUNCE)
        );
        assert_eq!(
            policy.poll(start + Duration::from_secs(10) + PAUSE_DEBOUNCE),
            MemoryAction::Park
        );
    }
}
