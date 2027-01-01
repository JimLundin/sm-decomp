use super::{super::RoomFixture, Admission, Playback, Replay, Watched, played, weapons};
use collision::ContactTime;
use game::production::contacts::Permissions;
use played::rows::Turn;
use rooms::doors::ContentsOpportunity;
use sound::{CueAllowance, CueId, EffectDisposition, EffectOfferResult, SoundGroup, SoundsWaiting};

mod cold;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    MissingPopulation,
    DebugWriter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clock {
    Missing,
    Loading,
    Loaded,
}

impl Clock {
    fn follow(self, report: &rooms::doors::Report) -> Self {
        let next = if report.load.is_some() {
            Self::Loading
        } else {
            self
        };
        if next == Self::Loading && report.contents.contains(&ContentsOpportunity::Population) {
            Self::Loaded
        } else {
            next
        }
    }

    const fn time(self) -> Result<ContactTime, Refusal> {
        match self {
            Self::Loaded => Ok(ContactTime::Running),
            Self::Missing | Self::Loading => Err(Refusal::MissingPopulation),
        }
    }
}

#[derive(Clone, Copy)]
struct DebugInput {
    index: u16,
    second: u16,
    chord: u16,
}

impl DebugInput {
    fn read(wram: &[u8]) -> Self {
        Self {
            index: weapons::word(wram, 0x185c).unwrap() & 255,
            second: weapons::word(wram, 0x0091).unwrap(),
            chord: weapons::word(wram, 0x05c5).unwrap(),
        }
    }

    const fn quiet(self) -> Result<(), Refusal> {
        if self.index == 0 && self.second == 0 && self.chord == 0 {
            Ok(())
        } else {
            Err(Refusal::DebugWriter)
        }
    }
}

fn changed_control(wram: &[u8], at: usize, bits: u8) -> Vec<u8> {
    let (before, remaining) = wram.split_at_checked(at).unwrap();
    let (_, after) = remaining.split_first().unwrap();
    before
        .iter()
        .copied()
        .chain([bits])
        .chain(after.iter().copied())
        .collect()
}

fn blocked_inputs(wram: &[u8]) {
    for changed in [
        changed_control(wram, 0x185c, 7),
        changed_control(wram, 0x0091, 0x20),
        changed_control(wram, 0x0091, 0x80),
        changed_control(wram, 0x05c5, 0x40),
    ] {
        assert_eq!(
            DebugInput::read(&changed).quiet(),
            Err(Refusal::DebugWriter)
        );
    }
}

struct Loaded<'a> {
    run: played::Run<'a>,
    seed: oracle_record::FrameRecord,
    clock: Clock,
}

fn check_prefix(turn: &Turn, clock: Clock) {
    match turn.cut {
        1 => assert_eq!(clock.time(), Err(Refusal::MissingPopulation)),
        172 | 195 | 197 => {
            assert_eq!(clock, Clock::Loading);
            assert_eq!(clock.time(), Err(Refusal::MissingPopulation));
        }
        198 => assert_eq!(clock.time(), Ok(ContactTime::Running)),
        _ => {}
    }
}

fn from_previous(
    fixture: &RoomFixture,
    origin: Option<game::production::Production>,
) -> Loaded<'_> {
    let (mut run, mut rows, seed) = fixture.start("chain-any-0002-DF8D", 0).unwrap();
    if let Some(live) = origin {
        run.admit_room(game::production::RoomAdmission::into_room(live).unwrap());
    }
    let controller = played::seed_controller(&seed).unwrap();
    let mut replay = Replay::new(Playback::new(seed, controller, 1..=438));
    let mut clock = Clock::Missing;
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut).unwrap();
        DebugInput::read(&turn.previous.wram).quiet().unwrap();
        let output = turn.advance_checked(&mut run).unwrap();
        if let Some(through) = output.doors.load {
            assert_eq!(
                Some(through),
                run.view().unwrap().state.passage.room.entered_through
            );
        }
        clock = clock.follow(&output.doors);
        check_prefix(turn, clock);
    }
    let last = shot_record(fixture, &mut rows);
    super::compare_doors(&run, &last.wram);
    Loaded {
        run,
        seed: last,
        clock,
    }
}

fn shot_record(fixture: &RoomFixture, rows: &mut played::rows::Rows) -> oracle_record::FrameRecord {
    let mut last = rows.record(438).unwrap();
    let position = rows.place(438).unwrap();
    assert_eq!(position.local_cut, 156);
    assert_eq!(position.row, "chain-any-0003-DFD7");
    last.renumber(position.local_cut);
    let mut suffix =
        played::open_rows(&fixture.sources, &fixture.lock, "chain-any-0003-DFD7").unwrap();
    let shot_seed = suffix.record(156).unwrap();
    assert!(
        last == shot_seed,
        "the two replays must meet on the same record"
    );
    last
}

fn queued_launch(report: &game::production::contacts::Output, waiting: u8) {
    let launch = EffectOfferResult {
        waiting: SoundsWaiting::new(waiting).unwrap(),
        ..super::joined(CueId::Beam, SoundGroup::Action, CueAllowance::Fifteen)
    };
    let door = EffectOfferResult {
        waiting: SoundsWaiting::new(6).unwrap(),
        result: EffectDisposition::AtLimit,
        ..super::joined(CueId::Door, SoundGroup::Contact, CueAllowance::Six)
    };
    assert_eq!(report.room.room.effects, [launch, door]);
}

fn stopped_comparison(run: &played::Run, turn: &Turn, power: &weapons::Content) {
    let mut stopped = run.restore_room(159).unwrap();
    let admission = Admission {
        policy: None,
        permissions: Permissions::PlacedDoors {
            interactions: collision::Interactions::Enabled,
            samus_time: ContactTime::Running,
            enemies_time: ContactTime::Stopped,
        },
    };
    let report = super::advance(&mut stopped, turn, power, &admission);
    assert_eq!(report.visits.len(), 2);
    let second = report.visits.last().unwrap();
    assert_eq!(second.slot.ordinal(), 1);
    assert_eq!(second.conditions.samus_time, ContactTime::Running);
    assert_eq!(second.conditions.enemies_time, ContactTime::Stopped);
    assert_eq!(second.consumed, None);
    assert_eq!(
        stopped.view().unwrap().state.station.actors,
        run.view().unwrap().state.station.actors
    );
    let shots = stopped.production.state().projectiles.as_deref().unwrap();
    let index = projectiles::ShotSlot::Slot0;
    let shot = &shots.slots[index];
    let prior = &run.production.state().projectiles.as_deref().unwrap().slots[index];
    assert_ne!(
        shot.body().unwrap().position,
        prior.body().unwrap().position
    );
    assert_eq!(
        shot,
        &projectiles::ShotState::Flying {
            body: shot.body().unwrap().clone(),
            consumed: projectiles::ShotConsumption::Available,
        }
    );
}

fn check_shot(run: &played::Run, turn: &Turn, power: &weapons::Content) {
    super::compare_doors(run, &turn.current.wram);
    let shots = run.production.state().projectiles.as_deref().unwrap();
    let actual = weapons::initial(shots).unwrap();
    let expected = weapons::expected(&turn.current.wram, power).unwrap();
    assert_eq!(super::compared(turn.cut, &expected, &actual), Ok(()));
}

fn without_clock(seed: &[u8], clock: Clock) -> Admission<'static> {
    let changed = changed_control(seed, 0x185e, 1);
    assert_eq!(super::observed_time(&changed, 0x185e), ContactTime::Stopped);
    Admission {
        policy: None,
        permissions: super::permissions(&changed, clock.time().unwrap()),
    }
}

#[test]
#[ignore = "pinned record cache, ordinary Power and two connected Ceres rooms"]
fn loaded_door_contact_uses_the_population_clock_across_rooms() {
    let fixture = RoomFixture::load().unwrap();
    let loaded = from_previous(&fixture, None);
    let admission = without_clock(&loaded.seed.wram, loaded.clock);
    follow_shot(&fixture, loaded, 8, |_, _, _| admission.permissions);
}

fn follow_shot(
    fixture: &RoomFixture,
    loaded: Loaded<'_>,
    waiting: u8,
    mut permissions: impl FnMut(&played::Run, &Turn, &weapons::Content) -> Permissions,
) {
    let Loaded { mut run, seed, .. } = loaded;
    let mut rows =
        played::open_rows(&fixture.sources, &fixture.lock, "chain-any-0003-DFD7").unwrap();
    let power = weapons::Content::load(&fixture.sources.rom).unwrap();

    let controller = played::seed_controller(&seed).unwrap();
    super::admit(&mut run, &seed, &power, None);
    let watched = Watched::load(&fixture.sources);
    let mut replay = Replay::new(Playback::new(seed, controller, 157..=177));
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut).unwrap();
        if cut == 160 {
            blocked_inputs(&turn.previous.wram);
            stopped_comparison(&run, turn, &power);
        }
        DebugInput::read(&turn.previous.wram).quiet().unwrap();
        let admission = Admission {
            policy: None,
            permissions: permissions(&run, turn, &power),
        };
        let report = super::advance(&mut run, turn, &power, &admission);
        if cut == 157 {
            queued_launch(&report, waiting);
        }
        let visits = report.visits.iter().map(super::receipt).collect::<Vec<_>>();
        if cut <= 161 {
            watched.check_room(turn, &power, &visits);
        }
        super::compare_visits(&visits, turn, &power, None);
        check_shot(&run, turn, &power);
    }
}
