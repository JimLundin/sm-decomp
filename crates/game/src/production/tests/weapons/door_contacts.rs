use super::room::flying;
use crate::production::played::{
    self,
    tests::{
        content, held_door, hud_frame, inputs, ordinary_clock_snapshot, passing, rules,
        sound_admission, state,
    },
};
use crate::production::{
    AdmissionFault, PowerRoomSnapshot, Production, ProductionFault, RoomAdmission, SceneFrame,
    SceneOutputs, Unsupported, contacts,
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
    let mut room = ordinary_clock_snapshot();
    room.room.station = state(doors).station;
    let sender = &mut room.room.sender.senders[SoundGroup::Contact];
    sender.queue = std::collections::VecDeque::from([CueId::Footstep])
        .try_into()
        .unwrap();
    PowerRoomSnapshot {
        room,
        shots: Box::new(flying()),
    }
}

fn admit(
    input: PowerRoomSnapshot,
    admission: contacts::Admission<'_>,
) -> Result<Production, AdmissionFault> {
    RoomAdmission::new(content(), rules())
        .unwrap()
        .admit_contacts(
            input,
            Box::new(super::content()),
            projectiles::Rules::REFERENCE,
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

fn step(
    live: &mut Production,
    passing: &played::passage::Passing,
    permissions: ContactFacts,
) -> Result<Box<contacts::Output>, ProductionFault> {
    let room = played::Frame {
        inputs: &inputs(types::Buttons::default()),
        passing,
        hud: hud_frame(),
    };
    let frame = SceneFrame::DoorContacts(contacts::Cut {
        room: room.into(),
        permissions,
        bypass: Bypass::None,
        weapon: &super::input(),
        terrain: &super::world(),
    });
    let result = live.advance(frame.into())?;
    let Some(SceneOutputs::DoorContacts(output)) = result.scene else {
        panic!()
    };
    Ok(output)
}

fn room(live: &Production) -> &played::State {
    live.state()
        .mode
        .as_ref()
        .and_then(crate::ModeState::played)
        .unwrap()
}

fn shots(live: &Production) -> &projectiles::State {
    live.state().projectiles.as_deref().unwrap()
}

#[test]
fn the_second_door_can_receive_the_same_marked_shot_before_removal() {
    let mut live = place(
        Vec::from([door(132, Phase::Closed), door(132, Phase::Closed)]),
        None,
    );
    let output = step(&mut live, &passing(), RUN).unwrap();
    let [first, second] = output.visits.as_slice() else {
        panic!()
    };
    assert_eq!(first.slot.ordinal(), 0);
    assert_eq!(first.occurrence(), 0);
    assert_eq!(second.slot.ordinal(), 1);
    assert_eq!(second.occurrence(), 1);
    assert_eq!(first.consumed, Some(ShotSlot::Slot0));
    assert_eq!(second.consumed, first.consumed);
    assert!(matches!(
        shots(&live).slots[ShotSlot::Slot0],
        ShotState::Flying {
            consumed: ShotConsumption::Consumed,
            ..
        }
    ));
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    let next = step(&mut live, &passing(), RUN).unwrap();
    assert_eq!(next, step(&mut restored, &passing(), RUN).unwrap());
    assert!(next.visits.iter().all(|visit| visit.consumed.is_none()));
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
    let [second] = output.visits.as_slice() else {
        panic!()
    };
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
