//! The game's window on the X server.
//!
//! It takes the keyboard's events, shows each frame's pixels and names a fault in its title. In
//! a smoke run it publishes its count of presented frames and holds before each frame past the
//! one the driver lets it run to.

use std::borrow::Cow;
use std::io;

use x11rb_protocol::protocol::xproto::{
    AtomEnum, CLIENT_MESSAGE_EVENT, ChangePropertyRequest, ClientMessageEvent, CreateGCRequest,
    CreateWindowAux, CreateWindowRequest, EventMask, FOCUS_OUT_EVENT, FocusOutEvent,
    GetPropertyReply, GetPropertyRequest, ImageFormat, ImageOrder, InputFocus, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, KeyPressEvent, MapWindowRequest, NotifyDetail, PROPERTY_NOTIFY_EVENT,
    PropMode, PropertyNotifyEvent, PutImageRequest, SetInputFocusRequest, WindowClass,
};
use x11rb_protocol::x11_utils::TryParse;

use crate::present::{BYTES, HEIGHT, WIDTH};
use crate::x11::{Keymap, X};

/// The property a smoke run's driver reads the presented frames from.
pub const FRAME: &[u8] = b"SM_FRAME";
/// The property a smoke run's driver sets to the frame the window may run to.
pub const RUN_TO: &[u8] = b"SM_RUN_TO";
/// The run-to value that ends a smoke run.
pub const STOP: u32 = u32::MAX;
/// The screen depth and pixel size the window draws in.
const DEPTH: u8 = 24;
const BITS_PER_PIXEL: u8 = 32;
/// The bytes a request's header takes ahead of its image.
const PUT_IMAGE_HEADER: usize = 24;

/// What the window was told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A key went down or up.
    Key {
        /// Its keysym.
        keysym: u32,
        /// Whether it went down.
        down: bool,
    },
    /// The window lost the keyboard's focus.
    FocusOut,
    /// The window was asked to close.
    Close,
    /// The smoke driver changed the frame the window may run to.
    RunTo,
}

/// What the window decodes its events by.
struct Decoder {
    keymap: Keymap,
    run_to: u32,
    protocols: u32,
    delete: u32,
}

/// An open window.
pub struct Window {
    x: X,
    id: u32,
    gc: u32,
    frame: u32,
    decoder: Decoder,
    rows_per_strip: usize,
}

impl Window {
    /// Open a window the picture's size, titled `title`, with the keyboard's focus.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn open(title: &str) -> io::Result<Self> {
        let mut x = X::connect()?;
        let screen = x
            .setup
            .roots
            .first()
            .cloned()
            .ok_or_else(|| io::Error::other("the X server has no screen"))?;
        let drawable = x
            .setup
            .pixmap_formats
            .iter()
            .any(|format| format.depth == DEPTH && format.bits_per_pixel == BITS_PER_PIXEL);
        if screen.root_depth != DEPTH
            || !drawable
            || x.setup.image_byte_order != ImageOrder::LSB_FIRST
        {
            return Err(io::Error::other(
                "the window needs a 24-bit screen of 32-bit pixels, low byte first",
            ));
        }
        let window = x.id()?;
        let gc = x.id()?;
        let size = |pixels: usize| u16::try_from(pixels).map_err(io::Error::other);
        let aux = CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .event_mask(
                EventMask::KEY_PRESS
                    | EventMask::KEY_RELEASE
                    | EventMask::EXPOSURE
                    | EventMask::PROPERTY_CHANGE
                    | EventMask::FOCUS_CHANGE,
            );
        x.post(
            CreateWindowRequest {
                depth: screen.root_depth,
                wid: window,
                parent: screen.root,
                x: 0,
                y: 0,
                width: size(WIDTH)?,
                height: size(HEIGHT)?,
                border_width: 0,
                class: WindowClass::INPUT_OUTPUT,
                visual: screen.root_visual,
                value_list: Cow::Owned(aux),
            }
            .serialize(),
        )?;
        let protocols = x.atom(b"WM_PROTOCOLS")?;
        let delete = x.atom(b"WM_DELETE_WINDOW")?;
        let mut opened = Self {
            frame: x.atom(FRAME)?,
            decoder: Decoder {
                run_to: x.atom(RUN_TO)?,
                keymap: Keymap::read(&mut x)?,
                protocols,
                delete,
            },
            x,
            id: window,
            gc,
            rows_per_strip: 1,
        };
        opened.set_property(protocols, AtomEnum::ATOM.into(), &[delete])?;
        opened.title(title)?;
        opened.x.post(
            CreateGCRequest {
                cid: gc,
                drawable: window,
                value_list: Cow::Owned(x11rb_protocol::protocol::xproto::CreateGCAux::new()),
            }
            .serialize(),
        )?;
        opened.x.post(MapWindowRequest { window }.serialize())?;
        opened.x.post(
            SetInputFocusRequest {
                revert_to: InputFocus::PARENT,
                focus: window,
                time: 0,
            }
            .serialize(),
        )?;
        let request_bytes = usize::from(opened.x.setup.maximum_request_length).saturating_mul(4);
        opened.rows_per_strip = request_bytes
            .saturating_sub(PUT_IMAGE_HEADER)
            .checked_div(WIDTH.saturating_mul(BYTES))
            .unwrap_or(1)
            .max(1);
        opened.x.sync()?;
        Ok(opened)
    }

    /// The window's id on the server.
    #[must_use]
    pub const fn id(&self) -> u32 {
        self.id
    }

    /// Name the window `title`.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn title(&mut self, title: &str) -> io::Result<()> {
        let bytes = title.as_bytes();
        self.x.post(
            ChangePropertyRequest {
                mode: PropMode::REPLACE,
                window: self.id,
                property: AtomEnum::WM_NAME.into(),
                type_: AtomEnum::STRING.into(),
                format: 8,
                data_len: u32::try_from(bytes.len()).map_err(io::Error::other)?,
                data: Cow::Borrowed(bytes),
            }
            .serialize(),
        )
    }

    fn set_property(&mut self, property: u32, kind: u32, values: &[u32]) -> io::Result<()> {
        let data: Vec<u8> = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        self.x.post(
            ChangePropertyRequest {
                mode: PropMode::REPLACE,
                window: self.id,
                property,
                type_: kind,
                format: 32,
                data_len: u32::try_from(values.len()).map_err(io::Error::other)?,
                data: Cow::Owned(data),
            }
            .serialize(),
        )
    }

    /// Publish the count of frames presented, for a smoke run's driver.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn publish_frame(&mut self, presented: u32) -> io::Result<()> {
        self.set_property(self.frame, AtomEnum::CARDINAL.into(), &[presented])?;
        self.x.sync()
    }

    /// The frame a smoke run's driver lets the window run to; 0 before it says.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn run_to(&mut self) -> io::Result<u32> {
        let reply: GetPropertyReply = self.x.ask(
            GetPropertyRequest {
                delete: false,
                window: self.id,
                property: self.decoder.run_to,
                type_: AtomEnum::CARDINAL.into(),
                long_offset: 0,
                long_length: 1,
            }
            .serialize(),
        )?;
        Ok(reply
            .value32()
            .and_then(|mut values| values.next())
            .unwrap_or(0))
    }

    /// Show `pixels`, the whole window's, in strips each request can carry.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn present(&mut self, pixels: &[u8]) -> io::Result<()> {
        let width = u16::try_from(WIDTH).map_err(io::Error::other)?;
        let row = WIDTH.saturating_mul(BYTES);
        for (strip, chunk) in pixels
            .chunks(self.rows_per_strip.saturating_mul(row))
            .enumerate()
        {
            let top = strip.saturating_mul(self.rows_per_strip);
            self.x.post(
                PutImageRequest {
                    format: ImageFormat::Z_PIXMAP,
                    drawable: self.id,
                    gc: self.gc,
                    width,
                    height: u16::try_from(chunk.len().checked_div(row).unwrap_or(0))
                        .map_err(io::Error::other)?,
                    dst_x: 0,
                    dst_y: i16::try_from(top).map_err(io::Error::other)?,
                    left_pad: 0,
                    depth: DEPTH,
                    data: Cow::Borrowed(chunk),
                }
                .serialize(),
            )?;
        }
        Ok(())
    }

    /// The events the server has sent, without waiting. A key's repeat, a release and a press
    /// at one time, is dropped.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn events(&mut self) -> io::Result<Vec<Event>> {
        let mut raw = Vec::new();
        while let Some(event) = self.x.event()? {
            raw.push(event);
        }
        self.decoder.decode(raw)
    }

    /// Wait for the next events.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn wait(&mut self) -> io::Result<Vec<Event>> {
        let mut raw = vec![self.x.wait_event()?];
        while let Some(event) = self.x.event()? {
            raw.push(event);
        }
        self.decoder.decode(raw)
    }
}

impl Decoder {
    fn decode(&self, raw: Vec<Vec<u8>>) -> io::Result<Vec<Event>> {
        let mut keys = Vec::new();
        let mut events = Vec::new();
        for event in raw {
            let kind = event.first().map_or(0, |kind| kind & 0x7f);
            if kind == KEY_PRESS_EVENT || kind == KEY_RELEASE_EVENT {
                let (key, _) = KeyPressEvent::try_parse(&event).map_err(io::Error::other)?;
                let down = kind == KEY_PRESS_EVENT;
                if let Some(&(code, time, false, index)) = keys.last()
                    && down
                    && code == key.detail
                    && time == key.time
                {
                    keys.pop();
                    events.remove(index);
                    continue;
                }
                if let Some(keysym) = self.keymap.keysym(key.detail) {
                    keys.push((key.detail, key.time, down, events.len()));
                    events.push(Event::Key { keysym, down });
                }
            } else if kind == PROPERTY_NOTIFY_EVENT {
                let (change, _) =
                    PropertyNotifyEvent::try_parse(&event).map_err(io::Error::other)?;
                if change.atom == self.run_to {
                    events.push(Event::RunTo);
                }
            } else if kind == FOCUS_OUT_EVENT {
                let (focus, _) = FocusOutEvent::try_parse(&event).map_err(io::Error::other)?;
                // A pointer-detail FocusOut tells the window under the pointer that focus moved
                // off the root; the window never had the keyboard then.
                if focus.detail != NotifyDetail::POINTER {
                    events.push(Event::FocusOut);
                }
            } else if kind == CLIENT_MESSAGE_EVENT {
                let (message, _) =
                    ClientMessageEvent::try_parse(&event).map_err(io::Error::other)?;
                if message.type_ == self.protocols
                    && message.data.as_data32().first() == Some(&self.delete)
                {
                    events.push(Event::Close);
                }
            }
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use x11rb_protocol::protocol::xproto::{
        ClientMessageData, ClientMessageEvent, FOCUS_OUT_EVENT, FocusOutEvent, KEY_PRESS_EVENT,
        KEY_RELEASE_EVENT, KeyPressEvent, NotifyDetail, NotifyMode,
    };

    use super::{Decoder, Event};
    use crate::x11::Keymap;

    const PROTOCOLS: u32 = 40;
    const DELETE: u32 = 41;

    fn decoder() -> Decoder {
        Decoder {
            keymap: Keymap::new(8, 1, &[0x7a, 0x78]),
            run_to: 42,
            protocols: PROTOCOLS,
            delete: DELETE,
        }
    }

    fn key(code: u8, time: u32, down: bool) -> Vec<u8> {
        let event = KeyPressEvent {
            response_type: if down {
                KEY_PRESS_EVENT
            } else {
                KEY_RELEASE_EVENT
            },
            detail: code,
            sequence: 0,
            time,
            root: 0,
            event: 0,
            child: 0,
            root_x: 0,
            root_y: 0,
            event_x: 0,
            event_y: 0,
            state: 0u16.into(),
            same_screen: true,
        };
        <[u8; 32]>::from(event).to_vec()
    }

    fn decode(raw: Vec<Vec<u8>>) -> Vec<Event> {
        decoder().decode(raw).expect("the events decode")
    }

    const Z_DOWN: Event = Event::Key {
        keysym: 0x7a,
        down: true,
    };
    const Z_UP: Event = Event::Key {
        keysym: 0x7a,
        down: false,
    };

    #[test]
    fn a_repeat_of_a_held_key_is_dropped() {
        let raw = vec![
            key(8, 1, true),
            key(8, 5, false),
            key(8, 5, true),
            key(8, 9, false),
        ];
        assert_eq!(decode(raw), [Z_DOWN, Z_UP]);
    }

    #[test]
    fn a_release_and_press_at_different_times_both_count() {
        let raw = vec![key(8, 1, true), key(8, 5, false), key(8, 6, true)];
        assert_eq!(decode(raw), [Z_DOWN, Z_UP, Z_DOWN]);
    }

    #[test]
    fn another_keys_press_at_the_release_time_is_not_a_repeat() {
        let raw = vec![key(8, 5, false), key(9, 5, true)];
        let x_down = Event::Key {
            keysym: 0x78,
            down: true,
        };
        assert_eq!(decode(raw), [Z_UP, x_down]);
    }

    #[test]
    fn a_key_with_no_keysym_is_dropped() {
        assert_eq!(decode(vec![key(30, 1, true)]), []);
    }

    fn focus_out(detail: NotifyDetail) -> Vec<u8> {
        let event = FocusOutEvent {
            response_type: FOCUS_OUT_EVENT,
            detail,
            sequence: 0,
            event: 0,
            mode: NotifyMode::NORMAL,
        };
        <[u8; 32]>::from(event).to_vec()
    }

    #[test]
    fn losing_focus_is_told_unless_only_the_pointer_moved() {
        assert_eq!(
            decode(vec![focus_out(NotifyDetail::NONLINEAR)]),
            [Event::FocusOut]
        );
        assert_eq!(decode(vec![focus_out(NotifyDetail::POINTER)]), []);
    }

    fn message(type_: u32, first: u32) -> Vec<u8> {
        let event =
            ClientMessageEvent::new(32, 0, type_, ClientMessageData::from([first, 0, 0, 0, 0]));
        <[u8; 32]>::from(event).to_vec()
    }

    #[test]
    fn only_a_wm_protocols_delete_closes() {
        assert_eq!(decode(vec![message(PROTOCOLS, DELETE)]), [Event::Close]);
        assert_eq!(decode(vec![message(99, DELETE)]), []);
        assert_eq!(decode(vec![message(PROTOCOLS, 7)]), []);
    }
}
