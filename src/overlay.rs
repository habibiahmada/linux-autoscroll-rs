//! The scroll cursor on screen: a small window that clicks and wheel steps pass
//! through, shown in place of the real cursor.

use x11rb::connection::Connection;
use x11rb::errors::{ConnectionError, ReplyOrIdError};
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

use crate::arrow::{self, SIZE};
use crate::scroll::Direction;

struct Picture {
    direction: Direction,
    pixmap: Pixmap,
    /// The visible part of the window, one rectangle per run of pixels.
    outline: Vec<Rectangle>,
}

pub struct Overlay {
    root: Window,
    window: Window,
    pictures: [Picture; 3],
    shown: Direction,
}

impl Overlay {
    pub fn new(conn: &RustConnection, screen: &Screen) -> Result<Self, ReplyOrIdError> {
        let (depth, visual) =
            argb_visual(screen).unwrap_or((screen.root_depth, screen.root_visual));
        let colormap = conn.generate_id()?;
        conn.create_colormap(ColormapAlloc::NONE, colormap, screen.root, visual)?;

        let window = conn.generate_id()?;
        conn.create_window(
            depth,
            window,
            screen.root,
            0,
            0,
            SIZE,
            SIZE,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            // A border pixel is required when the depth differs from the root.
            &CreateWindowAux::new()
                .override_redirect(1)
                .border_pixel(0)
                .colormap(colormap),
        )?
        .check()?;
        // Empty input shape: the pointer stays over the window underneath.
        conn.shape_rectangles(
            SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            window,
            0,
            0,
            &[],
        )?;

        let gc = conn.generate_id()?;
        conn.create_gc(gc, window, &CreateGCAux::new())?;
        let picture = |direction| -> Result<Picture, ReplyOrIdError> {
            let pixels = arrow::render(direction);
            let pixmap = conn.generate_id()?;
            conn.create_pixmap(depth, pixmap, window, SIZE, SIZE)?;
            let data: Vec<u8> = pixels.iter().flat_map(|p| p.to_ne_bytes()).collect();
            conn.put_image(
                ImageFormat::Z_PIXMAP,
                pixmap,
                gc,
                SIZE,
                SIZE,
                0,
                0,
                0,
                depth,
                &data,
            )?;
            Ok(Picture {
                direction,
                pixmap,
                outline: outline(&pixels),
            })
        };
        let pictures = [
            picture(Direction::Neutral)?,
            picture(Direction::Up)?,
            picture(Direction::Down)?,
        ];
        conn.free_gc(gc)?;

        let overlay = Self {
            root: screen.root,
            window,
            pictures,
            shown: Direction::Neutral,
        };
        overlay.draw(conn)?;
        Ok(overlay)
    }

    /// Swaps the real cursor for the scroll cursor. The X server undoes this by
    /// itself when the program ends, however it ends.
    pub fn show(&mut self, conn: &RustConnection, x: i16, y: i16) -> Result<(), ConnectionError> {
        self.update(conn, x, y, Direction::Neutral)?;
        let on_top = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
        conn.configure_window(self.window, &on_top)?;
        conn.map_window(self.window)?;
        conn.xfixes_hide_cursor(self.root)?;
        Ok(())
    }

    pub fn update(
        &mut self,
        conn: &RustConnection,
        x: i16,
        y: i16,
        direction: Direction,
    ) -> Result<(), ConnectionError> {
        if direction != self.shown {
            self.shown = direction;
            self.draw(conn)?;
        }
        let half = i32::from(SIZE) / 2;
        let position = ConfigureWindowAux::new()
            .x(i32::from(x) - half)
            .y(i32::from(y) - half);
        conn.configure_window(self.window, &position)?;
        Ok(())
    }

    pub fn hide(&self, conn: &RustConnection) -> Result<(), ConnectionError> {
        conn.unmap_window(self.window)?;
        conn.xfixes_show_cursor(self.root)?;
        Ok(())
    }

    fn draw(&self, conn: &RustConnection) -> Result<(), ConnectionError> {
        let Some(picture) = self.pictures.iter().find(|p| p.direction == self.shown) else {
            return Ok(());
        };
        // As the window background, the server repaints the picture by itself.
        let background = ChangeWindowAttributesAux::new().background_pixmap(picture.pixmap);
        conn.change_window_attributes(self.window, &background)?;
        conn.shape_rectangles(
            SO::SET,
            SK::BOUNDING,
            ClipOrdering::YX_BANDED,
            self.window,
            0,
            0,
            &picture.outline,
        )?;
        conn.clear_area(false, self.window, 0, 0, 0, 0)?;
        Ok(())
    }
}

/// A visual with transparency, for smooth edges when a compositor is running.
fn argb_visual(screen: &Screen) -> Option<(u8, Visualid)> {
    let depth = screen.allowed_depths.iter().find(|d| d.depth == 32)?;
    let visual = depth
        .visuals
        .iter()
        .find(|v| v.class == VisualClass::TRUE_COLOR)?;
    Some((depth.depth, visual.visual_id))
}

fn outline(pixels: &[u32]) -> Vec<Rectangle> {
    let mut runs: Vec<Rectangle> = Vec::new();
    for (y, row) in (0i16..).zip(pixels.chunks(usize::from(SIZE))) {
        let mut previous_visible = false;
        for (x, pixel) in (0i16..).zip(row) {
            let visible = *pixel != 0;
            if visible && previous_visible {
                if let Some(run) = runs.last_mut() {
                    run.width += 1;
                }
            } else if visible {
                runs.push(Rectangle {
                    x,
                    y,
                    width: 1,
                    height: 1,
                });
            }
            previous_visible = visible;
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_covers_exactly_the_visible_pixels() {
        let pixels = arrow::render(Direction::Neutral);
        let mut covered = vec![false; pixels.len()];
        for run in outline(&pixels) {
            for x in run.x..run.x + run.width as i16 {
                covered[run.y as usize * usize::from(SIZE) + x as usize] = true;
            }
        }
        let visible: Vec<bool> = pixels.iter().map(|p| *p != 0).collect();
        assert_eq!(covered, visible);
    }
}
