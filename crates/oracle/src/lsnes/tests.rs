use super::*;
use crate::record::{Nmi, NmiKind};
use core::cmp::Ordering;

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
    assert_eq!(
        Trace::parse("pc 900000 10 0 a10b0c0d", TraceDetail::Memory, RTI),
        Some(TraceLine::Hit(Hit {
            pc: 0x90_0000,
            beam: Beam { v: 10, h: 0 },
            peek: [0xa1, 0x0b, 0x0c, 0x0d],
        }))
    );
    assert_eq!(
        Trace::parse("pc 900000 10 0", TraceDetail::Memory, RTI),
        None
    );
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
    assert_eq!(written.ok(), Some(()));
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
    check_emptied_log(&mut resumed, &log);
    std::fs::remove_dir_all(directory)
}

fn check_emptied_log(resumed: &mut Trace, log: &Path) {
    let cursor = resumed.read;
    std::fs::write(log, "").unwrap();
    assert_eq!(
        resumed
            .take(nmi_return())
            .err()
            .map(|cause| cause.to_string()),
        Some(format!(
            "bad record: {}: no cut line at line 1 of the cut starting at byte {cursor}",
            log.display()
        ))
    );
    assert_eq!(resumed.read, cursor);
}

#[test]
fn a_watch_outside_the_bus_is_refused_before_starting_the_emulator() {
    assert_eq!(
        Lsnes::open_watching(&[], Start::PowerOn, &[0xff_ffff, 0x100_0000])
            .err()
            .map(|error| error.to_string())
            .as_deref(),
        Some("a watched address exceeds 24 bits")
    );
}

#[test]
fn a_record_announcement_has_one_decimal_size() {
    let (sender, replies) = mpsc::channel();
    sender.send(Ok("lsnes startup".to_owned())).unwrap();
    sender.send(Ok("R 43".to_owned())).unwrap();
    assert_eq!(announced_size(&replies, Duration::ZERO).unwrap(), 43);
    for invalid in ["R", "R ", "R +43", "R 43 ", "R 43 trailing"] {
        sender.send(Ok(invalid.to_owned())).unwrap();
        assert_eq!(
            announced_size(&replies, Duration::ZERO)
                .err()
                .map(|cause| cause.to_string()),
            Some(format!("bad record: announced {invalid}"))
        );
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
    check_invalid_cuts(&mut first_cut, &log);
    let mut writer = std::fs::File::create(&log).unwrap();
    writer
        .write_all(b"pc 900000 10 0\npc 809601 235 0\npc 900002 238 0\ncut 1\npc 900001 20 0\ncut ")
        .unwrap();
    assert_eq!(pcs(&first_cut.take(nmi_return()).unwrap()), [0x90_0000]);
    let first_end = first_cut.read;
    assert_eq!(
        first_cut
            .take(nmi_return())
            .err()
            .map(|cause| cause.to_string()),
        Some(format!(
            "bad record: {}: no cut line at line 2 of the cut starting at byte {first_end}",
            log.display()
        ))
    );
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

fn check_invalid_cuts(first_cut: &mut Trace, log: &Path) {
    for invalid in [
        b"cut \xff\ncut\n".as_slice(),
        b"cut 1",
        b"cut wrong\n",
        b"cut 1 extra\n",
        b"pc 900000 10 0 a10b0c0d extra\ncut 1\n",
    ] {
        std::fs::write(log, invalid).unwrap();
        assert_eq!(first_cut.take(nmi_return()).ok(), None);
        assert_eq!(first_cut.read, 0);
    }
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

fn session_with_disposal(parent: &Path, disposal: SessionDirectory) -> Lsnes {
    let directory = create_session_directory(parent, SystemTime::now()).unwrap();
    let stderr = std::fs::File::create(directory.join(STDERR)).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    let _ = command
        .args(["--exact", "lsnes::tests::session_test_child"])
        .env_remove("RUST_TEST_NOCAPTURE")
        .env(TEST_CHILD, parent.join("quit"))
        .stderr(stderr);
    Lsnes::launch(command, directory, None, disposal).unwrap()
}

impl Lsnes {
    fn move_directory(&mut self, directory: PathBuf) {
        self.directory = directory;
    }
}

fn test_session(parent: &Path) -> Lsnes {
    session_with_disposal(parent, SessionDirectory::Remove)
}

#[test]
fn successful_quit_uses_the_session_directory_policy() {
    let clean = super::protocol_tests::Sandbox::new();
    drop(test_session(clean.path()));
    assert_eq!(std::fs::read(clean.path().join("quit")).unwrap(), b"quit");
    assert_eq!(clean.path().read_dir().unwrap().count(), 1);

    let retained = super::protocol_tests::Sandbox::new();
    let session = session_with_disposal(retained.path(), SessionDirectory::Retain);
    let directory = session.directory.clone();
    drop(session);
    assert_eq!(
        std::fs::read(retained.path().join("quit")).unwrap(),
        b"quit"
    );
    assert_eq!(
        std::fs::read_dir(&directory)
            .err()
            .map(|error| error.kind()),
        None
    );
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
    let status = session.child.process.wait().unwrap();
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ChildOperation {
    Kill,
    Poll,
}

pub(super) enum ChildAction {
    Real,
    Skip,
    Error(ErrorKind),
}

struct Call {
    operation: ChildOperation,
    action: ChildAction,
}

pub(super) struct ChildScript {
    calls: Option<std::collections::VecDeque<Call>>,
}

impl ChildScript {
    pub(super) const fn new() -> Self {
        Self { calls: None }
    }

    pub(super) fn next(&mut self, operation: ChildOperation) -> io::Result<ChildAction> {
        if std::thread::panicking() {
            return Ok(ChildAction::Real);
        }
        let Some(calls) = &mut self.calls else {
            return Ok(ChildAction::Real);
        };
        let call = calls.pop_front().expect("unexpected child operation");
        assert_eq!(call.operation, operation);
        match call.action {
            ChildAction::Error(kind) => Err(io::Error::from(kind)),
            ChildAction::Real => Ok(ChildAction::Real),
            ChildAction::Skip => Ok(ChildAction::Skip),
        }
    }

    fn expect<const N: usize>(&mut self, calls: [Call; N]) {
        self.calls = Some(calls.into());
    }

    fn complete(&mut self) {
        let calls = self.calls.take().expect("missing child script");
        assert_eq!(calls.len(), 0);
    }
}

fn poll(action: ChildAction) -> Call {
    Call {
        operation: ChildOperation::Poll,
        action,
    }
}

fn kill(action: ChildAction) -> Call {
    Call {
        operation: ChildOperation::Kill,
        action,
    }
}

fn request_kind(cause: &Cause) -> Option<ErrorKind> {
    match cause {
        Cause::Request(error) => Some(error.kind()),
        Cause::Exited | Cause::Silent(_) | Cause::Reply(_) | Cause::Record(_) => None,
    }
}

fn lsnes_failure(error: OracleError) -> Option<Failure> {
    match error {
        OracleError::Lsnes(failure) => Some(failure),
        OracleError::Rom | OracleError::State | OracleError::Watch => None,
    }
}

fn reap(session: &mut Lsnes) -> ExitStatus {
    session.child.process.kill().unwrap();
    session.child.process.wait().unwrap()
}

fn assert_cleanup(report: &CleanupReport, expected: &[&str]) {
    assert_eq!(report.diagnostics, expected);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use ChildAction::{Error, Real, Skip};

    #[test]
    fn a_broken_request_pipe_remains_primary_when_the_log_is_unreadable() -> Result<(), OracleError>
    {
        let sandbox = super::protocol_tests::Sandbox::new();
        let mut session = session_with_closed_input(sandbox.path());
        let directory = session.directory.clone();
        std::fs::create_dir(directory.join(LUA_LOG)).unwrap();
        assert_eq!(
            session.child.try_wait().unwrap(),
            None,
            "session.child.try_wait().unwrap() must be None"
        );
        let failure = match session.step(Pad(0)).unwrap_err() {
            OracleError::Lsnes(failure) => Ok(failure),
            other @ (OracleError::Rom | OracleError::State | OracleError::Watch) => Err(other),
        }?;
        assert_eq!(request_kind(&failure.cause), Some(ErrorKind::BrokenPipe));
        assert_eq!(failure.step, 0);
        assert_eq!(failure.pid, session.child.process.id());
        assert_ne!(failure.report.find("Lua log:\n[unreadable:"), None);
        drop(session);
        assert_eq!(
            std::fs::read_dir(&directory)
                .err()
                .map(|error| error.kind()),
            None
        );
        Ok(())
    }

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
        let pid = session.child.process.id();
        let started = Instant::now();
        drop(session);
        assert_eq!(std::fs::read(ack).unwrap(), b"quit");
        let elapsed = started.elapsed();
        assert_ne!(elapsed.cmp(&QUIT_TIMEOUT), Ordering::Less);
        assert_eq!(
            elapsed.cmp(&Duration::from_secs(20)),
            Ordering::Less,
            "child reached its rescue exit instead of being killed after the quit timeout ({elapsed:?})"
        );
        assert_eq!(
            std::fs::metadata(&directory)
                .err()
                .map(|error| error.kind()),
            Some(ErrorKind::NotFound)
        );

        assert_pid_absent(pid);
    }

    fn assert_pid_absent(pid: u32) {
        let result = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert_ne!(
            result.code(),
            Some(0),
            "child {pid} is still present after cleanup"
        );
    }

    fn session_with_closed_input(parent: &Path) -> Lsnes {
        let directory = create_session_directory(parent, SystemTime::now()).unwrap();
        let mut command = Command::new("sh");
        let _ = command.args([
            "-c",
            r#"exec 0<&-; exec sh -c 'printf "ready\n"; exec sleep 30'"#,
        ]);
        let session = Lsnes::launch(command, directory, None, SessionDirectory::Remove).unwrap();
        assert_eq!(
            session
                .replies
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
                .unwrap(),
            "ready"
        );
        session
    }

    #[test]
    fn failed_kill_keeps_the_primary_request_error_and_retains_the_directory() {
        let sandbox = protocol_tests::Sandbox::new();
        let mut session = session_with_closed_input(sandbox.path());
        let directory = session.directory.clone();
        let pid = session.child.process.id();
        session.child.script.expect([
            poll(Real),
            kill(Error(ErrorKind::PermissionDenied)),
            poll(Real),
        ]);

        let step_error = session.step(Pad(0)).unwrap_err();
        session.child.script.complete();
        assert_ne!(reap(&mut session).code(), Some(0));
        drop(session);

        let failure = lsnes_failure(step_error).expect("expected lsnes failure");
        assert_eq!(request_kind(&failure.cause), Some(ErrorKind::BrokenPipe));
        assert_eq!(failure.step, 0);
        assert_eq!(failure.pid, pid);
        assert_eq!(
            failure.report.split("; directory ").next(),
            Some("child exit unconfirmed; kill child: PermissionDenied")
        );
        assert_eq!(
            std::fs::read_dir(&directory)
                .err()
                .map(|error| error.kind()),
            None
        );
    }

    #[test]
    fn broken_quit_is_reported_and_fallback_reaps_the_child() {
        let sandbox = protocol_tests::Sandbox::new();
        let mut session = session_with_closed_input(sandbox.path());
        let directory = session.directory.clone();
        let pid = session.child.process.id();
        let report = session.cleanup(Duration::from_secs(1));
        assert_cleanup(&report, &["send quit request: BrokenPipe"]);
        assert_pid_absent(pid);
        assert_eq!(
            directory.metadata().unwrap_err().kind(),
            ErrorKind::NotFound
        );
        session.child.script.expect([poll(Real)]);
        assert_cleanup(&session.cleanup(Duration::ZERO), &[]);
        session.child.script.complete();
    }

    #[test]
    fn failed_reap_confirmation_retains_the_directory() {
        check_reap_uncertainty(
            Real,
            Error(ErrorKind::Interrupted),
            "confirm exit after kill: Interrupted",
        );
        check_reap_uncertainty(Skip, Real, "confirm exit after kill: TimedOut");
    }

    fn check_reap_uncertainty(kill_action: ChildAction, confirm: ChildAction, expected: &str) {
        let sandbox = protocol_tests::Sandbox::new();
        let mut session = session_with_closed_input(sandbox.path());
        let directory = session.directory.clone();
        session
            .child
            .script
            .expect([poll(Real), poll(Real), kill(kill_action), poll(confirm)]);
        let report = session.cleanup(Duration::ZERO);
        session.child.script.complete();
        assert_ne!(reap(&mut session).code(), Some(0));
        drop(session);
        assert_cleanup(
            &report,
            &[
                "send quit request: BrokenPipe",
                expected,
                "child exit unconfirmed: Other",
            ],
        );
        assert_eq!(
            std::fs::read_dir(&directory)
                .err()
                .map(|error| error.kind()),
            None
        );
    }
}

#[test]
fn confirmed_exit_after_kill_error_allows_cleanup() {
    use ChildAction::{Error, Real, Skip};

    let sandbox = super::protocol_tests::Sandbox::new();
    let mut session = test_session(sandbox.path());
    let directory = session.directory.clone();
    let expected = reap(&mut session);
    session.child.script.expect([
        poll(Skip),
        kill(Error(ErrorKind::PermissionDenied)),
        poll(Real),
    ]);
    let mut report = CleanupReport::default();
    let status = stop_child(&mut session.child, &mut report);
    session.child.script.complete();
    drop(session);
    assert_eq!(status, Some(expected));
    assert_cleanup(&report, &["kill child: PermissionDenied"]);
    assert_eq!(
        directory.metadata().unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn cleanup_accepts_absence_and_reports_other_removal_errors() {
    let sandbox = super::protocol_tests::Sandbox::new();
    let mut session = test_session(sandbox.path());
    assert_ne!(reap(&mut session).code(), Some(0));
    remove_session_directory(&session.directory).unwrap();
    assert_cleanup(&session.cleanup(Duration::ZERO), &[]);

    let file = sandbox.path().join("file");
    std::fs::write(&file, b"synthetic").unwrap();
    session.move_directory(file.join("not-a-directory"));
    let expected = std::fs::remove_dir_all(&session.directory)
        .unwrap_err()
        .kind();
    assert_ne!(expected, ErrorKind::NotFound);
    assert_cleanup(
        &session.cleanup(Duration::ZERO),
        &[&format!("remove session directory: {expected:?}")],
    );

    let result = std::panic::catch_unwind(move || {
        let _session = session;
        panic!("original panic");
    });
    assert_eq!(
        result.unwrap_err().downcast_ref::<&str>(),
        Some(&"original panic")
    );
}

#[test]
fn cleanup_diagnostic_does_not_panic_when_the_sink_fails() {
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(ErrorKind::BrokenPipe))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(ErrorKind::BrokenPipe))
        }
    }

    write_cleanup_diagnostic(&mut Closed, "test", "report failure");
}
