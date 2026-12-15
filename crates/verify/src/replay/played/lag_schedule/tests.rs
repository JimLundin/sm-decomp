use super::{Cut, NmiKind, Outcome, Schedule, Wait};
use oracle_record::Nmi;

const EXAMPLE: &str = r#"
format = 1
row = "any-power-on"
through = 15196
extra_completions = [308]

[[lag]]
frame = 107
phase = "power-on"
wait = "overrun"

[lag.observed_work]
apu_reads = 2
apu_writes = 2
pad_reads = 0

[lag.model_work]
owner = "front-end"
turns_finished = 0
sound_requests = 0
"#;

#[test]
fn a_declared_wait_supplies_completion_without_changing_the_nmi_observations() {
    let schedule = Schedule::parse(EXAMPLE).unwrap();
    let nmi = Nmi {
        kind: NmiKind::Requested,
        interrupted_pc: 1,
        polled: true,
    };
    let cut = Cut::NmiReturn(nmi);
    assert_eq!(schedule.wait(107), Some(Wait::Overrun));
    assert_eq!(
        schedule.cut(107, cut).unwrap(),
        Cut::NmiReturn(Nmi {
            kind: NmiKind::Overrun,
            ..nmi
        })
    );
    assert_eq!(schedule.cut(108, cut).unwrap(), cut);
    assert!(matches!(
        schedule.cut(107, Cut::VblankWithoutNmi),
        Err(Outcome::DataFailure { cut: Some(107), .. })
    ));
}

#[test]
fn a_schedule_refuses_overlapping_completions_and_waits() {
    let text = EXAMPLE.replace("[308]", "[107]");
    assert!(matches!(
        Schedule::parse(&text),
        Err(Outcome::DataFailure { .. })
    ));
}

#[test]
fn a_schedule_refuses_unordered_waits() {
    let duplicate_wait = EXAMPLE.split_once("[[lag]]").unwrap().1;
    let text = format!("{EXAMPLE}\n[[lag]]{duplicate_wait}");
    assert!(matches!(
        Schedule::parse(&text),
        Err(Outcome::DataFailure { .. })
    ));
}
