//! The application's smoke run: it plays a new game at Ceres under Xvfb twice, once with the
//! keyboard still and once with keys pressed at given frames, and checks that each window
//! shows the picture the game composed and that the keys changed it.
//!
//! `smoke SUPER_METROID` runs the application at that path. The driver lets the window run to
//! each scripted frame, presses or lets go of the keys there through XTEST, and lets it run on,
//! so every run plays the same frames. It prints the revision, the start, the key script and a
//! digest of each run's last picture; the pictures themselves come from the ROM and stay in the
//! run's folder.

use std::borrow::Cow;
use std::hash::Hasher;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use x11rb_protocol::protocol::xproto::{
    AtomEnum, ChangePropertyRequest, ChangeWindowAttributesAux, ChangeWindowAttributesRequest,
    EventMask, GetImageReply, GetImageRequest, GetPropertyReply, GetPropertyRequest, ImageFormat,
    PropMode, QueryExtensionReply, QueryExtensionRequest,
};
use x11rb_protocol::protocol::xtest::FakeInputRequest;

use app::present::{HEIGHT, WIDTH};
use app::x11::{Keymap, X};
use app::{pad, window};

/// The frames each run plays.
const FRAMES: u32 = 600;
/// The keys the second run presses: each is held from the first frame to the second. She runs
/// and jumps off the elevator's platform, drifts left over the shaft, falls into the screen
/// below and runs right, so the mini-map moves to the room's next row.
const SCRIPT: [(u32, u32, u32); 6] = [
    (220, 232, pad::RIGHT),
    (220, 232, pad::Z),
    (222, 256, pad::X),
    (240, 248, pad::LEFT),
    (430, FRAMES, pad::RIGHT),
    (430, FRAMES, pad::Z),
];
/// XTEST's key press and release.
const KEY_DOWN: u8 = 2;
const KEY_UP: u8 = 3;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "smoke: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let (Some(app), None) = (arguments.next(), arguments.next()) else {
        return Err(io::Error::other("usage: smoke SUPER_METROID"));
    };
    let folder = std::env::temp_dir().join(format!("sm-smoke-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let still = play(Path::new(&app), &folder.join("still.bgrx"), &[])?;
    let keys = play(Path::new(&app), &folder.join("keys.bgrx"), &SCRIPT)?;
    if still == keys {
        return Err(io::Error::other("the keys did not change the picture"));
    }
    let revision = Command::new("git")
        .args(["rev-parse", "--short=9", "HEAD"])
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .unwrap_or_default();
    let script: Vec<String> = SCRIPT
        .iter()
        .map(|(from, to, keysym)| format!("{keysym:#06x}@{from}-{to}"))
        .collect();
    writeln!(
        io::stdout(),
        "SMOKE OK revision={} start=ceres frames={FRAMES} keys={} still={still:016x} pressed={keys:016x} pictures={}",
        revision.trim(),
        script.join(","),
        folder.display()
    )
}

/// Play `FRAMES` frames with `script`'s keys, check the window shows what the game composed,
/// and give the picture's digest.
fn play(app: &Path, dump: &Path, script: &[(u32, u32, u32)]) -> io::Result<u64> {
    let mut child = Command::new(app)
        .arg("ceres")
        .env("SM_SMOKE", dump)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut line = String::new();
    if let Some(stdout) = child.stdout.take() {
        BufReader::new(stdout).read_line(&mut line)?;
    }
    let window: u32 = line
        .strip_prefix("window ")
        .and_then(|id| id.trim().parse().ok())
        .ok_or_else(|| io::Error::other("the application named no window"))?;
    let mut driver = Driver::connect(window)?;
    let mut changes: Vec<(u32, u32, bool)> = script
        .iter()
        .flat_map(|&(from, to, keysym)| [(from, keysym, true), (to, keysym, false)])
        .collect();
    changes.sort_unstable();
    for (frame, keysym, down) in changes {
        driver.run_to(frame)?;
        driver.key(keysym, down)?;
    }
    driver.run_to(FRAMES)?;
    let shown = driver.capture()?;
    driver.set_run_to(window::STOP)?;
    if !child.wait()?.success() {
        return Err(io::Error::other("the application failed"));
    }
    let composed = std::fs::read(dump)?;
    if shown != composed {
        return Err(io::Error::other(
            "the window does not show the composed picture",
        ));
    }
    let mut digest = data::digest::Digest::default();
    digest.write(&composed);
    Ok(digest.finish())
}

/// The driver's connection and the application's window.
struct Driver {
    x: X,
    window: u32,
    keymap: Keymap,
    frame: u32,
    run_to: u32,
    xtest: u8,
    root: u32,
}

impl Driver {
    fn connect(window: u32) -> io::Result<Self> {
        let mut x = X::connect()?;
        let root = x.screen.root;
        let xtest: QueryExtensionReply = x.ask(
            QueryExtensionRequest {
                name: Cow::Borrowed(b"XTEST"),
            }
            .serialize(),
        )?;
        if !xtest.present {
            return Err(io::Error::other("the X server has no XTEST"));
        }
        x.post(
            ChangeWindowAttributesRequest {
                window,
                value_list: Cow::Owned(
                    ChangeWindowAttributesAux::new()
                        .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY),
                ),
            }
            .serialize(),
        )?;
        Ok(Self {
            frame: x.atom(window::FRAME)?,
            run_to: x.atom(window::RUN_TO)?,
            keymap: Keymap::read(&mut x)?,
            x,
            window,
            xtest: xtest.major_opcode,
            root,
        })
    }

    fn set_run_to(&mut self, frame: u32) -> io::Result<()> {
        self.x.post(
            ChangePropertyRequest {
                mode: PropMode::REPLACE,
                window: self.window,
                property: self.run_to,
                type_: AtomEnum::CARDINAL.into(),
                format: 32,
                data_len: 1,
                data: Cow::Owned(frame.to_le_bytes().to_vec()),
            }
            .serialize(),
        )?;
        self.x.sync()
    }

    /// Let the window run to `frame` and wait until it has presented it. The window's
    /// structure events wake the wait if it goes away, and asking for its frame then fails.
    fn run_to(&mut self, frame: u32) -> io::Result<()> {
        self.set_run_to(frame)?;
        while self.presented()? < frame {
            self.x.wait_event()?;
        }
        Ok(())
    }

    fn presented(&mut self) -> io::Result<u32> {
        let reply: GetPropertyReply = self.x.ask(
            GetPropertyRequest {
                delete: false,
                window: self.window,
                property: self.frame,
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

    fn key(&mut self, keysym: u32, down: bool) -> io::Result<()> {
        let detail = self
            .keymap
            .keycode(keysym)
            .ok_or_else(|| io::Error::other(format!("no key for {keysym:#x}")))?;
        self.x.post(
            FakeInputRequest {
                type_: if down { KEY_DOWN } else { KEY_UP },
                detail,
                time: 0,
                root: self.root,
                root_x: 0,
                root_y: 0,
                deviceid: 0,
            }
            .serialize(self.xtest),
        )?;
        self.x.sync()
    }

    fn capture(&mut self) -> io::Result<Vec<u8>> {
        let reply: GetImageReply = self.x.ask(
            GetImageRequest {
                format: ImageFormat::Z_PIXMAP,
                drawable: self.window,
                x: 0,
                y: 0,
                width: u16::try_from(WIDTH).map_err(io::Error::other)?,
                height: u16::try_from(HEIGHT).map_err(io::Error::other)?,
                plane_mask: u32::MAX,
            }
            .serialize(),
        )?;
        Ok(reply.data)
    }
}
