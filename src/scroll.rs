//! Scroll rules: when scroll mode is on, which way to scroll and how fast.

use std::time::Duration;

/// Speed: lower is faster.
const DELAY: f64 = 5.0;
/// Pixels above and below the click point where scrolling pauses.
const DEAD_AREA: i32 = 2;
/// Time between wheel steps when the pointer is close to the click point.
const SLOWEST: Duration = Duration::from_millis(500);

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
    let past_dead_area = f64::from(distance - DEAD_AREA);
    let interval = if past_dead_area <= DELAY * 2.0 {
        SLOWEST
    } else {
        Duration::from_secs_f64(DELAY / past_dead_area)
    };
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

    #[test]
    fn slow_near_the_click_point_then_faster_with_distance() {
        assert_eq!(motion(100, 112).1, SLOWEST);
        // 13 px away: 5 / (13 - 2) s.
        assert_eq!(motion(100, 113).1, Duration::from_secs_f64(5.0 / 11.0));
        assert_eq!(motion(600, 98).1, Duration::from_millis(10));
        assert_eq!(motion(98, 600).1, Duration::from_millis(10));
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
