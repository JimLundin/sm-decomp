use super::{Cut, NmiKind, Outcome, Schedule, Wait};
use oracle_record::{Nmi, PadPoll};

const EXAMPLE: &str = r#"
format = 2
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
        pad_poll: PadPoll::Read,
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
    assert_eq!(
        schedule.cut(107, Cut::VblankWithoutNmi).err(),
        Some(Outcome::DataFailure {
            cut: Some(107),
            source: "lag schedule NMI boundary".into(),
        }),
    );
}

#[test]
fn a_schedule_refuses_overlapping_completions_and_waits() {
    let text = EXAMPLE.replace("[308]", "[107]");
    assert_eq!(
        Schedule::parse(&text).err(),
        Some(Outcome::DataFailure {
            cut: None,
            source: "lag schedule coverage".into(),
        }),
    );
}

#[test]
fn a_schedule_refuses_unordered_waits() {
    let (_, duplicate_wait) = EXAMPLE.split_once("[[lag]]").unwrap();
    let text = format!("{EXAMPLE}\n[[lag]]{duplicate_wait}");
    assert_eq!(
        Schedule::parse(&text).err(),
        Some(Outcome::DataFailure {
            cut: None,
            source: "lag schedule coverage".into(),
        }),
    );
}

#[test]
fn the_schedule_round_trips_named_room_load_requests_and_page_publication() {
    let (prefix, _) = EXAMPLE.split_once("[lag.model_work]").unwrap();
    let room = r#"owner = "ceres-room"
vram_transfers_serviced = 0
contents_steps = 0
doors_stepped = 0
vents_live = 0"#;
    let flight = "owner = \"flight-to-zebes\"\nsprites_drawn = 0";
    for (work, observation) in [
        (room, "room_load_request = \"requested\""),
        (room, "room_load_request = \"no-request\""),
        (flight, "page_publication = \"published\""),
        (flight, "page_publication = \"not-published\""),
    ] {
        let text = format!("{prefix}[lag.model_work]\n{work}\n{observation}\n");
        let schedule = Schedule::parse(&text).unwrap();
        let encoded = schedule.to_toml().unwrap();
        assert_ne!(
            encoded.find(observation),
            None,
            "encoded must contain observation"
        );
        assert_eq!(Schedule::parse(&encoded).err(), None);
        assert_eq!(
            Schedule::parse(&text.replace("format = 2", "format = 1")).err(),
            Some(Outcome::DataFailure {
                cut: None,
                source: "lag schedule coverage".into(),
            }),
        );
    }
}
