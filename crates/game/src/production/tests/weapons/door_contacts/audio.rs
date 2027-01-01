use super::{
    ActorUpdates, Bypass, ContactFacts, CueId, EffectRefusal, EffectService, Phase,
    PowerRoomSnapshot, Production, ProductionFault, RUN, Request, RoomSnapshot, SceneFrame,
    SceneOutputs, ShotSlot, ShotState, SoundGroup, Unsupported, admit, contacts, door, hud_frame,
    inputs, passing, played, power, room, shots, snapshot, sound_admission, step,
};
use crate::production::weapons::QuietBeamWorld;
use enum_map::EnumMap;
use projectiles::Event;
use sound::{CueAllowance, EffectOfferResult, SenderCheckpoint, SenderProgress};
use std::collections::VecDeque;

const fn older(group: SoundGroup) -> CueId {
    match group {
        SoundGroup::Action => CueId::Hurt,
        SoundGroup::Ambient => CueId::ShaftExplosion,
        SoundGroup::Contact => CueId::Land,
    }
}

fn before() -> Production {
    let start = snapshot(Vec::from([door(132, Phase::Closed)]));
    let senders = EnumMap::from_fn(|group| queued(older(group)));
    let mut state = played::State {
        sender: SenderCheckpoint {
            senders,
            ..start.room.room.sender
        },
        ..start.room.room
    };
    state.hold_whole_energy(types::WholeEnergy::new(99).unwrap());
    let starting = PowerRoomSnapshot {
        room: RoomSnapshot {
            room: state,
            ..start.room
        },
        shots: Box::new(projectiles::State {
            cooldown: projectiles::ShotCooldown(1),
            ..projectiles::State::newly_created()
        }),
    };
    let mut game = admit(
        starting,
        contacts::Admission::Placed {
            policy: None,
            pending_aim: Some(types::weapons::FiringDirection::Right),
        },
    )
    .unwrap();
    let blank = game.composed().unwrap().video.clone();
    let _ = continue_room(&mut game);
    assert_eq!(shots(&game).cooldown, projectiles::ShotCooldown(1));
    assert_eq!(
        room(&game).station.contacts.as_ref().unwrap().pending_aim,
        Some(types::weapons::FiringDirection::Right)
    );
    assert_ne!(game.composed().unwrap().video, blank);
    game
}

fn queued(cue: CueId) -> sound::SenderState {
    sound::SenderState {
        queue: VecDeque::from([cue]).try_into().unwrap(),
        progress: SenderProgress::Ready,
    }
}

fn continue_room(game: &mut Production) -> Box<contacts::Output> {
    let first = passing();
    let held = played::passage::Passing {
        timing: played::passage::Timing {
            work_begun: session::modes::WorkStart::Continues,
            ..first.timing
        },
        ..first
    };
    step(
        game,
        &held,
        ContactFacts {
            actor_updates: ActorUpdates::Disabled,
            ..RUN
        },
    )
    .unwrap()
}

fn launch(
    game: &mut Production,
    terrain: &QuietBeamWorld,
    reply: Request,
) -> Result<Box<contacts::Output>, ProductionFault> {
    let mut replies = EnumMap::from_array([Request::Absent; 3]);
    replies[SoundGroup::Action] = reply;
    let passing = sound_admission::service(EffectService::Ordinary(replies));
    let frame = played::Frame {
        inputs: &inputs(types::button::SHOOT),
        passing: &passing,
        hud: hud_frame(),
    };
    let turn = SceneFrame::DoorContacts(&contacts::Cut {
        room: frame.into(),
        permissions: contacts::Permissions::Supplied(RUN),
        bypass: Bypass::None,
        weapon: &super::super::held_right(100),
        power: contacts::Power {
            pose: projectiles::PowerPose::Fall,
            ..power()
        },
        terrain,
    });
    match game.advance(turn.into())?.scene {
        Some(SceneOutputs::DoorContacts(output)) => Ok(output),
        _ => Err(ProductionFault::WrongScope),
    }
}

fn wall() -> QuietBeamWorld {
    let solid = data::level::BlockKind::Solid(data::level::Bts(0));
    QuietBeamWorld::new(16, 16, &Vec::from_iter(std::iter::repeat_n(solid, 256))).unwrap()
}

#[derive(Clone, Copy)]
enum Flight {
    Clear,
    Blocked,
}

fn joined(cue: CueId, queue: SoundGroup, allowance: CueAllowance) -> EffectOfferResult {
    EffectOfferResult {
        cue,
        queue,
        allowance,
        occasion: sound::EffectOccasion::Usual,
        permission: sound::OfferPermission::Enabled,
        waiting: sound::SoundsWaiting::try_from(1).unwrap(),
        result: sound::EffectDisposition::Joined,
    }
}

impl Flight {
    fn check_events(self, output: &contacts::Output) {
        let slot = ShotSlot::Slot0;
        let fire = Event::FireSound {
            slot,
            offer: sound::EffectOffer::usual(CueId::Beam),
        };
        let protect = Event::Protection(collision::ProtectionFrames(10));
        let aim = Event::PendingAimConsumed;
        let beam = joined(CueId::Beam, SoundGroup::Action, CueAllowance::Fifteen);
        let door = joined(CueId::Door, SoundGroup::Contact, CueAllowance::Six);
        match self {
            Self::Clear => {
                assert_eq!(output.events, [fire, protect, aim]);
                assert_eq!(output.room.room.effects, [beam, door]);
            }
            Self::Blocked => {
                let burst = Event::ImpactSound {
                    slot,
                    offer: sound::EffectOffer::usual(CueId::BeamImpact),
                };
                let sound = joined(CueId::BeamImpact, SoundGroup::Ambient, CueAllowance::Six);
                assert_eq!(output.events, [fire, protect, aim, burst]);
                assert_eq!(output.room.room.effects, [beam, sound, door]);
            }
        }
        assert_eq!(output.visits.len(), 1);
        assert_eq!(output.visits.first().unwrap().consumed, None);
    }

    fn after_service(self, group: SoundGroup) -> sound::SenderState {
        let queue = match (self, group) {
            (_, SoundGroup::Action) => queued(CueId::Beam).queue,
            (_, SoundGroup::Contact) => queued(CueId::Door).queue,
            (Self::Blocked, SoundGroup::Ambient) => queued(CueId::BeamImpact).queue,
            (Self::Clear, SoundGroup::Ambient) => sound::CueQueue::default(),
        };
        sound::SenderState {
            queue,
            progress: SenderProgress::AwaitCue(older(group)),
        }
    }

    fn check_launch(self, live: &Production, output: &contacts::Output) {
        self.check_events(output);
        let requests = EnumMap::from_fn(|group| Request::Cue(older(group)));
        let sender = SenderCheckpoint {
            senders: EnumMap::from_fn(|group| self.after_service(group)),
            request_lines: requests,
            current: sound::OfferCurrent::ENABLED,
        };
        assert_eq!(room(live).sender, sender);
        let writes = EnumMap::from_fn(|group| Some(requests[group]));
        assert_eq!(output.room.room.effect_writes, writes);
        assert_eq!(shots(live).cooldown, projectiles::ShotCooldown(15));
        assert_eq!(shots(live).count, projectiles::ShotCount(1));
        let shot = &shots(live).slots[ShotSlot::Slot0];
        let body = shot.body().unwrap().clone();
        let expected = match self {
            Self::Clear => ShotState::Flying {
                body,
                consumed: projectiles::ShotConsumption::Available,
            },
            Self::Blocked => ShotState::Impact { body },
        };
        assert_eq!(shot, &expected);
        assert_eq!(
            room(live).station.contacts.as_ref().unwrap().pending_aim,
            None
        );
    }
}

fn quiet(live: &mut Production) -> Box<contacts::Output> {
    let prior = live.clone();
    let output = continue_room(live);
    assert_eq!(output.events, Vec::new());
    assert_eq!(output.room.room.effects, Vec::new());
    assert_eq!(output.room.room.effect_writes, EnumMap::default());
    assert_eq!(room(live).sender, room(&prior).sender);
    assert_eq!(shots(live), shots(&prior));
    output
}

fn retry(flight: Flight, terrain: &QuietBeamWorld) {
    let mut live = before();
    let saved = live.save().unwrap();
    let mut local = live.restore_from(&saved).unwrap();
    let mut restored =
        Production::restore(&saved, live.content().clone(), live.context.rules.clone()).unwrap();
    let mut uninterrupted = live.clone();
    let original = live.clone();
    let accepted = launch(&mut uninterrupted, terrain, Request::Absent).unwrap();
    flight.check_launch(&uninterrupted, &accepted);
    assert_ne!(
        room(&uninterrupted).station.actors,
        room(&original).station.actors
    );
    assert_ne!(
        room(&uninterrupted).samus.drawn_controls,
        room(&original).samus.drawn_controls
    );

    let after = uninterrupted.save().unwrap();
    let continuation = quiet(&mut uninterrupted);
    for attempt in [&mut live, &mut local, &mut restored] {
        assert_eq!(
            launch(attempt, terrain, Request::Cue(CueId::Door)),
            Err(ProductionFault::Unsupported(Unsupported::Played(
                played::Fault::Sound(EffectRefusal::WrongQueue)
            )))
        );
        assert_eq!(attempt.composed().unwrap(), original.composed().unwrap());
        assert_eq!(attempt.save().unwrap(), saved);
        assert_eq!(launch(attempt, terrain, Request::Absent).unwrap(), accepted);
        assert_eq!(attempt.save().unwrap(), after);
        assert_eq!(quiet(attempt), continuation);
        assert_eq!(
            attempt.composed().unwrap(),
            uninterrupted.composed().unwrap()
        );
    }
}

#[test]
fn the_door_and_flying_shot_retry_their_sender_only_once() {
    retry(Flight::Clear, &super::super::world());
}

#[test]
fn the_door_and_burst_retry_all_three_senders_only_once() {
    retry(Flight::Blocked, &wall());
}
