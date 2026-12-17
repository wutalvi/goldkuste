//! Frame pacing: the title sets a frame interval and waits for each frame
//! to begin. Ours is a clock started by the first interval set, ticking
//! once per interval; the token is the frame number. Each event kind
//! (origin, vblank, flip) happens once per tick, so two waits for the same
//! kind never end on the same tick: the title polls the origin
//! with "token on time-out" (starting its next frame at once) and is paced
//! by a blocking wait for the flip before each present.
//!
//! shortcut: event offsets are ignored (every event is at the tick); tie
//! the clock to presentation if a title paces by them.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::object::{HRESULT, S_FALSE, S_OK, This};

/// What a wait returns when its time is up first.
const TIMEOUT: HRESULT = S_FALSE;
/// The frame-origin event: the one that starts frames and makes tokens.
const ORIGIN: u32 = 0;
/// Make the frame's token even if the wait times out (the title starts the
/// frame early).
const TOKEN_ON_TIMEOUT: u32 = 2;
const SIXTIETH: Duration = Duration::from_micros(16_667);
/// Final spin-wait margin before a frame-wait deadline (`1.5 ms`), absorbing
/// Windows `sleep()` timer overshoot (~0.5–1.5 ms) for smooth 30/40/60 FPS cap
/// frame pacing.
const SPIN_MARGIN: Duration = Duration::from_micros(1500);

/// Splits a wait duration into `(coarse_sleep, spin_tail)`: sleeps up to
/// [`SPIN_MARGIN`] before the deadline and spins the remaining tail.
fn sleep_spin_split(wait: Duration) -> (Duration, Duration) {
    if wait.is_zero() {
        return (Duration::ZERO, Duration::ZERO);
    }
    if wait > SPIN_MARGIN {
        (wait - SPIN_MARGIN, SPIN_MARGIN)
    } else {
        (Duration::ZERO, wait)
    }
}

/// Hybrid sleep + `SPIN_MARGIN` spin tail wait; returns immediately when
/// `wait` is zero.
fn sleep_then_spin(wait: Duration) {
    if wait.is_zero() {
        return;
    }
    let Some(deadline) = Instant::now().checked_add(wait) else {
        return;
    };
    let (coarse, _) = sleep_spin_split(wait);
    if !coarse.is_zero() {
        std::thread::sleep(coarse);
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

struct Clock {
    start: Instant,
    interval: Duration,
    /// The tick number at `start` (ticks go on across interval changes).
    first: u64,
}

// Change the cap and restart the clock under the same lock. A concurrent
// SetFrameIntervalX must not restore an interval chosen before an F10 edit.
#[derive(Default)]
struct FrameClock {
    timer: Option<Clock>,
    configured_fps: Option<u32>,
    live: Option<(Duration, u64)>,
    high_rate: bool,
}

static CLOCK: Mutex<FrameClock> = Mutex::new(FrameClock {
    timer: None,
    configured_fps: None,
    live: None,
    high_rate: false,
});
static FRAME: AtomicU64 = AtomicU64::new(0);

/// Remember the effective setting at boot without starting the title's clock.
pub fn configure_fps(fps: Option<u32>) {
    let mut c = clock();
    c.configured_fps = fps;
    c.high_rate = std::env::var("VICTORY_200_PACE").as_deref() == Ok("1");
    tracing::info!(?fps, correction = c.high_rate, "V200: initial frame clock");
}

/// Apply a live F10 cap immediately, including the title's commit window.
pub fn apply_live_fps(fps: Option<u32>) {
    clock().apply(fps, None, current());
}

/// Returning to the title's own value still needs the brief commit
/// protection, but must not leave a configured cap behind.
pub fn restore_title_fps(fps: Option<u32>) {
    clock().apply(None, fps, current());
}

impl FrameClock {
    fn apply(&mut self, configured: Option<u32>, title: Option<u32>, frame: u64) {
        self.configured_fps = configured;
        let Some(fps) = configured.or(title).filter(|&f| f > 0) else {
            self.live = None;
            return;
        };
        let us = (1_000_000u64 + u64::from(fps) / 2) / u64::from(fps);
        let interval = Duration::from_micros(us);
        // The title reads the previous value just before committing the
        // changed settings block. Absorb stale requests for four frames (#219).
        self.live = Some((interval, frame.saturating_add(4)));
        self.restart(interval);
        tracing::info!(fps, ?interval, "frame interval: applied live frame_rate setting");
    }

    fn restart(&mut self, interval: Duration) {
        // A new interval starts from now, after the last tick handed out.
        let first = LAST.iter().map(|t| t.load(Ordering::Relaxed)).max().unwrap_or(0);
        self.timer = Some(Clock { start: Instant::now(), interval, first });
    }

    /// Goldkuste B2-05: preserve the live clock while stale title
    /// requests resolve to the interval already applied by F10.
    fn apply_title_interval(&mut self, interval: Duration, frame: u64) {
        let protected = self.live.is_some_and(|(_, until)| frame <= until);
        let same_interval = self.timer.as_ref()
            .is_some_and(|timer| timer.interval == interval);

        if protected && same_interval {
            return;
        }

        self.restart(interval);
    }

    fn effective_interval_us(&self, asked_us: u32, frame: u64) -> Duration {
        if let Some((interval, until)) = self.live && frame <= until {
            return interval;
        }
        // Adapted from @Anon0ne's #1073. Series S can request 60 Hz for a
        // configured 40 FPS at boot and on later display commits (#1023).
        // V200: the title can re-apply the nominal 60 Hz interval after a
        // display commit. Respect movie/30, 40, custom and zero requests.
        // Never bypass the clock or change the title's tick/token accounting.
        if self.high_rate && matches!(asked_us, 16_666 | 16_667)
            && let Some(rate @ (100 | 110 | 120)) = self.configured_fps
        {
            return Duration::from_micros((1_000_000 + u64::from(rate) / 2) / u64::from(rate));
        }
        // Goldkuste Stable HF01: honor Unlimited at startup
        // and subsequent nominal 60 Hz display requests.
        if self.configured_fps == Some(240)
            && matches!(asked_us, 16_666 | 16_667)
        {
            return Duration::from_micros(4_167);
        }
        match asked_us {
            16_667 if self.configured_fps == Some(40) => Duration::from_micros(25_000),
            0 => SIXTIETH,
            us => Duration::from_micros(u64::from(us)),
        }
    }
}

fn clock() -> std::sync::MutexGuard<'static, FrameClock> {
    CLOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Device method: a frame every `length` microseconds. The period is how
/// many intervals a frame may take to reach the display (pipeline depth),
/// not part of the rate.
pub(crate) extern "system" fn set_interval(
    _: This,
    _output: This,
    length: u32,
    _period: u32,
    _flags: u32,
) -> HRESULT {
    let interval = {
        let mut clock = clock();
        let frame = current();
        let interval = clock.effective_interval_us(length, frame);
        if clock.high_rate && matches!(length, 16_666 | 16_667) && interval < Duration::from_micros(16_666) {
            crate::lab200::correction();
        }
        clock.apply_title_interval(interval, frame);
        interval
    };
    tracing::info!(?interval, asked_us = length, "frame interval: asked by the title");
    S_OK
}

// The title can request 16,667 us even with a higher frame_rate override.
// Measure host headroom without changing its settings or simulation step.
// Only full waits are synthetic. Polls keep their original timeout and
// TOKEN_ON_TIMEOUT behavior, and a successful wait still consumes one tick.
#[cfg(feature = "replay")]
fn diagnostic_wait(unpaced: bool, blocking: bool, wait: Duration) -> Duration {
    if unpaced && blocking { Duration::ZERO } else { wait }
}

#[cfg(feature = "replay")]
fn unpaced() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| {
        let active = std::env::var("BOGDY_REPLAY_UNPACED").as_deref() == Ok("1");
        if active {
            tracing::warn!("CPU diagnostic: bypassing blocking frame-event waits, title simulation unchanged");
        }
        active
    })
}

/// Device method: events are scheduled at every tick.
pub(crate) extern "system" fn schedule(
    _: This,
    _kind: u32,
    _offset: u32,
    _list: *const u8,
    _flags: u32,
) -> HRESULT {
    S_OK
}

/// Cumulative host draws for optional input-script sampling.
pub fn draw_count() -> u64 {
    crate::draw::drawn()
}

/// Frames begun so far (frame waits that ended).
pub fn current() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

/// Per event kind (origin, vblank, flip and later kinds): the last tick a
/// wait for it ended on.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn last(kind: u32) -> &'static AtomicU64 {
    &LAST[(kind as usize).min(LAST.len() - 1)]
}

/// The next tick after now and after the last one a wait for `kind` ended
/// on (an event happens once per tick: a wait woken a little early must not
/// let the next one end on the same tick), and how long until it.
fn next_tick(kind: u32) -> (u64, Duration, Duration) {
    let mut clock = clock();
    let c = clock.timer.get_or_insert_with(|| Clock {
        start: Instant::now(),
        interval: SIXTIETH,
        first: 0,
    });
    let elapsed = c.start.elapsed().as_nanos();
    let interval = c.interval.as_nanos().max(1);
    let tick =
        (c.first + (elapsed / interval + 1) as u64).max(last(kind).load(Ordering::Relaxed) + 1);
    let at = u128::from(tick - c.first) * interval;
    (
        tick,
        Duration::from_nanos(at.saturating_sub(elapsed) as u64),
        c.interval,
    )
}

/// Device method: blocks until the next tick (or the time-out); an origin
/// wait then hands out the new frame's token. Other events keep the token
/// the title passes. Ticks are absolute (start plus whole intervals), so
/// lateness never accumulates.
pub(crate) extern "system" fn wait(
    _: This,
    kind: u32,
    timeout_ms: u32,
    _list: *const u8,
    flags: u32,
    token: *mut u64,
) -> HRESULT {
    bogdy_tracy::title_thread_name("title: waits for frame events");
    let _zones = crate::submitzones::enter(crate::submitzones::Place::FrameWait);
    let origin = kind == ORIGIN;
    let (mut tick, mut wait, interval) = next_tick(kind);
    let limit = Duration::from_millis(u64::from(timeout_ms));
    // A poll: its time is up before the clock's next tick can come.
    // Use the very clock snapshot that produced the tick.
    let poll = limit < interval;
    let _timed = crate::framewaits::call(if poll {
        crate::framewaits::Call::EventPoll
    } else {
        crate::framewaits::Call::EventWait
    });
    // A blocking wait for an event that has happened since the last wait
    // for it ended (a frame took longer than a tick) ends at once, on the
    // tick that passed: sleeping on to the next one cost 17 ms of every
    // 730 ms frame (one run: "2.0 frame waits sleeping 16.8 ms"). Polls (a
    // time-out shorter than a tick) answer as before.
    if limit >= wait
        && tick > last(kind).load(Ordering::Relaxed) + 1
    {
        tick -= 1;
        wait = Duration::ZERO;
    }
    #[cfg(feature = "replay")]
    let wait = diagnostic_wait(unpaced(), !poll, wait);
    let wait_us = wait.min(limit).as_micros() as u64;
    crate::framewaits::slept(wait_us);
    crate::host::note_hitch_us(crate::host::HITCH_FRAME_WAIT, wait_us);
    let hr = if wait > limit {
        sleep_then_spin(limit);
        TIMEOUT
    } else {
        sleep_then_spin(wait);
        last(kind).fetch_max(tick, Ordering::Relaxed);
        S_OK
    };
    #[cfg(feature = "diagnostics")]
    {
        use crate::copystat::{C, add};
        add(C::PaceWaits, 1);
        add(C::PaceUs, wait.min(limit).as_micros() as u64);
    }
    // A frame begun on a time-out takes no tick: its flip still does.
    if origin && (hr == S_OK || flags & TOKEN_ON_TIMEOUT != 0) {
        // Tokens count frames (consecutive), not ticks.
        let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
        // The title's frame as it begins one: the origin event's new token.
        bogdy_tracy::frame_mark_named!("title frame (origin event)");
        crate::host::tick();
        crate::cardmem::pressure_tick(frame);
        crate::stall::start();
        crate::reflex::submit_begin();
        if !token.is_null() {
            // SAFETY: checked non-null; the title passes its token.
            unsafe { token.write(frame) };
        }
    }
    #[cfg(feature = "diagnostics")]
    tracing::trace!(
        kind,
        timeout_ms,
        flags,
        hr,
        tick,
        wait_us = wait.as_micros() as u64,
        frame = current(),
        "frame wait: returned"
    );
    hr
}

/// Device method: no statistics are kept, so none are returned.
pub(crate) extern "system" fn statistics(
    _: This,
    _token: u64,
    _kinds: u32,
    count: *mut u32,
    _out: *mut u8,
) -> HRESULT {
    if !count.is_null() {
        // SAFETY: checked non-null.
        unsafe { count.write(0) };
    }
    S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "replay")]
    #[test]
    fn unpaced_probe_leaves_poll_timeouts_and_normal_waits_alone() {
        for wait in [Duration::ZERO, Duration::from_nanos(100), SIXTIETH, Duration::from_secs(2)] {
            assert_eq!(diagnostic_wait(false, false, wait), wait);
            assert_eq!(diagnostic_wait(false, true, wait), wait);
            assert_eq!(diagnostic_wait(true, false, wait), wait);
            assert_eq!(diagnostic_wait(true, true, wait), Duration::ZERO);
        }
    }

    #[test]
    fn sleep_spin_split_keeps_zero_overhead_and_caps_spin_tail_at_1500us() {
        assert_eq!(sleep_spin_split(Duration::ZERO), (Duration::ZERO, Duration::ZERO));
        assert_eq!(
            sleep_spin_split(Duration::from_micros(500)),
            (Duration::ZERO, Duration::from_micros(500))
        );
        assert_eq!(
            sleep_spin_split(Duration::from_micros(1500)),
            (Duration::ZERO, Duration::from_micros(1500))
        );
        assert_eq!(
            sleep_spin_split(Duration::from_micros(1501)),
            (Duration::from_micros(1), Duration::from_micros(1500))
        );
        assert_eq!(
            sleep_spin_split(SIXTIETH),
            (Duration::from_micros(16_667 - 1500), Duration::from_micros(1500))
        );

        let t0 = Instant::now();
        sleep_then_spin(Duration::ZERO);
        assert!(t0.elapsed() < Duration::from_millis(5));

        sleep_then_spin(Duration::MAX);
    }

    #[test]
    fn protected_title_requests_preserve_the_live_clock_phase() {
        let mut clock = FrameClock::default();

        clock.apply(Some(60), None, 100);

        let interval = Duration::from_micros(16667);
        let original_start = Instant::now() - Duration::from_secs(2);

        clock.timer.as_mut().unwrap().start = original_start;

        for frame in 100..=104 {
            let effective = clock.effective_interval_us(33333, frame);
            assert_eq!(effective, interval);

            clock.apply_title_interval(effective, frame);

            assert_eq!(
                clock.timer.as_ref().unwrap().start,
                original_start
            );
        }

        // Outside the protected window the title can restart its clock.
        clock.apply_title_interval(interval, 105);
        assert!(clock.timer.as_ref().unwrap().start > original_start);

        // A genuinely different interval still restarts the clock.
        let changed = Duration::from_millis(25);
        clock.apply_title_interval(changed, 105);

        assert_eq!(
            clock.timer.as_ref().unwrap().interval,
            changed
        );
    }

    #[test]
    fn live_fps_override_absorbs_stale_title_set_interval_during_commit() {
        let mut clock = FrameClock::default();
        clock.apply(Some(60), None, 100);
        assert_eq!(clock.effective_interval_us(33_333, 100), SIXTIETH);
        clock.apply(Some(30), None, 100);
        assert_eq!(clock.effective_interval_us(16_667, 104), Duration::from_micros(33_333));
        assert_eq!(clock.effective_interval_us(25_000, 105), Duration::from_millis(25));
    }

    #[test]
    fn configured_40_corrects_only_the_reported_interval_at_boot_and_later() {
        let clock = FrameClock { configured_fps: Some(40), ..Default::default() };
        assert!(clock.timer.is_none());
        assert_eq!(clock.effective_interval_us(16_667, 0), Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(0, 1), SIXTIETH);
        for us in [8_333, 16_666, 20_000, 25_000, 33_333, 50_000] {
            assert_eq!(clock.effective_interval_us(us, 100), Duration::from_micros(u64::from(us)));
        }
        assert_eq!(clock.effective_interval_us(16_667, 200), Duration::from_millis(25));
        for configured_fps in [None, Some(0), Some(20), Some(30), Some(45), Some(60)] {
            let clock = FrameClock { configured_fps, ..Default::default() };
            assert_eq!(clock.effective_interval_us(16_667, 0), SIXTIETH);
        }
    }

    #[test]
    fn v200_only_changes_the_two_sixtieths_and_explicit_high_caps() {
        for (rate, expected) in [(100, 10_000), (110, 9_091), (120, 8_333)] {
            let mut c = FrameClock { configured_fps: Some(rate), ..Default::default() };
            for us in [16_666, 16_667] {
                assert_eq!(c.effective_interval_us(us, 15).as_micros(), us as u128);
            }
            c.high_rate = true;
            for us in [16_666, 16_667] {
                assert_eq!(c.effective_interval_us(us, 15).as_micros(), expected);
            }
            for us in [8_333, 25_000, 33_333, 41_667] {
                assert_eq!(c.effective_interval_us(us, 15).as_micros(), us as u128);
            }
            assert_eq!(c.effective_interval_us(0, 15), SIXTIETH);
            c.apply(Some(60), None, 100);
            assert_eq!(c.effective_interval_us(16_667, 106), SIXTIETH);
            c.apply(Some(rate), None, 110);
            assert_eq!(c.effective_interval_us(16_667, 119).as_micros(), expected);
            c.apply(None, None, 121);
            assert_eq!(c.effective_interval_us(16_667, 122), SIXTIETH);
        }
        for fps in [0, 20, 30, 60, 90, 144] {
            let c = FrameClock { configured_fps: Some(fps), high_rate:true, ..Default::default() };
            assert_eq!(c.effective_interval_us(16_667, 100), SIXTIETH);
        }
    }

    #[test]
    fn unlimited_is_effective_at_boot_and_later_display_commits() {
        for high_rate in [false, true] {
            let mut clock = FrameClock {
                configured_fps: Some(240),
                high_rate,
                ..Default::default()
            };

            assert!(clock.timer.is_none());

            for frame in [0, 100, 1000] {
                for us in [16_666, 16_667] {
                    assert_eq!(
                        clock.effective_interval_us(us, frame),
                        Duration::from_micros(4_167)
                    );
                }
            }

            for us in [8_333, 25_000, 33_333, 50_000] {
                assert_eq!(
                    clock.effective_interval_us(us, 100),
                    Duration::from_micros(u64::from(us))
                );
            }

            assert_eq!(clock.effective_interval_us(0, 100), SIXTIETH);

            clock.apply(Some(60), None, 100);
            assert_eq!(
                clock.effective_interval_us(16_667, 110),
                SIXTIETH
            );

            clock.apply(Some(240), None, 200);
            assert_eq!(
                clock.effective_interval_us(16_667, 210),
                Duration::from_micros(4_167)
            );
        }
    }

    #[test]
    fn live_40_survives_display_commits_until_changed_or_cleared() {
        let mut clock = FrameClock::default();
        clock.apply(Some(40), None, 100);
        assert_eq!(clock.timer.as_ref().unwrap().interval, Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(33_333, 104), Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(33_333, 105), Duration::from_micros(33_333));
        assert_eq!(clock.effective_interval_us(16_667, 200), Duration::from_millis(25));
        clock.apply(Some(60), None, 201);
        assert_eq!(clock.effective_interval_us(25_000, 201), SIXTIETH);
        assert_eq!(clock.effective_interval_us(16_667, 300), SIXTIETH);
        clock.apply(Some(40), None, 301);
        clock.apply(None, None, 302);
        assert_eq!(clock.effective_interval_us(16_667, 302), SIXTIETH);
        clock.apply(Some(40), None, 303);
        clock.apply(None, Some(40), 304);
        assert_eq!(clock.effective_interval_us(16_667, 304), Duration::from_millis(25));
        assert_eq!(clock.effective_interval_us(16_667, 309), SIXTIETH);
    }
}
