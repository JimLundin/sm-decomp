use super::*;
use crate::record::{Nmi, NmiKind};

const RTI: u32 = 0x80_9601;

fn nmi_return() -> Cut {
    Cut::NmiReturn(Nmi {
        kind: NmiKind::Requested,
        interrupted_pc: 0x80_8343,
        polled: true,
    })
}

fn trace(log: &Path, dangling: bool) -> Trace {
    Trace {
        log: log.to_owned(),
        read: 0,
        rti: RTI,
        peek: false,
        carried: Vec::new(),
        dangling,
    }
}

fn pcs(hits: &[Hit]) -> Vec<u32> {
    hits.iter().map(|hit| hit.pc).collect()
}

#[test]
fn measurements_read_the_trace_peek_in_wram_order() {
    let Some(TraceLine::Hit(hit)) = Trace::parse("pc 900000 10 0 a10b0c0d", true, RTI) else {
        panic!("expected a watched instruction hit");
    };
    assert_eq!(hit.peek, [0xa1, 0x0b, 0x0c, 0x0d]);
    assert!(Trace::parse("pc 900000 10 0", true, RTI).is_none());
}

#[test]
fn the_committed_lock_pins_the_server_this_build_runs() {
    let lock = crate::lock::Lock::parse(include_str!("../../../../scenarios/locks/lsnes.toml"))
        .expect("valid capture lock");
    assert_eq!(lock.header.oracle.server, server_sha256());
}

#[test]
fn the_trace_splits_its_hits_at_each_cut() {
    let directory = std::env::temp_dir().join(format!("trace-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&directory);
    let log = directory.join("trace.log");
    let owed = "pc 900000 10 0\npc 809601 250 0\npc 900001 20 0\ncut 1\npc 809601 244 0\npc 900002 88 0\ncut 2\n";
    let early = "pc 900003 30 0\npc 809601 235 0\npc 900004 238 0\ncut 3\npc 900005 50 0\ncut 4\n";
    let written = std::fs::write(&log, format!("{owed}{early}"));
    assert!(written.is_ok());
    let mut resumed = trace(&log, true);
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
        Err(Cause::Record(reason)) if reason == "trace: no cut line"
    ));
    assert_eq!(resumed.read, cursor);
    let _ = std::fs::remove_dir_all(&directory);
}
