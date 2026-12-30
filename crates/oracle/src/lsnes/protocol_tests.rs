use super::{Capture, Pad, Streams, step_request, stream_request};
use oracle_record::lsnes::{RawError, blank, decode, decode_selected, read};
use oracle_record::{
    ApuAccess, ApuAccessKind, Beam, CpuMode, Cut, FrameRecord, Nmi, NmiKind, PadPoll, ScanHeight,
};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Output, Stdio};

pub(crate) struct Setting {
    name: String,
    value: std::ffi::OsString,
}

impl Setting {
    pub(crate) fn new(name: &str, value: &std::ffi::OsStr) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }
}

fn unclaimed(directory: PathBuf) -> Option<std::io::Result<PathBuf>> {
    match std::fs::create_dir(&directory) {
        Ok(()) => Some(Ok(directory)),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => None,
        Err(error) => Some(Err(error)),
    }
}

pub(crate) struct Sandbox(PathBuf);

impl Sandbox {
    pub(crate) fn new() -> Self {
        let tmp = std::env::temp_dir();
        let process = std::process::id();
        let directory = (0..=u64::MAX)
            .map(|attempt| tmp.join(format!("oracle-protocol-{process}-{attempt}")))
            .find_map(unclaimed)
            .expect("exhausted protocol test directory names")
            .expect("create protocol test directory");
        Self(directory)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    pub(crate) fn run_lua(
        &self,
        lua: &LuaScenario,
        requests: &[String],
        settings: &[Setting],
    ) -> Output {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut command = Command::new("lua");
        let _ = command
            .arg(crate_dir.join("src/lsnes/protocol_tests.lua"))
            .arg(crate_dir.join(&lua.script))
            .arg(&lua.scenario)
            .env_clear()
            .env("OH_TEST_DIR", &self.0)
            .env("OH_RECORD", self.0.join("raw"))
            .env("OH_LOG", self.0.join("errors"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for Setting { name, value } in settings {
            let _ = command.env(name, value);
        }
        let mut process = command.spawn().expect("Lua 5.2 or later");
        let mut input = process.stdin.take().expect("stdin is piped");
        write_requests(&mut input, requests);
        drop(input);
        process.wait_with_output().unwrap()
    }

    fn server(&self, scenario: &str, requests: &[String], settings: &[Setting]) -> String {
        let lua = LuaScenario::new("../../tools/oracle/lsnes_server.lua", scenario);
        let output = self.run_lua(&lua, requests, settings);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn record(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.0.join(format!("{name}.record"))).unwrap()
    }
}

fn write_requests(input: &mut ChildStdin, requests: &[String]) {
    let refused = requests
        .iter()
        .map(|request| writeln!(input, "{request}"))
        .find_map(Result::err);
    if let Some(error) = refused {
        assert_eq!(error.kind(), ErrorKind::BrokenPipe, "write request");
    }
}

pub(crate) struct LuaScenario {
    script: String,
    scenario: String,
}

impl LuaScenario {
    pub(crate) fn new(script: &str, scenario: &str) -> Self {
        Self {
            script: script.to_owned(),
            scenario: scenario.to_owned(),
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        if let Err(error) = super::remove_session_directory(&self.0) {
            super::write_cleanup_diagnostic(
                &mut std::io::stderr(),
                "Oracle protocol sandbox",
                &format!("remove test directory: {:?}", error.kind()),
            );
        }
    }
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_capture_and_stream_choices_match_the_rust_reader() {
    for capture in [Capture::Registers, Capture::Full] {
        for streams in [None, Some(Streams::Ppu), Some(Streams::PpuWithApu)] {
            check_lua_capture(capture, streams);
        }
    }
}

fn check_lua_capture(capture: Capture, streams: Option<Streams>) {
    let sandbox = Sandbox::new();
    let requests: Vec<String> = streams
        .map(|choice| stream_request(choice).to_owned())
        .into_iter()
        .chain([step_request(capture, Pad(0x8000), None), "Q".into()])
        .collect();
    let answer = sandbox.server("capture", &requests, &[]);
    let bytes = sandbox.record("first");
    assert_eq!(answer, format!("R {}\n", bytes.len()));
    let mut record = blank();
    decode_selected(&bytes, &mut record, capture, streams).unwrap();
    assert_eq!(record.cut, Cut::VblankWithoutNmi);
    assert_eq!(record.video_frame, 1);
    assert_eq!(record.pad, Pad(0x8000));
    assert_eq!(record.cpu.mode, CpuMode::Emulation);
    assert_eq!(record.cpu.a, 0x1234);
    assert_eq!(record.scan, ScanHeight::Standard);
    assert_eq!(record.wait_entry, None);
    check_captured_memories(capture, &bytes, &record);
    check_streamed(streams, &record);
}

fn check_captured_memories(capture: Capture, bytes: &[u8], record: &FrameRecord) {
    match capture {
        Capture::Registers => {
            assert_eq!(record.wram.first(), Some(&0));
            assert_eq!(
                read(bytes).err(),
                Some(RawError::ShortOfMemories(bytes.len()))
            );
        }
        Capture::Full => {
            let full = read(bytes).unwrap();
            assert_eq!(full.wram.first(), Some(&1));
            assert_eq!(full.vram.first(), Some(&0x0202));
            assert_eq!(full.cgram.first(), Some(&0x0303));
            assert_eq!(full.oam.first(), Some(&4));
            assert_eq!(full.sram.first(), Some(&5));
            assert_eq!(
                read(bytes.get(..43).expect("a short capture")).err(),
                Some(RawError::ShortOfMemories(43))
            );
        }
    }
}

fn check_streamed(streams: Option<Streams>, record: &FrameRecord) {
    match streams {
        Some(_) => {
            assert_eq!(record.ppu.inidisp, 11);
            assert_eq!(record.ppu.bgmode, 3);
            assert_eq!(record.ppu.setini, 0x40);
            assert_eq!(record.ppu.dma[7][10], 0x9A);
        }
        None => {
            assert_eq!(record.ppu, crate::PpuRegisters::default());
        }
    }
    if streams == Some(Streams::PpuWithApu) {
        assert_eq!(
            record.apu_log,
            [
                ApuAccess {
                    kind: ApuAccessKind::CpuWrite,
                    port: 1,
                    value: 0x33
                },
                ApuAccess {
                    kind: ApuAccessKind::CpuRead,
                    port: 3,
                    value: 0x56
                },
            ]
        );
    } else {
        assert_eq!(record.apu_log.len(), 0);
    }
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_boundary_reports_an_unfinished_nmi_when_no_pad_was_previewed() {
    let sandbox = Sandbox::new();
    let _ = sandbox.server(
        "running",
        &[step_request(Capture::Registers, Pad(0), None), "Q".into()],
        &[],
    );
    let mut record = blank();
    decode(&sandbox.record("first"), &mut record).unwrap();
    assert_eq!(
        record.cut,
        Cut::NmiStillRunning {
            interrupted_pc: 0x80_8343
        }
    );
    assert_eq!(record.joypad_reads, 1);
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_resumed_nmi_delivers_at_the_return_and_keeps_the_announced_pad() {
    let sandbox = Sandbox::new();
    let reply = sandbox.server(
        "resumed",
        &[
            "W 123 5678".into(),
            "V next.lss".into(),
            step_request(Capture::Registers, Pad(0x8000), Some(Pad(0x4000))),
            step_request(Capture::Full, Pad(0x4000), None),
            "Q".into(),
        ],
        &[Setting::new(
            "OH_START",
            sandbox.path().join("start.lss").as_os_str(),
        )],
    );
    assert_eq!(reply.lines().count(), 2);
    let mut first = blank();
    decode(&sandbox.record("first"), &mut first).unwrap();
    assert_eq!(
        first.cut,
        Cut::NmiReturn(Nmi {
            kind: NmiKind::Requested,
            interrupted_pc: 0x80_8343,
            pad_poll: PadPoll::Read,
        })
    );
    assert_eq!(first.video_frame, 10);
    assert_eq!(first.pad, Pad(0x8000));
    assert_eq!(first.joypad_reads, 2);
    assert_eq!(first.wait_entry, Some(Beam { v: 224, h: 1330 }));
    assert_eq!(
        (first.cpu.mode, first.cpu.pc, first.cpu.s, first.cpu.x),
        (CpuMode::Native, 0x8343, 0x1FF4, 0x00CD)
    );
    check_skipped_poll(&sandbox.record("second"));
}

fn check_skipped_poll(bytes: &[u8]) {
    let second = read(bytes).unwrap();
    assert_eq!(second.video_frame, 11);
    assert_eq!(second.pad, Pad(0x4000));
    assert_eq!(second.joypad_reads, 0);
    assert_eq!(second.nmi().unwrap().pad_poll, PadPoll::Skipped);
    assert_eq!(second.wait_entry, None);
}

#[test]
#[ignore = "requires Lua 5.2 or later"]
fn lua_rejects_retired_and_unknown_requests_and_late_apu_registration() {
    for (request, expected) in [
        ("S 0000 1", "bad request"),
        ("S 0000 other", "bad request"),
        ("S 0000 fullffff", "bad request"),
        ("S 10000 full", "bad request"),
        ("S 0000 registers 10000", "bad request"),
        ("T 0 1", "bad streams request"),
        ("T apu", "bad streams request"),
        ("T", "bad request"),
        ("W 0000 null", "bad write"),
    ] {
        let sandbox = Sandbox::new();
        let answer = sandbox.server("refuse", &[request.into(), "S 0000 full".into()], &[]);
        assert_ne!(answer.find(expected), None, "{answer}");
        assert_ne!(answer.get(..2), Some("R "));
    }
    let sandbox = Sandbox::new();
    let answer = sandbox.server(
        "late-stream",
        &[
            step_request(Capture::Registers, Pad(0), None),
            stream_request(Streams::PpuWithApu).into(),
        ],
        &[],
    );
    assert_ne!(answer.find("APU log asked for after the first step"), None);
}
