use super::room::flying;
use crate::production::played::{
    self,
    tests::{
        content, held_door, hud_frame, inputs, ordinary_clock_snapshot, passing, rules,
        sound_admission, state,
    },
};
use crate::production::{
    AdmissionFault, FrameInput, PowerRoomSnapshot, Production, ProductionFault, RoomAdmission,
    RoomSnapshot, SceneFrame, SceneOutputs, Unsupported, contacts,
};
use actors::door::{
    CeresDoor, DoorVariant,
    phase::{Phase, Quarter},
};
use actors::population::participation::Bypass;
use collision::{ActorUpdates, ContactFacts, ContactTime, Interactions};
use core::num::Wrapping;
use projectiles::{ShotConsumption, ShotSlot, ShotState};
use sound::{CueId, EffectRefusal, EffectService, Request, SoundGroup};
use types::Pair;

mod audio;
mod placement;

const RUN: ContactFacts = ContactFacts {
    actor_updates: ActorUpdates::Enabled,
    interactions: Interactions::Enabled,
    samus_time: ContactTime::Running,
    enemies_time: ContactTime::Running,
};

fn door(x: u16, phase: Phase) -> CeresDoor {
    held_door(
        DoorVariant::DoorLeft,
        phase,
        1,
        Pair {
            x: Wrapping(x),
            y: Wrapping(128),
        },
    )
}

fn snapshot(doors: Vec<CeresDoor>) -> PowerRoomSnapshot {
    let snapshot = ordinary_clock_snapshot();
    let mut senders = snapshot.room.sender.senders;
    senders[SoundGroup::Contact] = sound::SenderState {
        queue: std::collections::VecDeque::from([CueId::Footstep])
            .try_into()
            .unwrap(),
        ..senders[SoundGroup::Contact].clone()
    };
    let room = played::State {
        station: state(doors).station,
        sender: sound::SenderCheckpoint {
            senders,
            ..snapshot.room.sender
        },
        ..snapshot.room
    };
    PowerRoomSnapshot {
        room: RoomSnapshot { room, ..snapshot },
        shots: Box::new(flying()),
    }
}

fn admit(
    input: PowerRoomSnapshot,
    admission: contacts::Admission<'_>,
) -> Result<Production, AdmissionFault> {
    admit_with_content(input, admission, content())
}

fn admit_with_content(
    input: PowerRoomSnapshot,
    admission: contacts::Admission<'_>,
    assets: played::Content,
) -> Result<Production, AdmissionFault> {
    RoomAdmission::new(assets, rules()).unwrap().admit_contacts(
        input,
        contacts::Beam {
            power: Box::new(super::content()),
            rules: projectiles::Rules::REFERENCE,
        },
        admission,
    )
}

fn place(doors: Vec<CeresDoor>, policy: Option<&str>) -> Production {
    admit(
        snapshot(doors),
        contacts::Admission::Placed {
            policy,
            pending_aim: None,
        },
    )
    .unwrap()
}

fn power() -> contacts::Power {
    contacts::Power {
        pose: projectiles::PowerPose::Standing,
        active_beams: types::Set::default(),
        charge: 0,
        hyper: projectiles::EquipmentActivity::Inactive,
        grapple: projectiles::EquipmentActivity::Inactive,
    }
}

fn step(
    live: &mut Production,
    passing: &played::passage::Passing,
    permissions: ContactFacts,
) -> Result<Box<contacts::Output>, ProductionFault> {
    with_power(
        live,
        passing,
        contacts::Permissions::Supplied(permissions),
        power(),
    )
}

fn with_power(
    live: &mut Production,
    passing: &played::passage::Passing,
    permissions: contacts::Permissions,
    setup: contacts::Power,
) -> Result<Box<contacts::Output>, ProductionFault> {
    let room = played::Frame {
        inputs: &inputs(types::Buttons::default()),
        passing,
        hud: hud_frame(),
    };
    let frame = SceneFrame::DoorContacts(&contacts::Cut {
        room: room.into(),
        permissions,
        bypass: Bypass::None,
        weapon: &super::input(),
        power: setup,
        terrain: &super::world(),
    });
    let result = live.advance(frame.into())?;
    match result.scene {
        Some(SceneOutputs::DoorContacts(output)) => Ok(output),
        _ => Err(ProductionFault::WrongScope),
    }
}

fn room(live: &Production) -> &played::State {
    live.composed()
        .unwrap()
        .mode
        .as_ref()
        .and_then(crate::ModeState::played)
        .unwrap()
}

fn shots(live: &Production) -> &projectiles::State {
    live.projectiles().unwrap()
}

#[test]
fn the_second_door_can_receive_the_same_marked_shot_before_removal() {
    let mut live = place(
        Vec::from([door(132, Phase::Closed), door(132, Phase::Closed)]),
        None,
    );
    let output = step(&mut live, &passing(), RUN).unwrap();
    assert_eq!(output.visits.len(), 2);
    let [first, second] = output.visits.first_chunk().unwrap();
    assert_eq!(first.slot.ordinal(), 0);
    assert_eq!(first.occurrence(), 0);
    assert_eq!(second.slot.ordinal(), 1);
    assert_eq!(second.occurrence(), 1);
    assert_eq!(first.consumed, Some(ShotSlot::Slot0));
    assert_eq!(second.consumed, first.consumed);
    let shot = &shots(&live).slots[ShotSlot::Slot0];
    assert_eq!(
        shot,
        &ShotState::Flying {
            body: shot.body().unwrap().clone(),
            consumed: ShotConsumption::Consumed,
        }
    );
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    let next = step(&mut live, &passing(), RUN).unwrap();
    assert_eq!(next, step(&mut restored, &passing(), RUN).unwrap());
    assert_eq!(next.visits.iter().find_map(|visit| visit.consumed), None);
    assert_eq!(shots(&live).count, projectiles::ShotCount(0));
    assert_eq!(restored.save().unwrap(), live.save().unwrap());
}

#[test]
fn late_refusal_keeps_the_nonempty_queue_and_shot_for_retry() {
    let mut live = place(Vec::from([door(132, Phase::Closed)]), None);
    let saved = live.save().unwrap();
    let original = live.clone();
    let mut uninterrupted = live.restore_from(&saved).unwrap();
    let mut restored =
        Production::restore(&saved, live.content().clone(), live.context.rules.clone()).unwrap();
    let accepted = step(&mut uninterrupted, &passing(), RUN).unwrap();
    assert_eq!(
        accepted.visits.first().unwrap().consumed,
        Some(ShotSlot::Slot0)
    );
    assert_eq!(accepted.room.room.effects.first().unwrap().cue, CueId::Door);
    assert_ne!(room(&uninterrupted).sender, room(&live).sender);
    assert_ne!(shots(&uninterrupted), shots(&live));
    let wrong = sound_admission::service(EffectService::Ordinary(sound_admission::replies(
        Request::Cue(CueId::Door),
    )));
    for attempt in [&mut live, &mut restored] {
        assert_eq!(
            step(attempt, &wrong, RUN),
            Err(ProductionFault::Unsupported(Unsupported::Played(
                played::Fault::Sound(EffectRefusal::WrongQueue)
            )))
        );
        assert_eq!(attempt.save().unwrap(), saved);
        assert_eq!(room(attempt).sender, room(&original).sender);
        assert_eq!(shots(attempt), shots(&original));
        assert_eq!(step(attempt, &passing(), RUN).unwrap(), accepted);
        assert_eq!(attempt.save().unwrap(), uninterrupted.save().unwrap());
    }
}

#[test]
fn policy_is_kept_across_both_checkpoint_readers_and_a_sparse_visit() {
    let doors = Vec::from([
        door(340, Phase::Closed),
        door(132, Phase::Opening(Quarter::Fourth)),
    ]);
    let default = place(doors.clone(), None);
    let explicit = place(doors.clone(), Some("ProcessOffScreen"));
    assert_eq!(default.save().unwrap(), explicit.save().unwrap());
    let mut window = place(doors, Some("ViewportOnly"));
    assert_eq!(
        window.restore_from(&default.save().unwrap()).err(),
        Some(AdmissionFault::RulesChanged)
    );
    let prior = window.save().unwrap();
    let portable = RoomAdmission::into_power_room(window.clone()).unwrap();
    let mut restored = admit(
        portable,
        contacts::Admission::Resume {
            policy: Some("ViewportOnly"),
        },
    )
    .unwrap();
    assert_eq!(restored.save().unwrap(), prior);
    let output = step(&mut window, &passing(), RUN).unwrap();
    assert_eq!(output, step(&mut restored, &passing(), RUN).unwrap());
    assert_eq!(output.visits.len(), 1);
    let [second] = output.visits.first_chunk().unwrap();
    assert_eq!(second.slot.ordinal(), 1);
    assert_eq!(second.occurrence(), 0);
    assert_eq!(second.consumed, Some(ShotSlot::Slot0));
    let next = step(&mut window, &passing(), RUN).unwrap();
    assert_eq!(
        next.visits.first().unwrap().shape,
        collision::DoorContact::Passable
    );
}

#[test]
fn a_vent_mixed_with_a_door_requires_an_actual_mutable_actor_visit() {
    use actors::population::roster::{RoomActor, StationActor};
    use actors::vent::{Vent, puff::VentFacing};
    let first = door(132, Phase::Closed);
    let mut mixed = snapshot(Vec::from([first]));
    let vent = Vent::place(VentFacing::Down, first.position, 0);
    mixed
        .room
        .room
        .station
        .actors
        .replace(Vec::from([
            StationActor::Room(RoomActor::Door(first)),
            StationActor::Room(RoomActor::Vent(vent)),
        ]))
        .unwrap();
    let result = admit(
        mixed,
        contacts::Admission::Placed {
            policy: None,
            pending_aim: None,
        },
    );
    assert_eq!(
        result.err(),
        Some(AdmissionFault::Played(played::Fault::DoorContacts(
            contacts::Refusal::UnsupportedPopulation
        )))
    );
}

const RESUME: contacts::Admission<'static> = contacts::Admission::Resume { policy: None };

fn portable() -> PowerRoomSnapshot {
    RoomAdmission::into_power_room(place(Vec::from([door(132, Phase::Closed)]), None)).unwrap()
}

#[test]
fn the_weapon_receiver_refuses_competing_gear_before_door_work() {
    let mut live = place(Vec::from([door(132, Phase::Closed)]), None);
    let saved = live.save().unwrap();
    let setup = contacts::Power {
        grapple: projectiles::EquipmentActivity::Active,
        ..power()
    };
    assert_eq!(
        with_power(
            &mut live,
            &passing(),
            contacts::Permissions::Supplied(RUN),
            setup
        ),
        Err(ProductionFault::Unsupported(Unsupported::Played(
            played::Fault::DoorContacts(contacts::Refusal::UnsupportedPower)
        )))
    );
    assert_eq!(live.save().unwrap(), saved);
    let mut restored = live.restore_from(&saved).unwrap();
    assert_eq!(
        step(&mut live, &passing(), RUN).unwrap(),
        step(&mut restored, &passing(), RUN).unwrap()
    );
}

fn replace(input: &mut PowerRoomSnapshot, doors: Vec<CeresDoor>) {
    use actors::population::roster::{RoomActor, StationActor};
    let members = doors
        .into_iter()
        .map(|door| StationActor::Room(RoomActor::Door(door)))
        .collect();
    input.room.room.station.actors.replace(members).unwrap();
}

#[test]
fn detaching_the_pool_or_changing_the_participation_or_slot_is_refused() {
    let original = portable();
    let room = RoomAdmission::new(content(), rules()).unwrap();
    let missing = || {
        AdmissionFault::Played(played::Fault::DoorContacts(
            contacts::Refusal::MissingRecord,
        ))
    };
    assert_eq!(room.admit(original.room.clone()).err(), Some(missing()));
    let detached = room.save(&original.room).unwrap();
    assert_eq!(room.restore(&detached).err(), Some(missing()));
    let alternate = contacts::Admission::Resume {
        policy: Some("ViewportOnly"),
    };
    assert_eq!(
        admit(original.clone(), alternate).err(),
        Some(AdmissionFault::Played(played::Fault::DoorContacts(
            contacts::Refusal::Policy(actors::DoorParticipationRefusal::DoorParticipationMismatch)
        )))
    );
    let mut moved = original.clone();
    replace(&mut moved, Vec::from([door(130, Phase::Closed)]));
    assert_eq!(admit(moved, RESUME).err(), Some(missing()));
    let _ = admit(original, RESUME).unwrap();
}

#[test]
fn an_arriving_wall_requires_no_record_but_a_new_tangible_door_does() {
    let mut input = portable();
    let first = door(132, Phase::Closed);
    let added = door(156, Phase::Closed);
    replace(&mut input, Vec::from([first, added]));
    assert_eq!(
        admit(input.clone(), RESUME).err(),
        Some(AdmissionFault::Played(played::Fault::DoorContacts(
            contacts::Refusal::MissingRecord
        )))
    );
    let wall = CeresDoor::place(
        DoorVariant::WallLeft,
        added.position,
        actors::population::stage::Stage::Calm,
        &content().door_program,
    )
    .door;
    replace(&mut input, Vec::from([first, wall]));
    let mut live = admit(input, RESUME).unwrap();
    let report = step(&mut live, &passing(), RUN).unwrap();
    assert_eq!(report.visits.len(), 1);
    let [only] = report.visits.first_chunk().unwrap();
    assert_eq!(only.slot.ordinal(), 0);
    assert_eq!(room(&live).station.doors().count(), 2);
    let _ = live.restore_from(&live.save().unwrap()).unwrap();
}

#[test]
fn an_unavailable_door_cursor_is_refused_before_the_shot_advances() {
    let first = door(132, Phase::Closed);
    let broken = CeresDoor {
        cursor: types::program::Cursor {
            at: types::program::At::On(types::program::StepIndex(usize::MAX)),
            ..first.cursor
        },
        ..first
    };
    let result = admit(
        snapshot(Vec::from([broken])),
        contacts::Admission::Placed {
            policy: None,
            pending_aim: None,
        },
    );
    assert_eq!(
        result.err(),
        Some(AdmissionFault::Played(played::Fault::DoorContacts(
            contacts::Refusal::Population(actors::population::participation::Refusal::InvalidDoor)
        )))
    );
}

fn protected() -> Production {
    let mut input = portable();
    input
        .room
        .room
        .station
        .contacts
        .as_mut()
        .unwrap()
        .protect_first();
    admit(input, RESUME).unwrap()
}

#[test]
fn a_held_actor_keeps_protection_but_a_stopped_contact_clock_still_spends_it() {
    for facts in [
        ContactFacts {
            samus_time: ContactTime::Stopped,
            ..RUN
        },
        ContactFacts {
            enemies_time: ContactTime::Stopped,
            ..RUN
        },
        ContactFacts {
            interactions: Interactions::Disabled,
            ..RUN
        },
        RUN,
    ] {
        spend_protection(facts);
    }
}

fn spend_protection(facts: ContactFacts) {
    let mut live = protected();
    let disabled = ContactFacts {
        actor_updates: ActorUpdates::Disabled,
        ..RUN
    };
    let held = step(&mut live, &passing(), disabled).unwrap();
    assert_eq!(held.visits, Vec::new());
    let spend = step(&mut live, &passing(), facts).unwrap();
    let protected = spend.visits.first().unwrap();
    assert_eq!(
        protected.conditions.protection_remaining,
        collision::ProtectionFrames(1)
    );
    assert_eq!(protected.consumed, None);
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    let next = step(&mut live, &passing(), RUN).unwrap();
    assert_eq!(step(&mut restored, &passing(), RUN).unwrap(), next);
    let open = next.visits.first().unwrap();
    assert_eq!(
        open.conditions.protection_remaining,
        collision::ProtectionFrames(0)
    );
    assert_eq!(open.consumed, Some(ShotSlot::Slot0));
}

#[test]
fn the_next_weapon_visit_alone_spends_the_carried_aim() {
    let aimed = Some(types::weapons::FiringDirection::Right);
    let mut live = admit(
        snapshot(Vec::from([door(195, Phase::Closed)])),
        contacts::Admission::Placed {
            policy: None,
            pending_aim: aimed,
        },
    )
    .unwrap();
    let before = shots(&live).clone();
    let start = passing();
    let continuation = played::passage::Passing {
        timing: played::passage::Timing {
            work_begun: session::modes::WorkStart::Continues,
            ..start.timing
        },
        ..start
    };
    let held = step(&mut live, &continuation, RUN).unwrap();
    assert_eq!(held.events, Vec::new());
    assert_eq!(held.visits.len(), 1);
    assert_eq!(shots(&live), &before);
    assert_eq!(
        room(&live).station.contacts.as_ref().unwrap().pending_aim,
        aimed
    );
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    let next = step(&mut live, &passing(), RUN).unwrap();
    assert_eq!(step(&mut restored, &passing(), RUN).unwrap(), next);
    assert_eq!(shots(&live).cooldown, projectiles::ShotCooldown(11));
    assert_eq!(
        room(&live).station.contacts.as_ref().unwrap().pending_aim,
        None
    );
    assert_eq!(live.save().unwrap(), restored.save().unwrap());
}

#[test]
fn the_door_visit_requires_a_pool_and_an_admitted_contact_record() {
    let entry = RoomAdmission::new(content(), rules()).unwrap();
    let input = snapshot(Vec::from([door(132, Phase::Closed)]));
    let mut unarmed = entry.admit(input.room.clone()).unwrap();
    let mut armed = entry
        .admit_power(
            input,
            Box::new(super::content()),
            projectiles::Rules::REFERENCE,
        )
        .unwrap();
    for (run, reason) in [
        (&mut unarmed, ProductionFault::WrongScope),
        (
            &mut armed,
            ProductionFault::Unsupported(Unsupported::Played(played::Fault::DoorContacts(
                contacts::Refusal::WrongTurn,
            ))),
        ),
    ] {
        let saved = run.save().unwrap();
        assert_eq!(step(run, &passing(), RUN), Err(reason));
        assert_eq!(run.save().unwrap(), saved);
    }
}

#[test]
fn a_second_projectile_update_cannot_run_beside_door_contacts() {
    let mut live = place(Vec::from([door(132, Phase::Closed)]), None);
    let saved = live.save().unwrap();
    let weapon = super::input();
    let terrain = super::world();
    let sample = inputs(types::Buttons::default());
    let work = passing();
    let request = contacts::Cut {
        room: played::Frame {
            inputs: &sample,
            passing: &work,
            hud: hud_frame(),
        }
        .into(),
        permissions: contacts::Permissions::Supplied(RUN),
        bypass: Bypass::None,
        weapon: &weapon,
        power: power(),
        terrain: &terrain,
    };
    let frame = FrameInput {
        scene: Some(SceneFrame::DoorContacts(&request)),
        ..super::Opportunity {
            input: &weapon,
            world: &terrain,
            contacts: &[],
        }
        .into()
    };
    assert_eq!(
        live.advance(frame),
        Err(ProductionFault::Unsupported(Unsupported::Power(
            crate::production::power::Refusal::UnsupportedVisit
        )))
    );
    assert_eq!(live.save().unwrap(), saved);
}
