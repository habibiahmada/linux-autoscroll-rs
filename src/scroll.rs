//! Scroll rules: when scroll mode is on, which way to scroll and how fast.

use std::time::Duration;

/// Wheel steps per second at the start of a movement.
const MIN_SPEED: f64 = 2.0;
/// Wheel steps per second added after moving 100 pixels.
const SPEED: f64 = 20.0;
/// How sharply speed grows with distance: 1 is a straight line, higher keeps it
/// slow for short movements and makes it faster for long ones.
const ACCELERATION: f64 = 1.6;
/// More wheel steps per second than this can pile up in slow applications.
const MAX_SPEED: f64 = 200.0;
/// Pixels to move after the click before scrolling starts.
const DEAD_AREA: i32 = 2;
/// Pixels to move back before the scroll direction turns around, so that a
/// shaky hand does not flip it.
const TURN_AREA: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Neutral,
    Up,
    Down,
}

/// Follows the pointer up and down. Distance is measured from where the current
/// movement started: the click point, or the last place the pointer turned back.
#[derive(Debug)]
pub struct Movement {
    direction: Direction,
    start: i32,
    /// The furthest point reached in the current direction.
    furthest: i32,
}

impl Movement {
    pub fn new(y: i32) -> Self {
        Self {
            direction: Direction::Neutral,
            start: y,
            furthest: y,
        }
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Takes the new pointer position. Returns whether the direction changed.
    pub fn follow(&mut self, y: i32) -> bool {
        let back = y - self.furthest;
        let direction = match self.direction {
            Direction::Neutral if back < -DEAD_AREA => Direction::Up,
            Direction::Neutral if back > DEAD_AREA => Direction::Down,
            Direction::Up if back > TURN_AREA => Direction::Down,
            Direction::Down if back < -TURN_AREA => Direction::Up,
            unchanged => unchanged,
        };
        let changed = direction != self.direction;
        if changed {
            self.direction = direction;
            self.start = self.furthest;
            self.furthest = y;
        }
        self.furthest = match direction {
            Direction::Neutral => self.furthest,
            Direction::Up => self.furthest.min(y),
            Direction::Down => self.furthest.max(y),
        };
        changed
    }

    /// Time between wheel steps.
    pub fn interval(&self) -> Duration {
        let distance = f64::from((self.furthest - self.start).abs());
        let speed = MIN_SPEED + SPEED * (distance / 100.0).powf(ACCELERATION);
        Duration::from_secs_f64(1.0 / speed.min(MAX_SPEED))
    }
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

    fn moved(path: &[i32]) -> Movement {
        let mut movement = Movement::new(path[0]);
        for y in &path[1..] {
            movement.follow(*y);
        }
        movement
    }

    fn speed(movement: &Movement) -> f64 {
        1.0 / movement.interval().as_secs_f64()
    }

    #[test]
    fn starts_after_leaving_the_dead_area() {
        assert_eq!(moved(&[100, 98, 102]).direction(), Direction::Neutral);
        assert_eq!(moved(&[100, 97]).direction(), Direction::Up);
        assert_eq!(moved(&[100, 103]).direction(), Direction::Down);
    }

    #[test]
    fn short_movements_are_slow_and_long_ones_fast() {
        assert!(speed(&moved(&[0, 10])) < 3.0);
        assert!((speed(&moved(&[0, 100])) - 22.0).abs() < 0.1);
        assert!(speed(&moved(&[0, 200])) > 2.5 * speed(&moved(&[0, 100])));
        assert!((speed(&moved(&[0, 1000])) - MAX_SPEED).abs() < 0.1);
    }

    #[test]
    fn turning_back_starts_slowly_the_other_way() {
        // Still far below the click point, but moving up.
        let mut movement = moved(&[0, 400]);
        assert!(movement.follow(390));
        assert_eq!(movement.direction(), Direction::Up);
        assert!(speed(&movement) < 3.0);
        // 100 px from the turning point, not 300 px from the click point.
        assert!(!movement.follow(300));
        assert!((speed(&movement) - 22.0).abs() < 0.1);
    }

    #[test]
    fn a_shaky_hand_changes_nothing() {
        let mut movement = moved(&[0, 100]);
        let before = movement.interval();
        assert!(!movement.follow(96));
        assert_eq!(movement.direction(), Direction::Down);
        assert_eq!(movement.interval(), before);
    }

    #[test]
    fn same_speed_up_and_down() {
        assert_eq!(moved(&[500, 300]).interval(), moved(&[500, 700]).interval());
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
