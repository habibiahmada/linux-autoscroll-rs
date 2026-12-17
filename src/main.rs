//! Windows-like middle-click autoscroll for X11.

mod arrow;
mod overlay;
mod scroll;

use std::error::Error;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::Errno;
use rustix::time::Timespec;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

use overlay::Overlay;
use scroll::{Change, Direction, Mode, Movement};

/// Button that enters and leaves scroll mode: the physical middle button,
/// remapped so that applications never see a middle click.
const SCROLL_BUTTON: u8 = 10;
const WHEEL_UP: u8 = 4;
const WHEEL_DOWN: u8 = 5;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    let (conn, screen) = x11rb::connect(None)?;
    Autoscroll::new(&conn, screen)?.run()
}

struct Autoscroll<'a> {
    conn: &'a RustConnection,
    root: Window,
    overlay: Overlay,
    mode: Mode,
    movement: Movement,
    /// When the last wheel step was sent; `None` if the next one is due at once.
    last_step: Option<Instant>,
}

impl<'a> Autoscroll<'a> {
    fn new(conn: &'a RustConnection, screen: usize) -> Result<Self> {
        // Both extensions must be told the client's version before use.
        conn.xfixes_query_version(5, 0)?.reply()?;
        conn.xinput_xi_query_version(2, 2)?.reply()?;
        let screen = &conn.setup().roots[screen];
        let autoscroll = Self {
            conn,
            root: screen.root,
            overlay: Overlay::new(conn, screen)?,
            mode: Mode::default(),
            movement: Movement::new(0),
            last_step: None,
        };
        autoscroll.listen(false)?;
        Ok(autoscroll)
    }

    /// Asks for button events, plus motion only while scrolling: otherwise every
    /// mouse movement would wake the program up.
    fn listen(&self, motion: bool) -> Result<()> {
        let mut mask = XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_BUTTON_RELEASE;
        if motion {
            mask |= XIEventMask::RAW_MOTION;
        }
        let masks = [EventMask {
            deviceid: Device::ALL_MASTER.into(),
            mask: vec![mask],
        }];
        self.conn.xinput_xi_select_events(self.root, &masks)?;
        Ok(())
    }

    fn run(mut self) -> Result<()> {
        loop {
            let mut moved = false;
            while let Some(event) = self.conn.poll_for_event()? {
                match event {
                    Event::XinputRawButtonPress(e) => {
                        if self.is_scroll_button(e.sourceid, e.detail)?
                            && self.mode.press() == Some(Change::Enter)
                        {
                            self.enter()?;
                        }
                    }
                    Event::XinputRawButtonRelease(e) => {
                        if self.is_scroll_button(e.sourceid, e.detail)?
                            && self.mode.release() == Some(Change::Exit)
                        {
                            self.exit()?;
                        }
                    }
                    Event::XinputRawMotion(_) => moved = true,
                    Event::Error(error) => eprintln!("autoscroll-rs: {error:?}"),
                    _ => {}
                }
            }
            // Many motion events may have piled up; only the last position counts.
            if moved && self.mode != Mode::Off {
                self.follow_pointer()?;
                // The reply may have arrived together with more events.
                self.step_if_due()?;
                continue;
            }
            self.step_if_due()?;
            self.conn.flush()?;
            self.wait()?;
        }
    }

    /// Raw events carry the physical button number, so apply the device's own
    /// button map. Clicks are rare enough to read the map every time, which
    /// also keeps it right after a mouse is replugged.
    fn is_scroll_button(&self, device: u16, physical: u32) -> Result<bool> {
        // The wheel sends many events and is never the scroll button.
        if (4..=7).contains(&physical) {
            return Ok(false);
        }
        let Ok(device) = u8::try_from(device) else {
            return Ok(false);
        };
        // The device may have been unplugged meanwhile: not fatal.
        let Ok(reply) = self.conn.xinput_get_device_button_mapping(device)?.reply() else {
            return Ok(false);
        };
        let index = (physical as usize).wrapping_sub(1);
        Ok(reply.map.get(index) == Some(&SCROLL_BUTTON))
    }

    fn enter(&mut self) -> Result<()> {
        let pointer = self.conn.query_pointer(self.root)?.reply()?;
        self.movement = Movement::new(i32::from(pointer.root_y));
        self.overlay
            .show(self.conn, pointer.root_x, pointer.root_y)?;
        self.listen(true)
    }

    fn exit(&mut self) -> Result<()> {
        self.movement = Movement::new(0);
        self.overlay.hide(self.conn)?;
        self.listen(false)
    }

    fn follow_pointer(&mut self) -> Result<()> {
        let pointer = self.conn.query_pointer(self.root)?.reply()?;
        if self.movement.follow(i32::from(pointer.root_y)) {
            // React at once instead of waiting for the old interval.
            self.last_step = None;
        }
        self.overlay.update(
            self.conn,
            pointer.root_x,
            pointer.root_y,
            self.movement.direction(),
        )?;
        Ok(())
    }

    /// Time left until the next wheel step, or `None` when not scrolling.
    fn until_next_step(&self) -> Option<Duration> {
        (self.movement.direction() != Direction::Neutral).then(|| match self.last_step {
            Some(step) => self.movement.interval().saturating_sub(step.elapsed()),
            None => Duration::ZERO,
        })
    }

    fn step_if_due(&mut self) -> Result<()> {
        if self.until_next_step() != Some(Duration::ZERO) {
            return Ok(());
        }
        let wheel = if self.movement.direction() == Direction::Up {
            WHEEL_UP
        } else {
            WHEEL_DOWN
        };
        for kind in [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT] {
            self.conn
                .xtest_fake_input(kind, wheel, 0, self.root, 0, 0, 0)?;
        }
        self.last_step = Some(Instant::now());
        Ok(())
    }

    /// Sleeps until the X server sends something or the next step is due.
    fn wait(&self) -> Result<()> {
        let timeout = self.until_next_step().map(Timespec::try_from).transpose()?;
        let mut fds = [PollFd::from_borrowed_fd(
            self.conn.stream().as_fd(),
            PollFlags::IN,
        )];
        match poll(&mut fds, timeout.as_ref()) {
            Ok(_) | Err(Errno::INTR) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}
