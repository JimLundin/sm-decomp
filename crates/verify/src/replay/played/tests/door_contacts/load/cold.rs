use super::changed_control;
use super::{super::advance, Admission, Clock, DebugInput, RoomFixture, Turn, played, weapons};
use collision::{ContactTime, Interactions};
use game::production::{
    Production,
    contacts::Permissions,
    flight_admission::RoomGoal,
    played::front_end::{OpeningRules, State},
};
use oracle_record::FrameRecord;
use scenes::boot::{BRIGHTENING, FinishedFrames, PowerOnState};

const JOIN: u64 = 9388;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unsupported {
    Boot,
    Gap,
    Debug,
    XRay,
    Health,
    Mode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct History {
    next: u32,
    interactions: Interactions,
    samus_time: ContactTime,
}

impl History {
    fn start(before: PowerOnState, after: PowerOnState, frame: u32) -> Result<Self, Unsupported> {
        if before == PowerOnState::AT_POWER_ON
            && after.position == BRIGHTENING
            && after.frames == FinishedFrames(1)
        {
            Ok(Self {
                next: frame,
                interactions: Interactions::Enabled,
                samus_time: ContactTime::Running,
            })
        } else {
            Err(Unsupported::Boot)
        }
    }

    fn follow(self, frame: u32, previous: &[u8]) -> Result<Self, Unsupported> {
        if self.next != frame {
            return Err(Unsupported::Gap);
        }
        DebugInput::read(previous)
            .quiet()
            .map_err(|_| Unsupported::Debug)?;
        writer_check(previous)?;
        Ok(Self {
            next: self.next.wrapping_add(1),
            ..self
        })
    }

    fn visit(&mut self, record: &FrameRecord, clock: Clock) -> Permissions {
        let disabled = changed_control(&record.wram, 0x0e12, 1);
        let stopped = changed_control(&disabled, 0x0a79, 0x80);
        *self = self.follow(record.video_frame, &stopped).unwrap();
        self.permissions(clock)
    }

    fn permissions(self, clock: Clock) -> Permissions {
        Permissions::PlacedDoors {
            interactions: self.interactions,
            samus_time: self.samus_time,
            enemies_time: clock.time().unwrap(),
        }
    }
}

fn writer_check(previous: &[u8]) -> Result<(), Unsupported> {
    let word = |offset| weapons::word(previous, offset).unwrap();
    if word(0x09a2) & 0x8000 != 0 || word(0x09d2) >= 5 {
        return Err(Unsupported::XRay);
    }
    match word(0x0998) {
        0 | 1 | 2 | 4 => Ok(()),
        7 | 8 | 9 | 11 | 30 | 31 => {
            if word(0x09e6) == 0 {
                Err(Unsupported::Debug)
            } else if (1..=0x7fff).contains(&word(0x09c2)) {
                Ok(())
            } else {
                Err(Unsupported::Health)
            }
        }
        _ => Err(Unsupported::Mode),
    }
}

fn boot(production: &Production) -> Option<PowerOnState> {
    match production.front_end()? {
        State::PowerOn(state) => Some(*state),
        State::Screens(_) => None,
    }
}

fn check_expected(record: &FrameRecord) {
    assert_eq!(weapons::word(&record.wram, 0x0e12).unwrap(), 0);
    assert_eq!(
        super::super::observed_time(&record.wram, 0x0a78),
        ContactTime::Running
    );
}

struct Reached<'a> {
    loaded: super::Loaded<'a>,
    history: History,
}

fn through_boot(fixture: &RoomFixture) -> Reached<'_> {
    let row = "any-power-on";
    let mut movie = played::open_rows(&fixture.sources, &fixture.lock, row).unwrap();
    for cut in [17, 18, 8315, 8950, JOIN] {
        let _ = movie.samples.entry(cut).or_insert(None);
    }
    let ending = played::power_on::play(&mut movie, &fixture.sources.rom, row, 0..=JOIN).unwrap();
    assert_eq!(ending.stop, played::Stop::End);
    assert_eq!(ending.held, JOIN);
    let plain = Production::start(
        content_cache::CARTRIDGE,
        &fixture.content.assets,
        OpeningRules::REFERENCE,
    )
    .unwrap();
    let restore = |cut| plain.restore_from(&movie.handoff(cut).saved).unwrap();
    let before = boot(&restore(17)).unwrap();
    let after = boot(&restore(18)).unwrap();
    assert_eq!(
        movie
            .handoff(8315)
            .outgoing
            .as_ref()
            .unwrap()
            .flight()
            .unwrap()
            .goal,
        RoomGoal::Fresh
    );
    let loaded = super::from_previous(fixture, Some(restore(8950)));
    assert!(
        loaded.run.room_snapshot()
            == game::production::RoomAdmission::into_room(restore(JOIN)).unwrap(),
        "restored passage met the uninterrupted run"
    );
    let history = check_history(fixture, before, after, &loaded.seed);
    Reached { loaded, history }
}

fn compare_boot(prefix: &mut played::rows::Rows) {
    let prior = prefix.record(3).unwrap();
    assert_ne!(weapons::word(&prior.wram, 0x0e12).unwrap(), 0);
    assert_eq!(
        super::super::observed_time(&prior.wram, 0x0a78),
        ContactTime::Stopped
    );
    for cut in 4..18 {
        let blank = prefix.record(cut).unwrap();
        assert_eq!(weapons::word(&blank.wram, 0x998).unwrap(), 0);
        check_expected(&blank);
    }
}

fn check_history(
    fixture: &RoomFixture,
    before: PowerOnState,
    after: PowerOnState,
    seed: &FrameRecord,
) -> History {
    let mut prefix = played::open_rows(&fixture.sources, &fixture.lock, "any-power-on").unwrap();
    compare_boot(&mut prefix);
    let first = prefix.record(18).unwrap();
    let mut history = History::start(before, after, first.video_frame).unwrap();
    assert_eq!(
        History::start(before, before, first.video_frame),
        Err(Unsupported::Boot)
    );
    assert_eq!(
        History::start(after, after, first.video_frame),
        Err(Unsupported::Boot)
    );
    for cut in 18..JOIN {
        let previous = prefix.record(cut).unwrap();
        history = history
            .follow(previous.video_frame, &previous.wram)
            .unwrap();
        check_expected(&previous);
    }
    let mut last = prefix.record(JOIN).unwrap();
    last.renumber(156);
    assert!(&last == seed, "the contact route must meet the cold replay");
    history
}

fn blocked(run: &played::Run, turn: &Turn, power: &weapons::Content, history: History) {
    for denied in [
        History {
            interactions: Interactions::Disabled,
            ..history
        },
        History {
            samus_time: ContactTime::Stopped,
            ..history
        },
    ] {
        let mut fork = run.restore_room(159).unwrap();
        let admission = Admission {
            policy: None,
            permissions: denied.permissions(Clock::Loaded),
        };
        let output = advance(&mut fork, turn, power, &admission);
        assert_eq!(output.visits.len(), 2);
        let last = output.visits.last().unwrap();
        assert_eq!(last.conditions.interactions, denied.interactions);
        assert_eq!(last.conditions.samus_time, denied.samus_time);
        assert_eq!(last.conditions.enemies_time, ContactTime::Running);
        assert_eq!(last.consumed, None);
        let shots = fork.production.projectiles().unwrap();
        let shot = &shots.slots[projectiles::ShotSlot::Slot0];
        assert_eq!(
            shot,
            &projectiles::ShotState::Flying {
                body: shot.body().unwrap().clone(),
                consumed: projectiles::ShotConsumption::Available
            }
        );
    }
}

fn healthy(run: &played::Run) -> Result<(), Unsupported> {
    let room = run.view().unwrap();
    if room
        .progress
        .inventory
        .items_switched_on
        .contains(types::Item::XRayScope)
    {
        Err(Unsupported::XRay)
    } else if room.state.health.energy.whole == types::WholeEnergy::ZERO {
        Err(Unsupported::Health)
    } else {
        Ok(())
    }
}

#[test]
#[ignore = "pinned record cache and fresh Ceres start"]
fn cold_start_door_contact() {
    let fixture = RoomFixture::load().unwrap();
    let Reached {
        loaded,
        mut history,
    } = through_boot(&fixture);
    let clock = loaded.clock;
    super::follow_shot(&fixture, loaded, 11, |run, turn, power| {
        let permissions = history.visit(&turn.previous, clock);
        assert_eq!(history.next, turn.current.video_frame);
        assert_eq!(healthy(run), Ok(()));
        if turn.cut == 160 {
            blocked(run, turn, power, history);
        }
        permissions
    });
}

#[test]
#[ignore = "pinned record cache and altered writer inputs"]
fn cold_inputs_refuse_missing_history_and_possible_writers() {
    let sources = super::super::sources();
    let lock = played::read_lock(&sources).unwrap();
    let mut rows = played::open_rows(&sources, &lock, "chain-any-0003-DFD7").unwrap();
    let record = rows.record(159).unwrap();
    let frame = record.video_frame;
    let seed = &record.wram;
    let history = History {
        next: frame,
        interactions: Interactions::Enabled,
        samus_time: ContactTime::Running,
    };
    let retry = history.follow(frame, seed).unwrap();
    assert_eq!(retry.follow(frame, seed), Err(Unsupported::Gap));
    assert_eq!(
        history.follow(frame.wrapping_add(1), seed),
        Err(Unsupported::Gap)
    );
    let reject = |at, bits, reason| {
        let changed = changed_control(seed, at, bits);
        assert_eq!(history.follow(frame, &changed), Err(reason));
    };
    reject(0x0091, 0x80, Unsupported::Debug);
    reject(0x0092, 0x80, Unsupported::Debug);
    reject(0x09e6, 0, Unsupported::Debug);
    reject(0x09a3, 0x80, Unsupported::XRay);
    reject(0x09d2, 5, Unsupported::XRay);
    reject(0x09c2, 0, Unsupported::Health);
    reject(0x09c3, 0x80, Unsupported::Health);
    reject(0x0998, 0x1b, Unsupported::Mode);
    reject(0x0998, 0x13, Unsupported::Mode);
    let empty = changed_control(seed, 0x09c2, 0);
    let automatic = changed_control(&empty, 0x09c0, 1);
    let reserve = changed_control(&automatic, 0x09d6, 1);
    assert_eq!(history.follow(frame, &reserve), Err(Unsupported::Health));
    let disabled = changed_control(seed, 0x0e12, 1);
    let stopped = changed_control(&disabled, 0x0a79, 0x80);
    assert_eq!(history.follow(frame, &stopped), Ok(retry));
    assert_eq!(history.follow(frame, seed), Ok(retry));
}
