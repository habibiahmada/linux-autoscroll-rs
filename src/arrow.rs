//! Draws the scroll cursor: black shapes with a white outline, as premultiplied
//! ARGB pixels. Shapes are described on a 32x32 grid and scaled to `SIZE`.

use crate::scroll::Direction;

/// Width and height of the scroll cursor in pixels.
pub const SIZE: u16 = 26;

const GRID: f32 = 32.0;
/// Half the width of the white outline, in grid units.
const OUTLINE: f32 = 0.75;
/// Samples per pixel along each axis, for smooth edges.
const SAMPLES: u16 = 4;

type Point = (f32, f32);

const DOT: (Point, f32) = ((16.0, 16.0), 3.0);
const UP: [Point; 3] = [(16.0, 2.0), (23.0, 10.0), (9.0, 10.0)];
const DOWN: [Point; 3] = [(16.0, 30.0), (9.0, 22.0), (23.0, 22.0)];

/// The cursor picture for `direction`, row by row.
pub fn render(direction: Direction) -> Vec<u32> {
    let mut pixels = Vec::with_capacity(usize::from(SIZE) * usize::from(SIZE));
    for y in 0..SIZE {
        for x in 0..SIZE {
            pixels.push(pixel(direction, x, y));
        }
    }
    pixels
}

fn pixel(direction: Direction, x: u16, y: u16) -> u32 {
    let (mut covered, mut white) = (0, 0);
    for sub_y in 0..SAMPLES {
        for sub_x in 0..SAMPLES {
            let distance = distance(direction, (to_grid(x, sub_x), to_grid(y, sub_y)));
            covered += u32::from(distance <= OUTLINE);
            white += u32::from(distance.abs() <= OUTLINE);
        }
    }
    let samples = u32::from(SAMPLES * SAMPLES);
    let alpha = covered * 255 / samples;
    let grey = white * 255 / samples;
    alpha << 24 | grey << 16 | grey << 8 | grey
}

fn to_grid(pixel: u16, sample: u16) -> f32 {
    (f32::from(pixel) + (f32::from(sample) + 0.5) / f32::from(SAMPLES)) * GRID / f32::from(SIZE)
}

/// Distance from `point` to the nearest edge of the picture, negative inside.
fn distance(direction: Direction, point: Point) -> f32 {
    let (centre, radius) = DOT;
    let mut nearest = (point.0 - centre.0).hypot(point.1 - centre.1) - radius;
    if direction != Direction::Down {
        nearest = nearest.min(triangle_distance(&UP, point));
    }
    if direction != Direction::Up {
        nearest = nearest.min(triangle_distance(&DOWN, point));
    }
    nearest
}

/// `corners` must be clockwise on screen.
fn triangle_distance(corners: &[Point; 3], (x, y): Point) -> f32 {
    let mut inside = true;
    let mut nearest = f32::INFINITY;
    for i in 0..3 {
        let (ax, ay) = corners[i];
        let (bx, by) = corners[(i + 1) % 3];
        let (edge_x, edge_y) = (bx - ax, by - ay);
        let (to_x, to_y) = (x - ax, y - ay);
        let along = (to_x * edge_x + to_y * edge_y) / (edge_x * edge_x + edge_y * edge_y);
        let along = along.clamp(0.0, 1.0);
        nearest = nearest.min((to_x - edge_x * along).hypot(to_y - edge_y * along));
        inside &= edge_x * to_y - edge_y * to_x >= 0.0;
    }
    if inside { -nearest } else { nearest }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLACK: u32 = 0xff00_0000;

    fn at(pixels: &[u32], x: usize, y: usize) -> u32 {
        pixels[y * usize::from(SIZE) + x]
    }

    #[test]
    fn each_direction_shows_its_own_arrows() {
        for (direction, up, down) in [
            (Direction::Neutral, BLACK, BLACK),
            (Direction::Up, BLACK, 0),
            (Direction::Down, 0, BLACK),
        ] {
            let pixels = render(direction);
            assert_eq!(at(&pixels, 12, 12), BLACK, "{direction:?} dot");
            assert_eq!(at(&pixels, 12, 6), up, "{direction:?} up arrow");
            assert_eq!(at(&pixels, 12, 19), down, "{direction:?} down arrow");
            assert_eq!(at(&pixels, 0, 0), 0, "{direction:?} corner");
        }
    }

    #[test]
    fn picture_is_symmetrical() {
        let size = usize::from(SIZE);
        let pixels = render(Direction::Neutral);
        for y in 0..size {
            for x in 0..size {
                assert_eq!(at(&pixels, x, y), at(&pixels, size - 1 - x, y));
                assert_eq!(at(&pixels, x, y), at(&pixels, x, size - 1 - y));
            }
        }
    }

    #[test]
    fn colours_are_premultiplied() {
        for pixel in render(Direction::Neutral) {
            assert!(pixel & 0xff <= pixel >> 24, "{pixel:#010x}");
        }
    }
}
