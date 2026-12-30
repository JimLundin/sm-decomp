use super::super::{discovery, intro::Fault, intro_missiles, intro_rooms};
use super::{
    ActorsContent, intro_actor::TurnOwners, intro_cannon::Launcher, intro_cannon::RecordedFire,
};
use crate::production::playback::{self, Playback};
use core::num::Wrapping;
use player::movement::UnknownPose;
use scenes::intro::DiscoveryReply;
use scenes::playback::ScenePhase;
use types::supplies::Ammo;
use types::{Pair, Parity, Parts};

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "SavedDiscoveryRoom")]
pub struct DiscoveryRoom {
    playback: Playback,
    encounter: discovery::DiscoveryState,
    publication: Option<discovery::Publication>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedDiscoveryRoom {
    playback: Playback,
    encounter: discovery::DiscoveryState,
}

#[derive(serde::Serialize)]
struct SavingDiscoveryRoom<'room> {
    playback: &'room Playback,
    encounter: &'room discovery::DiscoveryState,
}

impl From<SavedDiscoveryRoom> for DiscoveryRoom {
    fn from(
        SavedDiscoveryRoom {
            playback,
            encounter,
        }: SavedDiscoveryRoom,
    ) -> Self {
        Self {
            playback,
            encounter,
            publication: None,
        }
    }
}

impl serde::Serialize for DiscoveryRoom {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        SavingDiscoveryRoom {
            playback: &self.playback,
            encounter: &self.encounter,
        }
        .serialize(serializer)
    }
}

pub(in crate::production) struct DiscoveryTurn {
    pub(in crate::production) reply: DiscoveryReply,
    pub(in crate::production) sounds: Vec<sound::EffectOffer>,
}

pub(in crate::production) struct TurnContent<'a> {
    pub(in crate::production) motion: intro_rooms::Motion<'a>,
    pub(in crate::production) actors: &'a ActorsContent,
}

#[derive(Clone, Copy)]
pub(in crate::production) struct Frame {
    pub(in crate::production) dissolve: u16,
    pub(in crate::production) finish: Option<discovery::DiscoveryRequest>,
    pub(in crate::production) parity: Parity,
}

impl DiscoveryRoom {
    pub(in crate::production) const fn take_publication(
        &mut self,
    ) -> Option<discovery::Publication> {
        self.publication.take()
    }

    pub(in crate::production) fn retain_publication(
        &mut self,
        publication: Option<discovery::Publication>,
    ) {
        self.publication = publication;
    }

    pub(super) fn can_accept_playback(&self, pad: &playback::Content) -> bool {
        pad.can_accept_phase(self.playback.phase())
    }

    pub(super) fn start(
        room: &mut intro_rooms::State<Box<projectiles::State>>,
        content: &ActorsContent,
    ) -> Result<Self, Fault> {
        let art = content.discovery.as_ref().ok_or(Fault::DiscoveryRoom)?;
        room.start(
            intro_rooms::RoomStart::Discovery,
            &content.room.rooms,
            &content.room.appearance,
        )
        .map_err(Fault::IntroRoom)?;
        let mut playback = Playback::OFF;
        if playback.start(&content.pad, playback::SceneStart::Discovery)
            == Some(playback::Handoff::StartDiscovery)
        {
            let mut encounter = discovery::DiscoveryState::dormant();
            let publication = art.turn(
                &mut encounter,
                discovery::Cut {
                    end: discovery::CutEnd::Unfinished,
                    request: Some(discovery::DiscoveryRequest::StartDiscovery),
                },
                refused_room_turn,
            )?;
            Ok(Self {
                playback,
                encounter,
                publication: Some(publication),
            })
        } else {
            Err(Fault::IntroControls)
        }
    }

    #[must_use]
    pub const fn encounter(&self) -> &discovery::DiscoveryState {
        &self.encounter
    }

    pub(super) fn turn(
        &mut self,
        owners: &mut TurnOwners<'_>,
        frame: Frame,
        turn: &TurnContent<'_>,
    ) -> Result<DiscoveryTurn, Fault> {
        let art = turn.actors.discovery.as_ref().ok_or(Fault::DiscoveryRoom)?;
        let mut room = RoomAdvance {
            playback: &mut self.playback,
            owners,
            frame,
            turn,
            sounds: None,
        };
        let publication = art.turn(
            &mut self.encounter,
            discovery::Cut {
                end: discovery::CutEnd::Finished,
                request: frame.finish,
            },
            || room.view(),
        )?;
        let reply = publication.reply;
        let sounds = room
            .sounds
            .into_iter()
            .flatten()
            .chain(publication.sounds.iter().copied())
            .collect();
        self.publication = Some(publication);
        Ok(DiscoveryTurn { reply, sounds })
    }
}

struct RoomAdvance<'a, 'o> {
    playback: &'a mut Playback,
    owners: &'a mut TurnOwners<'o>,
    frame: Frame,
    turn: &'a TurnContent<'a>,
    sounds: Option<Vec<sound::EffectOffer>>,
}

impl RoomAdvance<'_, '_> {
    fn view(&mut self) -> Result<discovery::RoomView, Fault> {
        self.sounds = Some(advance_room(
            self.playback,
            self.owners,
            self.frame,
            self.turn,
        )?);
        let position = self.owners.room.actor.samus.movement.position;
        let Wrapping(x) = position.x.pixel();
        let Wrapping(y) = position.y.pixel();
        Ok(discovery::RoomView {
            centre: Pair {
                x: i32::from(x),
                y: i32::from(y),
            },
            scroll: Pair { x: 0, y: 0 },
        })
    }
}

fn advance_room(
    playback: &mut Playback,
    owners: &mut TurnOwners<'_>,
    frame: Frame,
    turn_content: &TurnContent<'_>,
) -> Result<Vec<sound::EffectOffer>, Fault> {
    let content = &turn_content.actors;
    let phase = playback.phase();
    let Wrapping(x) = owners.room.actor.samus.movement.position.x.pixel();
    let turn = playback.turn(
        &content.pad,
        playback::WholeX(x),
        playback::CrossfadeCount(frame.dissolve),
    );
    let sample = turn.pad.ok_or(Fault::IntroControls)?;
    let pad = intro_rooms::DemoPad {
        held: playback::buttons(sample.current.held),
        pressed: playback::buttons(sample.current.pressed),
    };
    let control = DemoControl {
        phase,
        pad,
        previous: RecordedFire::pressed_in(playback::buttons(sample.previous.pressed)),
    };
    match (turn.handoff, frame.finish) {
        (Some(playback::Handoff::Release), Some(discovery::DiscoveryRequest::FinishDiscovery)) => {
            release_turn(owners, control, turn_content)
        }
        (None, _) => played_turn(owners, control, frame, turn_content),
        _ => Err(Fault::IntroControls),
    }
}

fn release_turn(
    owners: &mut TurnOwners<'_>,
    control: DemoControl,
    turn_content: &TurnContent<'_>,
) -> Result<Vec<sound::EffectOffer>, Fault> {
    let actor = release(owners, control, turn_content)?;
    owners.room.hold_actor(actor);
    Ok(Vec::new())
}

fn played_turn(
    owners: &mut TurnOwners<'_>,
    demo: DemoControl,
    frame: Frame,
    turn: &TurnContent<'_>,
) -> Result<Vec<sound::EffectOffer>, Fault> {
    let TurnContent { motion, actors } = turn;
    let entered = owners
        .room
        .actor
        .enter_turn(demo.phase, motion.movement)
        .map_err(Fault::IntroRoom)?;
    let item_controls = owners
        .room
        .actor
        .recorded_item_controls(entered.item_controls, owners.stock_at_start(motion.items));
    fire_recorded(
        owners,
        RecordedFire::of(demo.pad, demo.previous, entered.weapons),
        &actors.missiles,
    )?;
    let room_turn = owners
        .room
        .actor_turn(
            intro_rooms::PadFrame {
                pad: demo.pad,
                parity: frame.parity,
            },
            intro_rooms::RoomMotion {
                content: &actors.room.rooms,
                motion: *motion,
            },
            item_controls,
        )
        .map_err(Fault::IntroRoom)?;
    if let Some(outcome) = &room_turn.movement {
        owners.cannon.moved(outcome);
    }
    Ok(room_turn.sounds)
}

fn fire_recorded(
    owners: &mut TurnOwners<'_>,
    fire: RecordedFire,
    missiles: &intro_missiles::Content,
) -> Result<(), Fault> {
    let input = owners.cannon.inputs(&owners.room.actor, fire, missiles)?;
    let stock = owners.entry.supplies.ammunition[Ammo::Missiles];
    let prepared = input.update(&owners.room.actor, stock, missiles)?;
    let _ = owners
        .cannon
        .publish(&mut owners.room.actor, &mut owners.entry.supplies, prepared)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct DemoControl {
    phase: ScenePhase,
    pad: intro_rooms::DemoPad,
    previous: projectiles::ShootPress,
}

fn release(
    owners: &mut TurnOwners<'_>,
    request: DemoControl,
    turn: &TurnContent<'_>,
) -> Result<intro_rooms::Actor<Box<projectiles::State>>, Fault> {
    let mut actor = owners.room.actor.clone();
    let control = actor
        .enter_turn(request.phase, turn.motion.movement)
        .map_err(Fault::IntroRoom)?;
    let _ = actor
        .samus
        .movement
        .hold_ordinary_proposal(request.pad.held, request.pad.pressed, turn.motion.items)
        .map_err(unknown_pose)?;
    let input = owners.cannon.inputs(
        &actor,
        RecordedFire::of(request.pad, request.previous, control.weapons),
        &turn.actors.missiles,
    )?;
    let spaced = intro_missiles::SpacedRelease::begin(&actor.shots);
    let item_controls = actor.recorded_item_controls(
        control.item_controls,
        owners.stock_at_start(turn.motion.items),
    );
    actor.samus.apply_item_controls(item_controls);
    let prepared = input.continue_release(
        spaced,
        Launcher {
            actor: &actor,
            stock: owners.entry.supplies.ammunition[Ammo::Missiles],
        },
        &turn.actors.missiles,
    )?;
    let _ = owners
        .cannon
        .publish(&mut actor, &mut owners.entry.supplies, prepared)?;
    actor.carry.hold_demo(request.pad);
    Ok(actor)
}

const fn unknown_pose(UnknownPose(pose): UnknownPose) -> Fault {
    Fault::IntroRoom(intro_rooms::Fault::Samus(super::super::Fault::Player(
        player::Unplayed::Pose(pose),
    )))
}

#[cfg(test)]
mod tests;

pub(crate) const fn refused_room_turn() -> Result<discovery::RoomView, Fault> {
    Err(Fault::IntroRoomTurn)
}
