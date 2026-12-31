//! Springs that can be interrupted at any moment without a jump, and the motion
//! tokens the shell is built from. No OS code.

use std::time::{Duration, Instant};

/// A mass-1 spring. `omega` is the undamped angular frequency in rad/s, `zeta` the damping ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub omega: f32,
    pub zeta: f32,
}

impl Spring {
    pub const fn new(omega: f32, zeta: f32) -> Self {
        Self { omega, zeta }
    }

    /// What Windows calls the period of a spring animation. Despite the name it is not the time of
    /// one oscillation but the inverse of the angular frequency (measured, not documented).
    pub fn period(&self) -> Duration {
        Duration::from_secs_f32(1.0 / self.omega)
    }

    /// Position and velocity `t` seconds after starting at `x0` with velocity `v0`.
    pub fn sample(&self, x0: f32, v0: f32, target: f32, t: f32) -> (f32, f32) {
        let (w, z, d) = (self.omega, self.zeta, x0 - target);
        if t <= 0.0 {
            return (x0, v0);
        }
        if (z - 1.0).abs() < 1e-3 {
            let c = v0 + w * d;
            let e = (-w * t).exp();
            return (target + (d + c * t) * e, (c - w * (d + c * t)) * e);
        }
        if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * t).exp();
            let b = (v0 + z * w * d) / wd;
            let (s, c) = (wd * t).sin_cos();
            let x = e * (d * c + b * s);
            let v = -z * w * x + e * wd * (b * c - d * s);
            return (target + x, v);
        }
        let q = w * (z * z - 1.0).sqrt();
        let (r1, r2) = (-z * w + q, -z * w - q);
        let c2 = (v0 - r1 * d) / (r2 - r1);
        let c1 = d - c2;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (target + c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }

    /// Time until the envelope is within `eps` of the travelled distance.
    pub fn settle(&self, eps: f32) -> f32 {
        let decay = if self.zeta <= 1.0 { self.zeta * self.omega } else { self.omega * (self.zeta - (self.zeta * self.zeta - 1.0).sqrt()) };
        -eps.ln() / decay
    }

    pub fn overshoot(&self) -> f32 {
        if self.zeta >= 1.0 {
            0.0
        } else {
            (-self.zeta * std::f32::consts::PI / (1.0 - self.zeta * self.zeta).sqrt()).exp()
        }
    }
}

/// A value on a spring. Mirrors what the compositor runs, so a new target can start
/// from the exact position and velocity on screen.
#[derive(Clone, Copy, Debug)]
pub struct Animated {
    pub spring: Spring,
    from: f32,
    velocity: f32,
    target: f32,
    start: Instant,
    instant: bool,
}

impl Animated {
    pub fn new(value: f32) -> Self {
        Self { spring: Spring::new(15.0, 1.0), from: value, velocity: 0.0, target: value, start: Instant::now(), instant: true }
    }
    pub fn target(&self) -> f32 {
        self.target
    }
    pub fn at(&self, now: Instant) -> (f32, f32) {
        if self.instant {
            return (self.target, 0.0);
        }
        let t = now.saturating_duration_since(self.start).as_secs_f32();
        if t > self.spring.settle(0.0005) {
            return (self.target, 0.0);
        }
        self.spring.sample(self.from, self.velocity, self.target, t)
    }
    pub fn value(&self, now: Instant) -> f32 {
        self.at(now).0
    }
    /// How long until it is within `eps` of its target and stays there.
    pub fn left(&self, now: Instant, eps: f32) -> Duration {
        if self.settled(now) {
            return Duration::ZERO;
        }
        let gone = now.saturating_duration_since(self.start).as_secs_f32();
        const STEP: f32 = 0.004;
        let steps = ((self.spring.settle(0.0005) - gone) / STEP).max(0.0) as u32;
        let far = |i: &u32| (self.spring.sample(self.from, self.velocity, self.target, gone + *i as f32 * STEP).0 - self.target).abs() > eps;
        (0..=steps).rev().find(far).map_or(Duration::ZERO, |i| Duration::from_secs_f32((i + 1) as f32 * STEP))
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.instant || now.saturating_duration_since(self.start).as_secs_f32() > self.spring.settle(0.0005)
    }
    pub fn set(&mut self, value: f32) {
        *self = Self { target: value, from: value, velocity: 0.0, instant: true, ..*self };
    }
    /// Head for `target`, keeping position and velocity. Returns the starting velocity.
    pub fn go(&mut self, now: Instant, target: f32, spring: Option<Spring>) -> f32 {
        let Some(spring) = spring else {
            self.set(target);
            return 0.0;
        };
        let (x, v) = self.at(now);
        *self = Self { spring, from: x, velocity: v, target, start: now, instant: (x - target).abs() < 1e-4 && v.abs() < 1e-3 };
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Springy,
    Calm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Speed {
    Relaxed,
    #[default]
    Normal,
    Snappy,
}

/// Every duration and spring in the shell comes from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Motion {
    pub style: Style,
    pub speed: Speed,
    /// No animations are wanted: everything arrives at once.
    pub reduced: bool,
}

/// A single compositor timeline for both the panel and its contents.
#[derive(Clone, Copy, Debug)]
pub struct Reveal {
    pub time: Duration,
    pub curve: [f32; 4],
}

/// A CPU mirror used only when a click interrupts the compositor, never to
/// produce frames. The compositor still supplies the actual first value.
#[derive(Clone, Copy, Debug)]
pub struct RevealRun {
    pub transition: Reveal,
    start: Instant,
    from: f32,
    to: f32,
}

impl RevealRun {
    /// Position and velocity in full panel lengths per second.
    pub fn at(&self, now: Instant) -> (f32, f32) {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.transition.time {
            return (self.to, 0.0);
        }
        let seconds = self.transition.time.as_secs_f32();
        let t = elapsed.as_secs_f32() / seconds;
        let [x1, y1, x2, y2] = self.transition.curve;
        let cubic = |u: f32, a, b| 3.0 * u * (1.0 - u) * ((1.0 - u) * a + u * b) + u * u * u;
        let slope = |u: f32, a, b| (1.0 - u).powi(2) * a + 2.0 * u * (1.0 - u) * (b - a) + u * u * (1.0 - b);
        // Time is the x coordinate of the Bezier, not its parameter.
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..20 {
            let u = (lo + hi) * 0.5;
            if cubic(u, x1, x2) < t {
                lo = u
            } else {
                hi = u
            }
        }
        let u = if elapsed.is_zero() { 0.0 } else { hi };
        let distance = self.to - self.from;
        let velocity = distance * slope(u, y1, y2) / (seconds * slope(u, x1, x2));
        ((self.from + distance * cubic(u, y1, y2)).clamp(0.0, 1.0), velocity)
    }
}

impl Reveal {
    /// The frame reveals 1 - CROP * (1 - progress)^2 of the scaled page.
    pub const CROP: f32 = 0.55;

    /// Match the incoming tangent on reversal. Shorten the braking handle
    /// near either endpoint so the panel never travels beyond its bounds.
    pub fn start(mut self, now: Instant, open: bool, previous: Option<RevealRun>) -> RevealRun {
        let to = if open { 1.0 } else { 0.0 };
        let (from, velocity) = previous.map_or((1.0 - to, 0.0), |old| old.at(now));
        let delta = to - from;
        if !self.time.is_zero() && delta.abs() < 1.0 {
            // Keep a few frames even if both clicks were in the same dispatch.
            self.time = self.time.mul_f32(delta.abs().sqrt().max(0.36));
            let travel = velocity * self.time.as_secs_f32();
            if delta.abs() > 0.0001 && travel.abs() > 0.0001 {
                let room = if travel > 0.0 { 1.0 - from } else { from };
                let limit = room.min(0.32 * delta.abs());
                let x = (limit / travel.abs()).clamp(0.04, self.curve[0]);
                self.curve[0] = x;
                self.curve[1] = (travel * x).clamp(-limit, limit) / delta;
            }
        }
        RevealRun { transition: self, start: now, from, to }
    }
}

impl Motion {
    fn k(&self) -> f32 {
        match self.speed {
            Speed::Relaxed => 0.72,
            Speed::Normal => 1.0,
            Speed::Snappy => 1.4,
        }
    }
    fn spring(&self, omega: f32, zeta: f32) -> Option<Spring> {
        if self.reduced {
            return None;
        }
        let zeta = if self.style == Style::Calm { 1.0 } else { zeta };
        Some(Spring::new(omega * self.k(), zeta))
    }
    fn time(&self, ms: f32) -> Duration {
        if self.reduced {
            Duration::ZERO
        } else {
            Duration::from_secs_f32(ms / 1000.0 / self.k())
        }
    }
    /// Pace by logical travel, independent of display scaling. Give large
    /// panels more samples without slowing a compact tray by the same amount.
    pub fn reveal(&self, opening: bool, extent: f32) -> Reveal {
        let size = ((extent - 180.0) / 420.0).clamp(0.0, 1.0);
        let ms = if opening { 188.0 + 64.0 * size } else { 166.0 + 50.0 * size };
        let curve = match (opening, self.style) {
            (true, Style::Springy) => [0.24, 0.0, 0.56, 1.0],
            (true, Style::Calm) => [0.30, 0.0, 0.64, 1.0],
            (false, _) => [0.32, 0.0, 0.69, 1.0],
        };
        Reveal { time: self.time(ms), curve }
    }
    /// Resizing an already-open panel should not bounce through the next row.
    pub fn resize(&self) -> Option<Spring> {
        self.spring(32.0, 1.0)
    }
    /// The pill growing into a panel, an island opening.
    pub fn panel(&self) -> Option<Spring> {
        self.spring(15.0, 0.78)
    }
    /// Shrinking back never overshoots: a bounce on the way out reads as a glitch.
    pub fn retreat(&self) -> Option<Spring> {
        self.spring(19.0, 1.0)
    }
    /// Selection rings, dragged things finding their place, icon magnification.
    pub fn follow(&self) -> Option<Spring> {
        self.spring(22.0, 0.82)
    }
    /// One line of a song giving way to the next: slow enough to be seen, done long before the one after it.
    pub fn verse(&self) -> (Option<Spring>, Duration) {
        (self.spring(11.0, 0.85), self.time(240.0))
    }
    pub fn content_in(&self) -> Duration {
        self.time(150.0)
    }
    pub fn content_out(&self) -> Duration {
        self.time(80.0)
    }
    pub fn popover(&self) -> Duration {
        self.time(140.0)
    }
    /// Coming over the edge of the screen. `near` is 1 at the pointer and falls to 0 far from it:
    /// what is close swings the most, so the bar looks fullest where the pointer is.
    pub fn emerge(&self, near: f32) -> Option<Spring> {
        self.spring(23.0 + 4.0 * near, 0.78 - 0.24 * near)
    }
    /// Going back over it.
    pub fn sink(&self) -> Option<Spring> {
        self.spring(18.0, 1.0)
    }
    /// The run-up before that: how fast it sets out the other way, as a part of the whole way each second. With the spring it
    /// gets faster, so it goes equally far back at any speed. What is close to the pointer goes further, and nothing where
    /// it is to be calm.
    pub fn run_up(&self, near: f32) -> Option<f32> {
        self.sink().filter(|_| self.style != Style::Calm).map(|s| s.omega * (0.36 + 0.22 * near))
    }
    /// How long that can be seen.
    pub fn sinking(&self) -> Duration {
        self.time(260.0)
    }
    /// When the wave that starts at the pointer gets `far` away from it.
    pub fn wave(&self, far: f32) -> Duration {
        self.time((far / 8.0).clamp(0.0, 120.0))
    }
    /// Something small that was let go, or has just appeared.
    pub fn bounce(&self) -> Option<Spring> {
        self.spring(25.0, 0.42)
    }
    /// What hangs on the pointer swings back.
    pub fn swing(&self) -> Option<Spring> {
        self.spring(13.0, 0.5)
    }
    /// One hop of an icon, from the ground to the ground.
    pub fn hop(&self) -> Duration {
        if self.style == Style::Calm {
            Duration::ZERO
        } else {
            self.time(520.0)
        }
    }
    /// Light spreading from a click.
    pub fn bloom(&self) -> Duration {
        self.time(420.0)
    }
    /// A picture on its way across the screen; not at all for those who like it calm.
    pub fn flight(&self) -> Duration {
        if self.style == Style::Calm {
            Duration::ZERO
        } else {
            self.time(560.0)
        }
    }
    /// Hover and press feedback drawn by the app itself.
    pub fn feedback(&self) -> Option<Spring> {
        self.spring(32.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrives_and_overshoots_as_configured() {
        let s = Spring::new(15.0, 0.7);
        let peak = (0..2000).map(|i| s.sample(0.0, 0.0, 1.0, i as f32 / 1000.0).0).fold(0.0, f32::max);
        assert!((peak - 1.0 - s.overshoot()).abs() < 1e-3);
        assert!((s.sample(0.0, 0.0, 1.0, 3.0).0 - 1.0).abs() < 1e-4);
    }

    #[test]
    fn leaving_can_be_seen() {
        for speed in [Speed::Relaxed, Speed::Normal, Speed::Snappy] {
            let m = Motion { speed, ..Default::default() };
            let gone = |part: f32| m.sink().unwrap().sample(0.0, 0.0, 1.0, m.sinking().as_secs_f32() * part).0;
            assert!(gone(0.2) < 0.4 && gone(1.0) > 0.9, "{speed:?}: {} {}", gone(0.2), gone(1.0));
        }
    }

    #[test]
    fn the_bar_lifts_a_little_and_leaves_as_soon_as_before() {
        for speed in [Speed::Relaxed, Speed::Normal, Speed::Snappy] {
            let m = Motion { speed, ..Default::default() };
            for (near, height) in [(0.0, 2.0..4.0), (1.0, 5.0..8.0)] {
                let at = |part| m.sink().unwrap().sample(0.0, -76.0 * m.run_up(near).unwrap(), 76.0, m.sinking().as_secs_f32() * part);
                assert!(height.contains(&-at(0.08).0), "{:?}", at(0.08));
                assert!(at(0.25).1 > 0.0, "on its way after a quarter of the time");
                assert!((0.9..=1.0).contains(&(at(1.0).0 / 76.0)));
            }
        }
        for m in [Motion { reduced: true, ..Default::default() }, Motion { style: Style::Calm, ..Default::default() }] {
            assert_eq!(m.run_up(1.0), None);
        }
    }
    #[test]
    fn it_is_there_when_it_says_so() {
        let t0 = Instant::now();
        for z in [0.5, 0.78, 1.0, 1.6] {
            let mut a = Animated::new(0.0);
            assert_eq!(a.left(t0, 1.0), Duration::ZERO);
            a.go(t0, 300.0, Some(Spring::new(21.0, z)));
            let there = a.left(t0, 1.0);
            assert!((a.value(t0 + there - Duration::from_millis(4)) - 300.0).abs() > 1.0, "{z}: not sooner");
            for ms in (0..1000).step_by(5) {
                assert!((a.value(t0 + there + Duration::from_millis(ms)) - 300.0).abs() <= 1.0, "{z}: and it stays");
            }
            let later = a.left(t0 + there / 2, 1.0);
            assert!(later.abs_diff(there / 2) <= Duration::from_millis(5), "{z}: {later:?} of {there:?}");
        }
    }
    #[test]
    fn velocity_is_the_derivative() {
        for z in [0.5, 0.8, 1.0, 1.6] {
            let s = Spring::new(12.0, z);
            let h = 1e-3;
            for t in [0.05f32, 0.2, 0.5] {
                let d = (s.sample(3.0, -4.0, 8.0, t + h).0 - s.sample(3.0, -4.0, 8.0, t - h).0) / (2.0 * h);
                assert!((d - s.sample(3.0, -4.0, 8.0, t).1).abs() < 0.05, "zeta {z} t {t}");
            }
        }
    }

    #[test]
    fn interrupting_does_not_jump() {
        let t0 = Instant::now();
        let mut a = Animated::new(0.0);
        a.go(t0, 100.0, Some(Spring::new(15.0, 0.75)));
        let mid = t0 + Duration::from_millis(90);
        let (x, v) = a.at(mid);
        a.go(mid, 20.0, Some(Spring::new(19.0, 1.0)));
        let (x2, v2) = a.at(mid);
        assert!((x - x2).abs() < 1e-3 && (v - v2).abs() < 1e-2 && v > 0.0);
    }

    #[test]
    fn panel_reveal_accelerates_and_lands_without_a_tail() {
        let now = Instant::now();
        for style in [Style::Springy, Style::Calm] {
            let m = Motion { style, ..Motion::default() };
            assert!(m.reveal(true, 281.0).time - m.reveal(true, 280.0).time < Duration::from_millis(1));
            for extent in [140.0, 280.0, 420.0, 600.0, 900.0] {
                assert!(m.reveal(false, extent).time < m.reveal(true, extent).time);
                assert!(m.reveal(true, extent).time <= Duration::from_millis(255));
                for opening in [true, false] {
                    let run = m.reveal(opening, extent).start(now, opening, None);
                    let time = run.transition.time;
                    let at = |t| (run.at(now + time.mul_f32(t)).0 - run.from).abs();
                    assert!(at(0.1) < 0.12 && at(0.9) > 0.96);
                    assert!(at(0.5) - at(0.3) > at(0.2));
                    assert!((0..100).all(|i| at(i as f32 / 100.0) <= at((i + 1) as f32 / 100.0)));
                    assert_eq!(run.at(now).1, 0.0);
                    assert_eq!(run.at(now + time), (run.to, 0.0));
                    assert!(Motion { reduced: true, ..m }.reveal(opening, extent).time.is_zero());
                    assert!(Motion { speed: Speed::Snappy, ..m }.reveal(opening, extent).time < time);
                    assert!(Motion { speed: Speed::Relaxed, ..m }.reveal(opening, extent).time > time);
                }
            }
        }
    }

    #[test]
    fn panel_frame_distances_stay_bounded_across_refresh_rates() {
        let now = Instant::now();
        for opening in [true, false] {
            for extent in [160.0, 600.0] {
                let run = Motion::default().reveal(opening, extent).start(now, opening, None);
                for hz in [60, 90, 120, 144, 165, 240] {
                    let frame = Duration::from_secs_f64(1.0 / hz as f64);
                    // Check off-phase frames too, not only a click aligned with vsync.
                    let mut peak = 0.0f32;
                    for ms in 0..=255 {
                        let t = now + Duration::from_millis(ms);
                        let (a, b) = (run.at(t).0, run.at(t + frame).0);
                        let page = |p: f32| p / (1.0 - Reveal::CROP * (1.0 - p).powi(2));
                        assert!((page(b) - page(a)) * (b - a) >= 0.0);
                        peak = peak.max((b - a).abs()).max((page(b) - page(a)).abs());
                    }
                    let budget = if extent < 180.0 { 0.153 } else { 0.116 };
                    assert!(peak <= budget * 60.0 / hz as f32, "{opening} {extent} {hz} Hz peak {peak}");
                }
            }
        }
    }

    #[test]
    fn panel_reversal_brakes_from_current_velocity_and_shortens_the_return() {
        let now = Instant::now();
        let m = Motion::default();
        for open in [true, false] {
            let initial = m.reveal(open, 600.0).start(now, open, None);
            let back = m.reveal(!open, 600.0);
            for ms in [40, 85, 110, 160] {
                let turn = now + Duration::from_millis(ms);
                let (x, v) = initial.at(turn);
                let reversed = back.start(turn, !open, Some(initial));
                let (x2, v2) = reversed.at(turn);
                assert_eq!(x2, x);
                assert!((v2 - v).abs() < 0.001, "{v2} vs {v}");
                assert!(reversed.transition.time < back.time);
                let end = turn + reversed.transition.time;
                assert_eq!(reversed.at(end), (initial.from, 0.0));
                let handle = x + (reversed.to - x) * reversed.transition.curve[1];
                assert!((0.0..=1.0).contains(&handle));
            }
            let instant = Motion { reduced: true, ..m }.reveal(!open, 600.0).start(now, !open, Some(initial));
            assert_eq!(instant.at(now), (initial.from, 0.0));
        }
    }

    #[test]
    fn reduced_motion_is_instant() {
        let m = Motion { reduced: true, ..Default::default() };
        assert!(m.panel().is_none() && m.content_in().is_zero());
        let mut a = Animated::new(0.0);
        a.go(Instant::now(), 5.0, m.panel());
        assert_eq!(a.value(Instant::now()), 5.0);
    }

    #[test]
    fn the_wave_starts_at_the_pointer() {
        let m = Motion::default();
        assert!(m.wave(0.0).is_zero() && m.wave(-5.0).is_zero());
        assert!(m.wave(100.0) < m.wave(300.0) && m.wave(1e6) <= Duration::from_millis(121));
        assert!(m.emerge(1.0).unwrap().overshoot() > m.emerge(0.0).unwrap().overshoot());
    }

    #[test]
    fn calm_never_overshoots() {
        let m = Motion { style: Style::Calm, ..Default::default() };
        assert_eq!(m.panel().unwrap().overshoot(), 0.0);
        assert_eq!(m.emerge(1.0).unwrap().overshoot(), 0.0);
        assert!(m.hop().is_zero());
    }
}
