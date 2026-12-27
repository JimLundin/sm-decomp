use super::*;
use crate::record::{Nmi, NmiKind};

const RTI: u32 = 0x80_9601;

fn nmi_return() -> Cut {
    Cut::NmiReturn(Nmi {
        kind: NmiKind::Requested,
        interrupted_pc: 0x80_8343,
        pad_poll: crate::PadPoll::Read,
    })
}

fn trace(log: &Path, start: TraceStart) -> Trace {
    Trace {
        log: log.to_owned(),
        read: 0,
        rti: RTI,
        detail: TraceDetail::Beam,
        carried: Vec::new(),
        start,
    }
}

fn pcs(hits: &[Hit]) -> Vec<u32> {
    hits.iter().map(|hit| hit.pc).collect()
}

#[test]
fn measurements_read_the_trace_peek_in_wram_order() {
    let Some(TraceLine::Hit(hit)) =
        Trace::parse("pc 900000 10 0 a10b0c0d", TraceDetail::Memory, RTI)
    else {
        panic!("expected a watched instruction hit");
    };
    assert_eq!(hit.peek, [0xa1, 0x0b, 0x0c, 0x0d]);
    assert!(Trace::parse("pc 900000 10 0", TraceDetail::Memory, RTI).is_none());
}

#[test]
fn the_committed_lock_pins_the_server_this_build_runs() {
    const LSNES_LOCK_TEXT: &str = include_str!("../../../../scenarios/locks/lsnes.toml");
    let lock = crate::lock::Lock::parse(LSNES_LOCK_TEXT).expect("valid capture lock");
    assert_eq!(lock.header.oracle.server, server_sha256());
}

#[test]
fn the_trace_splits_its_hits_at_each_cut() -> std::io::Result<()> {
    let directory = std::env::temp_dir().join(format!("trace-test-{}", std::process::id()));
    std::fs::create_dir(&directory)?;
    let log = directory.join("trace.log");
    let owed = "pc 900000 10 0\npc 809601 250 0\npc 900001 20 0\ncut 1\npc 809601 244 0\npc 900002 88 0\ncut 2\n";
    let early = "pc 900003 30 0\npc 809601 235 0\npc 900004 238 0\ncut 3\npc 900005 50 0\ncut 4\n";
    let written = std::fs::write(&log, format!("{owed}{early}"));
    assert!(written.is_ok());
    let mut resumed = trace(&log, TraceStart::DiscardUntilReturn);
    let steps: Vec<Option<Vec<u32>>> = [
        nmi_return(),
        nmi_return(),
        nmi_return(),
        Cut::VblankWithoutNmi,
    ]
    .into_iter()
    .map(|cut| resumed.take(cut).ok().as_deref().map(pcs))
    .collect();
    assert_eq!(
        steps,
        [
            Some(Vec::from([0x90_0001])),
            Some(Vec::from([0x90_0002])),
            Some(Vec::from([0x90_0003])),
            Some(Vec::from([0x90_0004, 0x90_0005])),
        ]
    );
    let cursor = resumed.read;
    std::fs::write(&log, "").unwrap();
    assert!(matches!(
        resumed.take(nmi_return()),
        Err(Cause::Record(reason)) if reason.contains("no cut line")
    ));
    assert_eq!(resumed.read, cursor);
    std::fs::remove_dir_all(directory)
}

#[test]
fn a_watch_outside_the_bus_is_refused_before_starting_the_emulator() {
    assert!(matches!(
        Lsnes::open_watching(&[], Start::PowerOn, &[0xff_ffff, 0x100_0000]),
        Err(OracleError::Watch)
    ));
}

#[test]
fn a_record_announcement_has_one_decimal_size() {
    let (sender, replies) = mpsc::channel();
    sender.send(Ok("lsnes startup".to_owned())).unwrap();
    sender.send(Ok("R 43".to_owned())).unwrap();
    assert_eq!(announced_size(&replies, Duration::ZERO).unwrap(), 43);
    for invalid in ["R", "R ", "R +43", "R 43 ", "R 43 trailing"] {
        sender.send(Ok(invalid.to_owned())).unwrap();
        assert!(matches!(
            announced_size(&replies, Duration::ZERO),
            Err(Cause::Record(_))
        ));
    }
}

#[test]
fn only_a_complete_trace_cut_advances_the_byte_cursor() {
    let log = std::env::temp_dir().join(format!("trace-append-{}.log", std::process::id()));
    let mut reading = trace(&log, TraceStart::FirstCut);
    std::fs::write(&log, "pc 900000 10 0\r\ncut 1\r\n").unwrap();
    assert_eq!(pcs(&reading.take(nmi_return()).unwrap()), [0x90_0000]);
    assert_eq!(reading.read, std::fs::metadata(&log).unwrap().len());
    let mut first_cut = trace(&log, TraceStart::FirstCut);
    for invalid in [
        b"cut \xff\ncut\n".as_slice(),
        b"cut 1",
        b"cut wrong\n",
        b"cut 1 extra\n",
        b"pc 900000 10 0 a10b0c0d extra\ncut 1\n",
    ] {
        std::fs::write(&log, invalid).unwrap();
        assert!(first_cut.take(nmi_return()).is_err());
        assert_eq!(first_cut.read, 0);
    }
    let mut writer = std::fs::File::create(&log).unwrap();
    writer
        .write_all(b"pc 900000 10 0\npc 809601 235 0\npc 900002 238 0\ncut 1\npc 900001 20 0\ncut ")
        .unwrap();
    assert_eq!(pcs(&first_cut.take(nmi_return()).unwrap()), [0x90_0000]);
    let first_end = first_cut.read;
    let Err(Cause::Record(reason)) = first_cut.take(nmi_return()) else {
        panic!("an incomplete cut must fail");
    };
    assert!(reason.contains(&format!("line 2 of the cut starting at byte {first_end}")));
    assert_eq!(first_cut.read, first_end);
    assert_eq!(pcs(&first_cut.carried), [0x90_0002]);
    writer.write_all(b"2\n").unwrap();
    drop(writer);
    assert_eq!(
        pcs(&first_cut.take(nmi_return()).unwrap()),
        [0x90_0002, 0x90_0001]
    );
    assert_eq!(first_cut.read, std::fs::metadata(&log).unwrap().len());
    std::fs::remove_file(log).unwrap();
}

#[test]
fn a_session_directory_is_exclusive_at_the_same_time() {
    let sandbox = super::protocol_tests::Sandbox::new();
    let parent = sandbox.path().join("nested/tmp");
    let distance = Duration::from_nanos(17);
    for now in [UNIX_EPOCH + distance, UNIX_EPOCH - distance] {
        let first = create_session_directory(&parent, now).unwrap();
        std::fs::write(first.join("game.sfc"), b"first session").unwrap();
        let second = create_session_directory(&parent, now).unwrap();
        assert_ne!(first, second);
        assert_eq!(second.read_dir().unwrap().count(), 0);
        assert_eq!(
            std::fs::read(first.join("game.sfc")).unwrap(),
            b"first session"
        );
    }
    assert_eq!(parent.read_dir().unwrap().count(), 4);
}

#[test]
fn session_directory_retries_are_bounded() {
    let sandbox = super::protocol_tests::Sandbox::new();
    for _ in 0..DIRECTORY_ATTEMPTS {
        let _ = create_session_directory(sandbox.path(), UNIX_EPOCH).unwrap();
    }
    let error = create_session_directory(sandbox.path(), UNIX_EPOCH).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AlreadyExists);
}

const TEST_CHILD: &str = "SM_ORACLE_SESSION_TEST_CHILD";

#[test]
fn session_test_child() -> std::io::Result<()> {
    match std::env::var_os(TEST_CHILD) {
        Some(acknowledgement) => handle_session_request(acknowledgement),
        None => Ok(()),
    }
}

fn handle_session_request(acknowledgement: std::ffi::OsString) -> std::io::Result<()> {
    let request = std::io::stdin().lines().next().transpose()?;
    match request.as_deref() {
        Some("Q") => std::fs::write(acknowledgement, "quit"),
        _ => {
            std::fs::create_dir(std::env::var_os("OH_LOG").unwrap())?;
            Err(std::io::Error::other("synthetic child failure"))
        }
    }
}

fn test_session(parent: &Path) -> Lsnes {
    let directory = create_session_directory(parent, SystemTime::now()).unwrap();
    let stderr = std::fs::File::create(directory.join(STDERR)).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    let _ = command
        .args(["--exact", "lsnes::tests::session_test_child"])
        .env_remove("RUST_TEST_NOCAPTURE")
        .env(TEST_CHILD, parent.join("quit"))
        .stderr(stderr);
    Lsnes::launch(command, directory, None, SessionDirectory::Remove).unwrap()
}

#[test]
fn successful_session_removes_its_directory() {
    let sandbox = super::protocol_tests::Sandbox::new();
    let session = test_session(sandbox.path());
    drop(session);
    assert_eq!(std::fs::read(sandbox.path().join("quit")).unwrap(), b"quit");
    assert_eq!(sandbox.path().read_dir().unwrap().count(), 1);
}

#[test]
fn failure_retains_the_session_and_distinguishes_log_states() -> Result<(), OracleError> {
    let sandbox = super::protocol_tests::Sandbox::new();
    let mut session = test_session(sandbox.path());
    let directory = session.directory.clone();
    let failure = match session.step(Pad(0)).unwrap_err() {
        OracleError::Lsnes(failure) => Ok(failure),
        other @ (OracleError::Rom | OracleError::State | OracleError::Watch) => Err(other),
    }?;
    assert_eq!(failure.cause.to_string(), "exited");
    assert_eq!(failure.step, 0);
    let status = session.child.wait().unwrap();
    assert_ne!(status.code(), Some(0));
    let log_error = std::fs::read(directory.join(LUA_LOG)).unwrap_err();
    assert_eq!(
        failure.report,
        format!(
            "{status}; directory {}\nLua log:\n[unreadable: {log_error}]\nstderr:\n[empty]\nlsnes.log:\n[missing]",
            directory.display()
        )
    );
    drop(session);
    assert_eq!(directory.read_dir().unwrap().count(), 2);
    Ok(())
}

#[test]
fn populated_log_keeps_the_last_twenty_lines_in_order() {
    let sandbox = super::protocol_tests::Sandbox::new();
    let path = sandbox.path().join(LUA_LOG);
    let tail = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20";
    std::fs::write(&path, format!("older\n0\n{tail}\n")).unwrap();
    assert_eq!(log_tail(&path), tail);
}

#[cfg(unix)]
#[test]
fn a_broken_request_pipe_remains_primary_when_the_log_is_unreadable() -> Result<(), OracleError> {
    let sandbox = super::protocol_tests::Sandbox::new();
    let directory = create_session_directory(sandbox.path(), SystemTime::now()).unwrap();
    std::fs::create_dir(directory.join(LUA_LOG)).unwrap();
    let mut command = Command::new("sh");
    let _ = command.args(["-c", "exec 0<&-; printf 'ready\\n'; exec sleep 30"]);
    let mut session = Lsnes::launch(command, directory.clone(), None, SessionDirectory::Remove)?;
    let ready = session
        .replies
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert_eq!(ready.unwrap(), "ready");
    assert!(session.child.try_wait().unwrap().is_none());
    let failure = match session.step(Pad(0)).unwrap_err() {
        OracleError::Lsnes(failure) => Ok(failure),
        other @ (OracleError::Rom | OracleError::State | OracleError::Watch) => Err(other),
    }?;
    assert!(matches!(
        failure.cause,
        Cause::Request(ref error) if error.kind() == ErrorKind::BrokenPipe
    ));
    assert_eq!(failure.step, 0);
    assert_eq!(failure.pid, session.child.id());
    assert!(failure.report.contains("Lua log:\n[unreadable:"));
    drop(session);
    assert!(directory.is_dir());
    Ok(())
}

#[cfg(unix)]
#[test]
fn quit_timeout_forces_termination_before_removing_the_session() {
    let sandbox = super::protocol_tests::Sandbox::new();
    let directory = create_session_directory(sandbox.path(), SystemTime::now()).unwrap();
    let ack = sandbox.path().join("quit");
    let mut command = Command::new("sh");
    let _ = command
        .args([
            "-c",
            "IFS= read -r request && [ \"$request\" = Q ] || exit 1; printf quit > \"$1\"; exec sleep 30",
            "oracle-test",
        ])
        .arg(&ack);
    let session =
        Lsnes::launch(command, directory.clone(), None, SessionDirectory::Remove).unwrap();
    let pid = session.child.id();
    let started = Instant::now();
    drop(session);
    assert_eq!(std::fs::read(ack).unwrap(), b"quit");
    let elapsed = started.elapsed();
    assert!(elapsed >= QUIT_TIMEOUT);
    assert!(
        elapsed < Duration::from_secs(20),
        "child reached its rescue exit instead of being killed after the quit timeout ({elapsed:?})"
    );
    assert!(!directory.exists());

    let result = Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!result.success(), "child {pid} is still present after Drop");
}
