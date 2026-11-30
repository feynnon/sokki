//! The one clock for everything that goes away by itself: the dictionary
//! pill, a notice on the dictation pill, the meeting rows top right and the
//! meeting pill's "No speech" note. Robin (2026-11-30): "Hovering on
//! disappearing boxes should always freeze the timer."
//!
//! While the mouse is on the surface the time stands still. When it leaves,
//! the time goes on from where it stood, but never with less than [`GRACE`],
//! so a box doesn't vanish the instant the mouse leaves it. The page's
//! version (bars, toasts in the main window) is `src/lib/hoverTimer.ts`;
//! the rule is in `docs/design/disappearing.md`.

use std::time::{Duration, Instant};

/// The least time a surface keeps once the mouse has left it.
pub const GRACE: Duration = Duration::from_secs(1);

/// How often [`run`] asks where the mouse is.
const POLL: Duration = Duration::from_millis(50);

/// Time to a surface's end that stands still while the mouse is on it.
#[derive(Clone, Copy, Debug)]
pub struct HoverTimer {
    total: Duration,
    /// Time left when it last started running (or the time left now, while
    /// held).
    left: Duration,
    /// Since when it runs; `None` while held.
    running_since: Option<Instant>,
}

impl HoverTimer {
    /// Runs from `now`, for `total`.
    pub fn start(total: Duration, now: Instant) -> Self {
        Self {
            total,
            left: total,
            running_since: Some(now),
        }
    }

    /// The mouse came onto the surface: the time stands still.
    pub fn hold(&mut self, now: Instant) {
        if let Some(since) = self.running_since.take() {
            self.left = self
                .left
                .saturating_sub(now.saturating_duration_since(since));
        }
    }

    /// The mouse left: the time goes on, at least [`GRACE`].
    pub fn release(&mut self, now: Instant) {
        if self.running_since.is_none() {
            self.left = self.left.max(GRACE.min(self.total));
            self.running_since = Some(now);
        }
    }

    /// Holds or releases, as `over` says.
    pub fn set_held(&mut self, over: bool, now: Instant) {
        if over {
            self.hold(now)
        } else {
            self.release(now)
        }
    }

    pub fn held(&self) -> bool {
        self.running_since.is_none()
    }

    /// Time left at `now`.
    pub fn left(&self, now: Instant) -> Duration {
        match self.running_since {
            Some(since) => self
                .left
                .saturating_sub(now.saturating_duration_since(since)),
            None => self.left,
        }
    }

    /// The time ran out (never while held).
    pub fn expired(&self, now: Instant) -> bool {
        !self.held() && self.left(now).is_zero()
    }

    /// What a page needs to draw the time left.
    pub fn status(&self, now: Instant) -> HoldStatus {
        HoldStatus {
            held: self.held(),
            left_ms: self.left(now).as_millis() as u64,
            total_ms: self.total.as_millis() as u64,
        }
    }
}

/// Sent to a page whenever its surface is held or let go, so its bar can
/// stand still and go on from the same place.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, specta::Type)]
pub struct HoldStatus {
    pub held: bool,
    pub left_ms: u64,
    pub total_ms: u64,
}

/// How a [`run`] ended.
#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// The time ran out: hide the surface.
    Expired,
    /// Something else took the surface (`alive` said no).
    Replaced,
}

/// Runs a timer of `total` until it runs out or `alive` says the surface is
/// gone. `over` says whether the mouse is on the surface (`None`: can't
/// tell, counts as not). `changed` gets the status at the start and at every
/// hold and release. Blocks; call it on its own thread.
pub fn run(
    total: Duration,
    mut over: impl FnMut() -> Option<bool>,
    mut alive: impl FnMut() -> bool,
    mut changed: impl FnMut(HoldStatus),
) -> End {
    let mut timer = HoverTimer::start(total, Instant::now());
    let mut held_total = Duration::ZERO;
    let mut held_at: Option<Instant> = None;
    changed(timer.status(Instant::now()));
    loop {
        std::thread::sleep(POLL);
        if !alive() {
            return End::Replaced;
        }
        let now = Instant::now();
        let on = over().unwrap_or(false);
        if on != timer.held() {
            timer.set_held(on, now);
            if on {
                held_at = Some(now);
            } else if let Some(at) = held_at.take() {
                held_total += now.saturating_duration_since(at);
            }
            changed(timer.status(now));
        }
        if timer.expired(now) {
            if held_total > Duration::ZERO {
                log::info!(
                    "Hover timer: the mouse held it {:.1} s",
                    held_total.as_secs_f64()
                );
            }
            return End::Expired;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(secs: f64) -> Duration {
        Duration::from_secs_f64(secs)
    }

    #[test]
    fn runs_out_after_its_time() {
        let t0 = Instant::now();
        let t = HoverTimer::start(s(5.0), t0);
        assert!(!t.expired(t0 + s(4.9)));
        assert!(t.expired(t0 + s(5.0)));
    }

    #[test]
    fn stands_still_while_held() {
        let t0 = Instant::now();
        let mut t = HoverTimer::start(s(5.0), t0);
        t.hold(t0 + s(2.0));
        // an hour under the mouse: still there, still 3 s left
        assert!(!t.expired(t0 + s(3600.0)));
        assert_eq!(t.left(t0 + s(3600.0)), s(3.0));
    }

    #[test]
    fn goes_on_with_the_time_it_had_left() {
        let t0 = Instant::now();
        let mut t = HoverTimer::start(s(5.0), t0);
        t.hold(t0 + s(2.0));
        t.release(t0 + s(10.0));
        assert_eq!(t.left(t0 + s(10.0)), s(3.0));
        assert!(!t.expired(t0 + s(12.9)));
        assert!(t.expired(t0 + s(13.0)));
    }

    #[test]
    fn leaves_at_least_the_grace() {
        let t0 = Instant::now();
        let mut t = HoverTimer::start(s(5.0), t0);
        t.hold(t0 + s(4.8));
        t.release(t0 + s(8.0));
        assert_eq!(t.left(t0 + s(8.0)), GRACE);
        assert!(!t.expired(t0 + s(8.9)));
        assert!(t.expired(t0 + s(9.0)));
    }

    #[test]
    fn hold_and_release_twice_count_once() {
        let t0 = Instant::now();
        let mut t = HoverTimer::start(s(5.0), t0);
        t.hold(t0 + s(1.0));
        t.hold(t0 + s(2.0));
        assert_eq!(t.left(t0 + s(2.0)), s(4.0));
        t.release(t0 + s(3.0));
        t.release(t0 + s(4.0));
        assert_eq!(t.left(t0 + s(4.0)), s(3.0));
    }

    #[test]
    fn never_expires_while_held_even_at_zero() {
        let t0 = Instant::now();
        let mut t = HoverTimer::start(s(1.0), t0);
        t.hold(t0 + s(2.0));
        assert!(!t.expired(t0 + s(2.0)));
        assert_eq!(t.status(t0 + s(2.0)).held, true);
    }

    #[test]
    fn status_says_what_the_bar_draws() {
        let t0 = Instant::now();
        let mut t = HoverTimer::start(s(5.0), t0);
        t.hold(t0 + s(1.5));
        assert_eq!(
            t.status(t0 + s(1.5)),
            HoldStatus {
                held: true,
                left_ms: 3500,
                total_ms: 5000
            }
        );
    }

    #[test]
    fn run_holds_while_over_and_reports_each_change() {
        // over for polls 2..=6, then off; 300 ms total
        let mut polls = 0;
        let mut seen = Vec::new();
        let start = Instant::now();
        let end = run(
            s(0.3),
            || {
                polls += 1;
                Some((2..=6).contains(&polls))
            },
            || true,
            |st| seen.push(st.held),
        );
        assert_eq!(end, End::Expired);
        assert_eq!(seen, vec![false, true, false]);
        // ran ~50 ms, held ~250 ms, then the rest (at least the grace,
        // which is capped at the total: 300 ms)
        assert!(start.elapsed() >= s(0.55), "{:?}", start.elapsed());
    }

    #[test]
    fn run_stops_when_replaced() {
        let mut n = 0;
        let end = run(
            s(10.0),
            || Some(false),
            || {
                n += 1;
                n < 3
            },
            |_| {},
        );
        assert_eq!(end, End::Replaced);
    }
}
