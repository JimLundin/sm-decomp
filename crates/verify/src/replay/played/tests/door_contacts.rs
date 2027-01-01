use super::{Playback, Replay, sources};
use crate::replay::{
    ceres, compared,
    played::{self, hud},
    weapons::{self, launch::tests::door_contact::Watched},
};
use actors::population::participation::Bypass;
use game::production::weapons::{ActorOccurrence, ActorSlotIdentity, DoorOpportunity, DoorReceipt};
use game::production::{PowerRoomSnapshot, Production, Rules, SceneFrame, SceneOutputs, contacts};

mod load;

fn bypass(entering: &[u8]) -> Bypass {
    assert_eq!(weapons::word(entering, 0x183c).unwrap(), 0);
    for slot in ceres::doors(entering).unwrap() {
        let at = 0x0f8a_usize.saturating_add(usize::from(slot.index()).saturating_mul(64));
        assert_eq!(weapons::word(entering, at).unwrap() & 4, 0);
    }
    Bypass::None
}

fn receipt(entry: &actors::DoorContactReceipt) -> DoorReceipt {
    DoorReceipt {
        opportunity: DoorOpportunity {
            occurrence: ActorOccurrence(entry.occurrence()),
            actor: ActorSlotIdentity(entry.slot.ordinal()),
            door: entry.shape,
            conditions: entry.conditions,
        },
        consumed: entry.consumed,
    }
}

fn observed_time(seed: &[u8], offset: usize) -> collision::ContactTime {
    match weapons::word(seed, offset).unwrap() {
        0 => collision::ContactTime::Running,
        _ => collision::ContactTime::Stopped,
    }
}

fn permissions(seed: &[u8], enemies_time: collision::ContactTime) -> contacts::Permissions {
    contacts::Permissions::PlacedDoors {
        interactions: match weapons::word(seed, 0x0e12).unwrap() {
            0 => collision::Interactions::Enabled,
            _ => collision::Interactions::Disabled,
        },
        samus_time: observed_time(seed, 0x0a78),
        enemies_time,
    }
}

struct Admission<'a> {
    policy: Option<&'a str>,
    permissions: contacts::Permissions,
}

fn advance(
    run: &mut played::Run,
    turn: &played::rows::Turn,
    power: &weapons::Content,
    admission: &Admission<'_>,
) -> Box<contacts::Output> {
    let entering = &turn.previous.wram;
    let doors = run.view().unwrap().state.passage.doors.clone();
    let passing = run.room_work(turn).unwrap();
    let inputs = run.room_inputs(turn, &doors).unwrap();
    let seed = run.room.as_ref().unwrap();
    let room = game::production::played::Frame {
        inputs: &inputs,
        passing: &passing,
        hud: hud::frame(&seed.hud, turn.controller),
    };
    let weapon = weapons::ordinary_input(entering, power, &[]).unwrap();
    let input = contacts::Cut {
        room: room.into(),
        permissions: admission.permissions,
        bypass: bypass(entering),
        weapon: &weapon.update,
        power: weapons::power_input(&turn.previous).unwrap(),
        terrain: &weapon.world,
    };
    execute(run, admission.policy, &input).unwrap()
}

fn execute(
    run: &mut played::Run,
    policy: Option<&str>,
    input: &contacts::Cut<'_>,
) -> Option<Box<contacts::Output>> {
    let before = run.production.save().unwrap();
    let admitted = run.production.restore_from(&before).unwrap();
    let rules = Rules {
        played: Some(run.played.rules().clone()),
        door_contacts: Some(contacts::Policy::admit(policy).unwrap()),
        ..Rules::default()
    };
    let fresh = Production::restore(&before, run.production.content().clone(), rules).unwrap();
    let request = SceneFrame::DoorContacts(input);
    let output = run.production.advance(request.into()).unwrap();
    for mut copy in [admitted, fresh] {
        assert_eq!(copy.advance(request.into()).unwrap(), output);
        assert_eq!(copy.save().unwrap(), run.production.save().unwrap());
    }
    match output.scene {
        Some(SceneOutputs::DoorContacts(report)) => Some(report),
        _ => None,
    }
}

fn compare_doors(run: &played::Run, current: &[u8]) {
    let slots = ceres::doors(current).unwrap();
    let program = &run.played.content().door_program;
    let actual = run
        .view()
        .unwrap()
        .state
        .station
        .actors
        .doors()
        .copied()
        .collect::<Vec<_>>();
    let expected = slots
        .iter()
        .map(|slot| ceres::seed(current, *slot, program).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
}

fn launch_offers(run: &played::Run, output: &contacts::Output) {
    use sound::{CueAllowance, CueId, SoundGroup};
    assert_eq!(
        output.events,
        [
            projectiles::Event::FireSound {
                slot: projectiles::ShotSlot::Slot0,
                offer: sound::EffectOffer::usual(sound::CueId::Beam)
            },
            projectiles::Event::Protection(collision::ProtectionFrames(10)),
        ]
    );
    let launch = joined(CueId::Beam, SoundGroup::Action, CueAllowance::Fifteen);
    let door = joined(CueId::Door, SoundGroup::Contact, CueAllowance::Six);
    let room = &output.room.room;
    assert_eq!(room.effects, [launch, door]);
    assert_eq!(room.effect_writes, sound::EffectServiceResult::default());
    let sender = &run.view().unwrap().state.sender;
    for offer in [launch, door] {
        let waiting = sender.senders[offer.queue].queue.cues();
        assert_eq!(waiting, &std::collections::VecDeque::from([offer.cue]));
    }
}

const fn joined(
    cue: sound::CueId,
    queue: sound::SoundGroup,
    allowance: sound::CueAllowance,
) -> sound::EffectOfferResult {
    sound::EffectOfferResult {
        cue,
        queue,
        allowance,
        occasion: sound::EffectOccasion::Usual,
        permission: sound::OfferPermission::Enabled,
        waiting: sound::SoundsWaiting::NONE,
        result: sound::EffectDisposition::Joined,
    }
}

fn expected_hit(cut: u64, actor: ActorSlotIdentity) -> Option<projectiles::ShotSlot> {
    if cut == 160 && actor == ActorSlotIdentity(1) {
        Some(projectiles::ShotSlot::Slot0)
    } else {
        None
    }
}

fn last_tangible_visit(run: &played::Run, report: &contacts::Output, launch: &projectiles::State) {
    assert_eq!(report.visits.len(), 2);
    let last = report.visits.last().unwrap();
    assert_eq!(last.slot.ordinal(), 1);
    assert_eq!(last.consumed, None);
    assert_eq!(
        run.production.state().projectiles.as_deref().unwrap().count,
        projectiles::ShotCount(0)
    );
    let later = run
        .view()
        .unwrap()
        .state
        .station
        .doors()
        .next_back()
        .unwrap()
        .shot_contact(
            &run.played.rules().ceres,
            &run.played.content().door_program,
        )
        .unwrap();
    assert_eq!(later, collision::DoorContact::Passable);
    let mut invented = centred(launch, last.shape).unwrap();
    assert_eq!(invented.contact_door(last.conditions, later), None);
    assert_eq!(
        invented.contact_door(last.conditions, last.shape),
        Some(projectiles::ShotSlot::Slot0)
    );
}

fn centred(
    launch: &projectiles::State,
    shape: collision::DoorContact,
) -> Option<projectiles::State> {
    use projectiles::{FixedPosition, PixelFraction, ShotSlot, ShotState};
    let collision::DoorContact::Box(contact) = shape else {
        return None;
    };
    let ShotState::Flying { body, consumed } = &launch.slots[ShotSlot::Slot0] else {
        return None;
    };
    let position = types::Pair {
        x: FixedPosition::from_parts(contact.centre.x.0, PixelFraction(0)),
        y: FixedPosition::from_parts(contact.centre.y.0, PixelFraction(0)),
    };
    let mut invented = launch.clone();
    invented.hold_shot(
        ShotSlot::Slot0,
        ShotState::Flying {
            body: projectiles::ShotBody {
                position,
                ..body.clone()
            },
            consumed: *consumed,
        },
        invented.count,
    );
    Some(invented)
}

fn admit(
    run: &mut played::Run,
    seed: &oracle_record::FrameRecord,
    power: &weapons::Content,
    policy: Option<&str>,
) {
    let initial = weapons::ordinary_input(&seed.wram, power, &[]).unwrap();
    let snapshot = PowerRoomSnapshot {
        room: run.room_snapshot(),
        shots: Box::new(weapons::seed(&seed.wram, power).unwrap()),
    };
    let admission = contacts::Admission::Placed {
        policy,
        pending_aim: initial.update.cannon.pending_aim,
    };
    let live = run
        .played
        .admit_contacts(
            snapshot,
            contacts::Beam {
                power: Box::new(power.weapons.clone()),
                rules: projectiles::Rules::REFERENCE,
            },
            admission,
        )
        .unwrap();
    run.replace_production(live);
}

fn compare_visits(
    visits: &[DoorReceipt],
    turn: &played::rows::Turn,
    power: &weapons::Content,
    policy: Option<&str>,
) {
    let entering = &turn.previous.wram;
    let cut = turn.cut;
    let slots: &[u8] = if policy.is_some() { &[1] } else { &[0, 1] };
    let comparison = weapons::ordinary_input(entering, power, slots).unwrap();
    assert_eq!(visits.len(), slots.len(), "visit count at {cut}");
    let actual = visits
        .iter()
        .map(|visit| visit.opportunity)
        .collect::<Vec<_>>();
    assert_eq!(actual, comparison.opportunities, "door at {cut}");
    for visit in visits {
        let hit = expected_hit(cut, visit.opportunity.actor);
        assert_eq!(visit.consumed, hit, "contact at {cut}");
    }
}

fn observed_admission<'a>(seed: &[u8], policy: Option<&'a str>) -> Admission<'a> {
    Admission {
        policy,
        permissions: permissions(seed, observed_time(seed, 0x185e)),
    }
}

fn run_until(policy: Option<&str>, last: u64) {
    let sources = sources();
    let watched = Watched::load(&sources);
    let lock = played::read_lock(&sources).unwrap();
    let mut rows = played::open_rows(&sources, &lock, "chain-any-0003-DFD7").unwrap();
    let seed = rows.record(156).unwrap();
    let content = played::ordinary::Content::load(&sources.rom).unwrap();
    let power = weapons::Content::load(&sources.rom).unwrap();
    let witnesses = rows.witnesses().unwrap();
    let mut run = played::Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = played::seed_controller(&seed).unwrap();
    admit(&mut run, &seed, &power, policy);
    let admission = observed_admission(&seed.wram, policy);
    let mut replay = Replay::new(Playback::new(seed, controller, 157..=last));
    let mut launch = None;
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut).unwrap();
        let report = advance(&mut run, turn, &power, &admission);
        match cut {
            157 => {
                launch_offers(&run, &report);
                launch = run.production.state().projectiles.clone();
            }
            177 => last_tangible_visit(&run, &report, launch.as_deref().unwrap()),
            _ => {}
        }
        let visits = report.visits.iter().map(receipt).collect::<Vec<_>>();
        if policy.is_none() && cut <= 161 {
            watched.check_room(turn, &power, &visits);
        }
        compare_visits(&visits, turn, &power, policy);
        if policy.is_none() {
            compare_doors(&run, &turn.current.wram);
        }
        let expected = weapons::expected(&turn.current.wram, &power).unwrap();
        let actual =
            weapons::initial(run.production.state().projectiles.as_deref().unwrap()).unwrap();
        assert_eq!(compared(cut, &expected, &actual), Ok(()));
    }
}

#[test]
#[ignore = "pinned record cache, ordinary Power and the two Ceres doors"]
fn ordinary_door_visits_follow_the_shot_from_launch_to_retirement() {
    run_until(None, 177);
    run_until(Some("ViewportOnly"), 161);
}
