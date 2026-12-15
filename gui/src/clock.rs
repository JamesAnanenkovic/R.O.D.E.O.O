use std::time::{Duration, Instant};

use rodeo::board::Color;

#[derive(Clone, Debug)]
pub struct ChessClock {
    remaining: [Duration; 2],
    increment: Duration,
    active: Option<Color>,
    running_since: Option<Instant>,
    flagged: Option<Color>,
    started: bool,
}

impl ChessClock {
    pub fn new(initial: Duration, increment: Duration) -> Self {
        Self {
            remaining: [initial; 2],
            increment,
            active: None,
            running_since: None,
            flagged: None,
            started: false,
        }
    }

    pub fn reset(&mut self, initial: Duration, increment: Duration) {
        self.remaining = [initial; 2];
        self.increment = increment;
        self.active = None;
        self.running_since = None;
        self.flagged = None;
        self.started = false;
    }

    pub fn remaining(&self, side: Color, now: Instant) -> Duration {
        let mut remaining = self.remaining[side.index()];
        if self.active == Some(side) {
            if let Some(start) = self.running_since {
                remaining = remaining.saturating_sub(now.saturating_duration_since(start));
            }
        }
        remaining
    }

    pub fn press(&mut self, mover: Color, now: Instant) {
        if self.flagged.is_some() {
            return;
        }

        if let (Some(active), Some(start)) = (self.active, self.running_since) {
            if active == mover {
                let elapsed = now.saturating_duration_since(start);
                let after_elapsed = self.remaining[active.index()].saturating_sub(elapsed);
                if after_elapsed.is_zero() {
                    self.remaining[active.index()] = Duration::ZERO;
                    self.flagged = Some(active);
                    self.active = None;
                    self.running_since = None;
                    return;
                }
                self.remaining[active.index()] = after_elapsed.saturating_add(self.increment);
            }
        }

        self.started = true;
        self.active = Some(mover.opposite());
        self.running_since = Some(now);
        self.check_flag(now);
    }

    pub fn tick(&mut self, now: Instant) -> Option<Color> {
        if self.flagged.is_some() {
            return None;
        }
        self.check_flag(now)
    }

    fn check_flag(&mut self, now: Instant) -> Option<Color> {
        let active = self.active?;
        if self.remaining(active, now).is_zero() {
            self.flagged = Some(active);
            self.active = None;
            self.running_since = None;
            Some(active)
        } else {
            None
        }
    }

    pub fn stop(&mut self) {
        self.active = None;
        self.running_since = None;
    }

    pub fn active_side(&self) -> Option<Color> {
        self.active
    }

    pub fn flagged_side(&self) -> Option<Color> {
        self.flagged
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn is_active(&self, side: Color) -> bool {
        self.active == Some(side)
    }
}

pub fn format_time(remaining: Duration) -> String {
    let total_tenths = remaining.as_millis() / 100;
    let minutes = total_tenths / 600;
    let seconds = (total_tenths / 10) % 60;
    let tenths = total_tenths % 10;
    if remaining.as_secs() >= 20 {
        format!("{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}.{tenths}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_starts_after_the_first_move() {
        let mut clock = ChessClock::new(Duration::from_secs(300), Duration::from_secs(3));
        let start = Instant::now();
        assert_eq!(
            clock.remaining(Color::White, start),
            Duration::from_secs(300)
        );
        clock.press(Color::White, start);
        assert_eq!(
            clock.remaining(Color::White, start),
            Duration::from_secs(300)
        );
        assert_eq!(clock.active_side(), Some(Color::Black));
        assert!(clock.is_started());
    }

    #[test]
    fn pressing_deducts_elapsed_time_and_adds_increment() {
        let mut clock = ChessClock::new(Duration::from_secs(300), Duration::from_secs(3));
        let start = Instant::now();
        clock.press(Color::White, start);
        clock.press(Color::Black, start + Duration::from_secs(2));
        assert_eq!(
            clock.remaining(Color::Black, start + Duration::from_secs(2)),
            Duration::from_secs(301)
        );
        assert_eq!(clock.active_side(), Some(Color::White));

        clock.press(Color::White, start + Duration::from_secs(5));
        assert_eq!(
            clock.remaining(Color::White, start + Duration::from_secs(5)),
            Duration::from_secs(300)
        );
    }

    #[test]
    fn increment_does_not_rescue_a_flagged_move() {
        let mut clock = ChessClock::new(Duration::from_secs(1), Duration::from_secs(5));
        let start = Instant::now();
        clock.press(Color::White, start);
        clock.press(Color::Black, start + Duration::from_secs(2));
        assert_eq!(clock.flagged_side(), Some(Color::Black));
    }

    #[test]
    fn active_side_is_flagged_when_time_expires() {
        let mut clock = ChessClock::new(Duration::from_millis(200), Duration::ZERO);
        let start = Instant::now();
        clock.press(Color::White, start);
        assert_eq!(clock.tick(start + Duration::from_millis(100)), None);
        assert_eq!(
            clock.tick(start + Duration::from_millis(300)),
            Some(Color::Black)
        );
        assert_eq!(clock.flagged_side(), Some(Color::Black));
        assert_eq!(clock.tick(start + Duration::from_secs(1)), None);
    }

    #[test]
    fn clock_formatting_is_stable() {
        assert_eq!(format_time(Duration::from_secs(300)), "05:00");
        assert_eq!(format_time(Duration::from_millis(9500)), "0:09.5");
        assert_eq!(format_time(Duration::ZERO), "0:00.0");
    }
}
