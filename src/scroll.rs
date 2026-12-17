//! Scroll rules: when scroll mode is on, which way to scroll and how fast.

use std::time::Duration;

/// Wheel steps per second right next to the click point.
const MIN_SPEED: f64 = 2.0;
/// Wheel steps per second added at 100 pixels from the click point.
const SPEED: f64 = 20.0;
/// How sharply speed grows with distance: 1 is a straight line, higher keeps it
/// slow nearby and makes it faster far away.
const ACCELERATION: f64 = 1.6;
/// More wheel steps per second than this can pile up in slow applications.
const MAX_SPEED: f64 = 200.0;
/// Pixels above and below the click point where scrolling pauses.
const DEAD_AREA: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Neutral,
    Up,
    Down,
}

/// Direction and time between wheel steps for a pointer at `y`, when scroll
/// mode was entered at `origin_y`.
pub fn motion(origin_y: i32, y: i32) -> (Direction, Duration) {
    let distance = (origin_y - y).abs();
    let direction = if distance <= DEAD_AREA {
        Direction::Neutral
    } else if y < origin_y {
        Direction::Up
    } else {
        Direction::Down
    };
    let past_dead_area = f64::from((distance - DEAD_AREA).max(0));
    let speed = MIN_SPEED + SPEED * (past_dead_area / 100.0).powf(ACCELERATION);
    let interval = Duration::from_secs_f64(1.0 / speed.min(MAX_SPEED));
    (direction, interval)
}

/// Turns clicks of the scroll button into entering and leaving scroll mode.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    /// Entered, but the button that entered it is still held down.
    Entering,
    On,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Enter,
    Exit,
}

impl Mode {
    pub fn press(&mut self) -> Option<Change> {
        if *self != Mode::Off {
            return None;
        }
        *self = Mode::Entering;
        Some(Change::Enter)
    }

    pub fn release(&mut self) -> Option<Change> {
        match self {
            Mode::Off => None,
            Mode::Entering => {
                *self = Mode::On;
                None
            }
            Mode::On => {
                *self = Mode::Off;
                Some(Change::Exit)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_area_is_two_pixels_each_way() {
        for y in 98..=102 {
            assert_eq!(motion(100, y).0, Direction::Neutral, "y = {y}");
        }
        assert_eq!(motion(100, 97).0, Direction::Up);
        assert_eq!(motion(100, 103).0, Direction::Down);
    }

    /// Wheel steps per second at `distance` pixels below the click point.
    fn speed(distance: i32) -> f64 {
        1.0 / motion(0, distance).1.as_secs_f64()
    }

    #[test]
    fn slow_near_the_click_point_and_much_faster_far_away() {
        assert!(speed(10) < 3.0);
        assert!((speed(102) - 22.0).abs() < 0.1);
        // More than twice as fast at twice the distance.
        assert!(speed(202) > 2.5 * speed(102));
        assert!((speed(1000) - MAX_SPEED).abs() < 0.1);
    }

    #[test]
    fn same_speed_up_and_down() {
        assert_eq!(motion(500, 300).1, motion(500, 700).1);
    }

    #[test]
    fn first_click_enters_and_the_next_release_exits() {
        let mut mode = Mode::default();
        assert_eq!(mode.release(), None);
        assert_eq!(mode.press(), Some(Change::Enter));
        assert_eq!(mode.release(), None);
        assert_eq!(mode.press(), None);
        assert_eq!(mode.release(), Some(Change::Exit));
        assert_eq!(mode.press(), Some(Change::Enter));
    }
}
