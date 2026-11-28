//! One connection to the X server named by `DISPLAY`, over its local socket: x11rb-protocol
//! encodes and decodes the requests, replies and events, and std moves the bytes.

use std::borrow::Cow;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;

use x11rb_protocol::DiscardMode;
use x11rb_protocol::connect::Connect;
use x11rb_protocol::connection::{Connection, ReplyFdKind};
use x11rb_protocol::id_allocator::IdAllocator;
use x11rb_protocol::packet_reader::PacketReader;
use x11rb_protocol::parse_display::ParsedDisplay;
use x11rb_protocol::protocol::xproto::{
    Atom, GetInputFocusRequest, InternAtomReply, InternAtomRequest, Screen, Setup,
};
use x11rb_protocol::x11_utils::TryParse;
use x11rb_protocol::xauth::Family;

/// A request serialized with its parts.
pub type Request<'a, const N: usize> = x11rb_protocol::BufWithFds<[Cow<'a, [u8]>; N]>;

fn fault(why: &impl ToString) -> io::Error {
    io::Error::other(why.to_string())
}

/// An open connection and the server's setup.
pub struct X {
    stream: UnixStream,
    connection: Connection,
    reader: PacketReader,
    ids: IdAllocator,
    /// The screen `DISPLAY` names.
    pub screen: Screen,
    /// What the server told us as we connected.
    pub setup: Setup,
}

/// The display and screen numbers of `parsed`, the display `DISPLAY` names, if it is local.
fn local(parsed: &ParsedDisplay) -> io::Result<(u16, u16)> {
    if parsed.host.is_empty() && parsed.protocol.is_none() {
        Ok((parsed.display, parsed.screen))
    } else {
        Err(fault(
            &"DISPLAY names a host or protocol; only local displays (:N or :N.S) are supported",
        ))
    }
}

/// An X error packet as an error.
fn x_error(packet: &[u8]) -> io::Error {
    let byte = |at: usize| packet.get(at).copied().unwrap_or(0);
    fault(&format!(
        "X error {} on request {}.{}",
        byte(1),
        byte(10),
        u16::from_le_bytes([byte(8), byte(9)])
    ))
}

impl X {
    /// Connect to `$DISPLAY` over its local socket, authorized by `$XAUTHORITY` if it names a
    /// cookie for this host.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn connect() -> io::Result<Self> {
        let parsed = x11rb_protocol::parse_display::parse_display(None)
            .map_err(|error| fault(&format!("DISPLAY: {error}")))?;
        let (display, screen) = local(&parsed)?;
        let path = format!("/tmp/.X11-unix/X{display}");
        let mut stream = UnixStream::connect(&path)
            .map_err(|error| fault(&format!("display :{display} at {path}: {error}")))?;
        let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        let (mut connect, request) = Connect::new(Family::LOCAL, host.trim().as_bytes(), display)
            .map_err(|error| fault(&error))?;
        stream.write_all(&request)?;
        loop {
            let read = stream.read(connect.buffer())?;
            if read == 0 {
                return Err(fault(&"the X server closed the connection during setup"));
            }
            if connect.advance(read) {
                break;
            }
        }
        let setup = connect.into_setup().map_err(|error| fault(&error))?;
        let screen = setup
            .roots
            .get(usize::from(screen))
            .cloned()
            .ok_or_else(|| fault(&format!("display :{display} has no screen {screen}")))?;
        let ids = IdAllocator::new(setup.resource_id_base, setup.resource_id_mask)
            .map_err(|error| fault(&error))?;
        Ok(Self {
            stream,
            connection: Connection::new(),
            reader: PacketReader::new(),
            ids,
            screen,
            setup,
        })
    }

    /// A new resource id.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn id(&mut self) -> io::Result<u32> {
        self.ids
            .generate_id()
            .ok_or_else(|| fault(&"no resource ids left"))
    }

    /// Send `request`, which answers as `kind` says, and give its sequence number.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn send<const N: usize>(
        &mut self,
        request: Request<'_, N>,
        kind: ReplyFdKind,
    ) -> io::Result<u64> {
        let sequence = loop {
            if let Some(sequence) = self.connection.send_request(kind) {
                break sequence;
            }
            let (sync, _) = GetInputFocusRequest {}.serialize();
            let sequence = self
                .connection
                .send_request(ReplyFdKind::ReplyWithoutFDs)
                .ok_or_else(|| fault(&"the connection refused a sync"))?;
            for part in &sync {
                self.stream.write_all(part)?;
            }
            self.connection
                .discard_reply(sequence, DiscardMode::DiscardReplyAndError);
        };
        let (parts, _) = request;
        for part in &parts {
            self.stream.write_all(part)?;
        }
        Ok(sequence)
    }

    /// Send a request that has no reply.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn post<const N: usize>(&mut self, request: Request<'_, N>) -> io::Result<()> {
        self.send(request, ReplyFdKind::NoReply).map(drop)
    }

    /// Send a request and wait for its reply.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn ask<const N: usize, T: TryParse>(&mut self, request: Request<'_, N>) -> io::Result<T> {
        let sequence = self.send(request, ReplyFdKind::ReplyWithoutFDs)?;
        let reply = self.reply(sequence)?;
        T::try_parse(&reply)
            .map(|(parsed, _)| parsed)
            .map_err(|error| fault(&error))
    }

    /// Wait until the server has handled every request sent so far.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn sync(&mut self) -> io::Result<()> {
        let sequence = self.send(
            GetInputFocusRequest {}.serialize(),
            ReplyFdKind::ReplyWithoutFDs,
        )?;
        self.reply(sequence).map(drop)
    }

    /// The atom named `name`, made if it doesn't exist.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn atom(&mut self, name: &[u8]) -> io::Result<Atom> {
        let reply: InternAtomReply = self.ask(
            InternAtomRequest {
                only_if_exists: false,
                name: Cow::Borrowed(name),
            }
            .serialize(),
        )?;
        Ok(reply.atom)
    }

    fn pump(&mut self, blocking: bool) -> io::Result<bool> {
        self.stream.set_nonblocking(!blocking)?;
        let result = self.stream.read(self.reader.buffer());
        self.stream.set_nonblocking(false)?;
        let read = match result {
            Ok(0) => return Err(fault(&"the X server closed the connection")),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(error) => return Err(error),
        };
        if let Some(packet) = self.reader.advance(read) {
            self.connection.enqueue_packet(packet);
        }
        Ok(true)
    }

    fn reply(&mut self, sequence: u64) -> io::Result<Vec<u8>> {
        loop {
            if let Some((reply, _)) = self.connection.poll_for_reply_or_error(sequence) {
                if reply.first() == Some(&0) {
                    return Err(x_error(&reply));
                }
                return Ok(reply);
            }
            self.pump(true)?;
        }
    }

    /// The next event, or the error of a request that has no reply, as an error.
    fn queued(&mut self) -> io::Result<Option<Vec<u8>>> {
        match self.connection.poll_for_event_with_sequence() {
            Some((event, _)) if event.first() == Some(&0) => Err(x_error(&event)),
            queued => Ok(queued.map(|(event, _)| event)),
        }
    }

    /// The next event the server has sent, if any, without waiting.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn event(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            if let Some(event) = self.queued()? {
                return Ok(Some(event));
            }
            if !self.pump(false)? {
                return Ok(None);
            }
        }
    }

    /// The next event, waiting for it.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn wait_event(&mut self) -> io::Result<Vec<u8>> {
        loop {
            if let Some(event) = self.queued()? {
                return Ok(event);
            }
            self.pump(true)?;
        }
    }
}

/// The keyboard's keysyms by keycode: the first of each keycode's.
pub struct Keymap {
    first: u8,
    keysyms: Vec<u32>,
}

impl Keymap {
    /// The server's keyboard mapping.
    ///
    /// # Errors
    /// The connection's I/O error, or an error the X server reports.
    pub fn read(x: &mut X) -> io::Result<Self> {
        use x11rb_protocol::protocol::xproto::{
            GetKeyboardMappingReply, GetKeyboardMappingRequest,
        };
        let (first, last) = (x.setup.min_keycode, x.setup.max_keycode);
        let reply: GetKeyboardMappingReply = x.ask(
            GetKeyboardMappingRequest {
                first_keycode: first,
                count: last.saturating_sub(first).saturating_add(1),
            }
            .serialize(),
        )?;
        Ok(Self::new(first, reply.keysyms_per_keycode, &reply.keysyms))
    }

    /// The map of `keysyms`, `per` to each keycode from `first`.
    #[must_use]
    pub fn new(first: u8, per: u8, keysyms: &[u32]) -> Self {
        let per = usize::from(per).max(1);
        Self {
            first,
            keysyms: keysyms.iter().step_by(per).copied().collect(),
        }
    }

    /// The keysym of keycode `code`, if it has one.
    #[must_use]
    pub fn keysym(&self, code: u8) -> Option<u32> {
        self.keysyms
            .get(usize::from(code.checked_sub(self.first)?))
            .copied()
    }

    /// The first keycode whose keysym is `keysym`.
    #[must_use]
    pub fn keycode(&self, keysym: u32) -> Option<u8> {
        let index = self.keysyms.iter().position(|&each| each == keysym)?;
        self.first.checked_add(u8::try_from(index).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use x11rb_protocol::parse_display::parse_display;

    use super::{Keymap, local};

    #[test]
    fn a_local_display_gives_its_display_and_screen() {
        let parsed = parse_display(Some(":3.1")).expect(":3.1 parses");
        assert_eq!(local(&parsed).ok(), Some((3, 1)));
    }

    #[test]
    fn a_display_with_a_host_or_protocol_is_refused_naming_display() {
        for name in ["localhost:10.0", "tcp/host:0"] {
            let parsed = parse_display(Some(name)).expect("the name parses");
            let error = local(&parsed).expect_err(name).to_string();
            assert!(
                error.contains("DISPLAY") && error.contains("local"),
                "{error}"
            );
        }
    }

    #[test]
    fn the_keymap_reads_each_keycodes_first_keysym() {
        let map = Keymap::new(8, 2, &[0x61, 0x41, 0x62, 0x42, 0xff1b, 0]);
        assert_eq!(map.keysym(8), Some(0x61));
        assert_eq!(map.keysym(10), Some(0xff1b));
        assert_eq!(map.keysym(7), None);
        assert_eq!(map.keysym(11), None);
        assert_eq!(map.keycode(0x62), Some(9));
        assert_eq!(map.keycode(0x42), None);
    }
}
