use super::super::{discovery, intro::Fault, intro_missiles, intro_rooms as rooms};
use super::{ActorsContent, intro_actor::TurnOwners, intro_cannon::RecordedFire};
use crate::exact::checkpoint::discovery::Publication as ArchivedPublication;
use crate::production::playback::{self, Playback};
use player::movement::UnknownPose;
use scenes::intro::DiscoveryReply;
use scenes::playback::{PadAction, ScenePhase};
use types::supplies::Ammo;
use types::{Pair, Parity, Parts};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "SavedDiscoveryRoom", into = "SavedDiscoveryRoom")]
pub struct DiscoveryRoom {
    playback: Playback,
    encounter: discovery::DiscoveryState,
    publication: Option<discovery::Publication>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedDiscoveryRoom {
    playback: Playback,
    encounter: discovery::DiscoveryState,
    publication: Option<ArchivedPublication>,
}

impl From<SavedDiscoveryRoom> for DiscoveryRoom {
    fn from(saved: SavedDiscoveryRoom) -> Self {
        Self {
            playback: saved.playback,
            encounter: saved.encounter,
            publication: None,
        }
    }
}

impl From<DiscoveryRoom> for SavedDiscoveryRoom {
    fn from(room: DiscoveryRoom) -> Self {
        Self {
            playback: room.playback,
            encounter: room.encounter,
            publication: None,
        }
    }
}

pub(in crate::production) struct DiscoveryTurn {
    pub(in crate::production) reply: DiscoveryReply,
    pub(in crate::production) sounds: Vec<super::Sound>,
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

    pub(super) fn accepts_playback(&self, pad: &playback::Content) -> bool {
        pad.accepts_phase(self.playback.phase())
    }

    pub(super) fn start(room: &mut rooms::State, content: &ActorsContent) -> Result<Self, Fault> {
        let art = content.discovery.as_ref().ok_or(Fault::DiscoveryRoom)?;
        room.start(
            rooms::Start::Discovery,
            &content.room.rooms,
            &content.room.appearance,
        )
        .map_err(Fault::IntroRoom)?;
        let mut playback = Playback::OFF;
        if playback.start(&content.pad, playback::SceneStart::Discovery)
            != Some(playback::Handoff::StartDiscovery)
        {
            return Err(Fault::IntroControls);
        }
        let mut encounter = discovery::DiscoveryState::dormant();
        let publication = art.turn(
            &mut encounter,
            discovery::Cut {
                end: discovery::CutEnd::Unfinished,
                request: Some(discovery::DiscoveryRequest::StartDiscovery),
            },
            || Err(Fault::IntroRoomTurn),
        )?;
        Ok(Self {
            playback,
            encounter,
            publication: Some(publication),
        })
    }

    #[must_use]
    pub const fn encounter(&self) -> &discovery::DiscoveryState {
        &self.encounter
    }

    pub(super) fn turn(
        &mut self,
        (room, owners): (&mut rooms::State, &mut TurnOwners<'_>),
        frame: Frame,
        (motion, content): (&rooms::Motion<'_>, &ActorsContent),
    ) -> Result<DiscoveryTurn, Fault> {
        let art = content.discovery.as_ref().ok_or(Fault::DiscoveryRoom)?;
        let mut sounds = Vec::new();
        let publication = art.turn(
            &mut self.encounter,
            discovery::Cut {
                end: discovery::CutEnd::Finished,
                request: frame.finish,
            },
            || {
                sounds =
                    advance_room(&mut self.playback, (room, owners), frame, (motion, content))?;
                let position = room.actor.samus.movement.position;
                Ok(discovery::RoomView {
                    centre: Pair {
                        x: i32::from(position.x.pixel().0),
                        y: i32::from(position.y.pixel().0),
                    },
                    scroll: Pair { x: 0, y: 0 },
                })
            },
        )?;
        let reply = publication.reply;
        let sounds = sounds
            .into_iter()
            .map(super::Sound::Appearance)
            .chain(
                publication
                    .sounds
                    .iter()
                    .copied()
                    .map(super::Sound::Discovery),
            )
            .collect();
        self.publication = Some(publication);
        Ok(DiscoveryTurn { reply, sounds })
    }
}

fn advance_room(
    playback: &mut Playback,
    (room, owners): (&mut rooms::State, &mut TurnOwners<'_>),
    frame: Frame,
    (motion, content): (&rooms::Motion<'_>, &ActorsContent),
) -> Result<Vec<player::appearance::SoundOffer>, Fault> {
    let phase = playback.phase();
    let turn = playback.turn(
        &content.pad,
        playback::WholeX(room.actor.samus.movement.position.x.pixel().0),
        playback::CrossfadeCount(frame.dissolve),
    );
    let sample = turn.pad.ok_or(Fault::IntroControls)?;
    let pad = rooms::DemoPad {
        held: playback::buttons(sample.current.held),
        pressed: playback::buttons(sample.current.pressed),
    };
    let previous = sample.previous.pressed[PadAction::Fire].into();
    match (turn.handoff, frame.finish) {
        (Some(playback::Handoff::Release), Some(discovery::DiscoveryRequest::FinishDiscovery)) => {
            room.actor = release(
                (&room.actor, owners),
                (phase, pad, previous),
                (motion, content),
            )?;
            Ok(Vec::new())
        }
        (None, _) => {
            let control = room
                .actor
                .enter_turn(phase, motion.movement)
                .map_err(Fault::IntroRoom)?;
            let item_controls = room
                .actor
                .recorded_item_controls(control.item_controls, owners.stock_at_start(motion.items));
            let input = owners.cannon.inputs(
                &room.actor,
                RecordedFire::of(pad, previous, control.weapons),
                &content.missiles,
            )?;
            let stock = &mut owners.entry.supplies.ammunition[Ammo::Missiles];
            let prepared = input.update(&room.actor, *stock, &content.missiles)?;
            owners.cannon.publish(&mut room.actor, stock, prepared)?;
            let turn = room
                .actor_turn(
                    (pad, frame.parity),
                    rooms::RoomMotion {
                        content: &content.room.rooms,
                        motion,
                    },
                    item_controls,
                )
                .map_err(Fault::IntroRoom)?;
            if let Some(outcome) = &turn.movement {
                owners.cannon.moved(outcome);
            }
            Ok(turn.sounds)
        }
        _ => Err(Fault::IntroControls),
    }
}

fn release(
    (before, owners): (&rooms::Actor, &mut TurnOwners<'_>),
    (phase, pad, previous): (ScenePhase, rooms::DemoPad, projectiles::ShootPress),
    (motion, content): (&rooms::Motion<'_>, &ActorsContent),
) -> Result<rooms::Actor, Fault> {
    let mut actor = before.clone();
    let control = actor
        .enter_turn(phase, motion.movement)
        .map_err(Fault::IntroRoom)?;
    actor
        .samus
        .movement
        .hold_ordinary_proposal(pad.held, pad.pressed, motion.items)
        .map_err(|UnknownPose(pose)| {
            Fault::IntroRoom(rooms::Fault::Samus(super::super::Fault::Pose(pose)))
        })?;
    let input = owners.cannon.inputs(
        &actor,
        RecordedFire::of(pad, previous, control.weapons),
        &content.missiles,
    )?;
    let spaced = intro_missiles::SpacedRelease::begin(&actor.shots);
    let item_controls =
        actor.recorded_item_controls(control.item_controls, owners.stock_at_start(motion.items));
    actor.samus.appearance = actor.samus.appearance.after_item_controls(item_controls);
    let stock = &mut owners.entry.supplies.ammunition[Ammo::Missiles];
    let prepared = input.continue_release(spaced, (&actor, *stock), &content.missiles)?;
    owners.cannon.publish(&mut actor, stock, prepared)?;
    actor.carry.demo = pad;
    Ok(actor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intent::SpriteDraw;
    use actors::clock::Participation;
    use scenes::discovery::scene::{SoundOffer, SoundRef};
    use types::QueueAllowance;

    #[derive(serde::Serialize)]
    enum PriorDrawGroup {
        Encounter(SpriteDraw),
        Room,
    }

    #[derive(serde::Serialize)]
    struct PriorPublication {
        room: Participation,
        sounds: Vec<SoundOffer>,
        reply: discovery::DiscoveryReply,
        groups: Option<Vec<PriorDrawGroup>>,
    }

    #[derive(serde::Serialize)]
    struct PriorRoom {
        playback: Playback,
        encounter: discovery::DiscoveryState,
        publication: Option<PriorPublication>,
    }

    #[test]
    fn saved_rooms_accept_a_legacy_picture_without_retaining_it() {
        let mut draw = SpriteDraw::default();
        draw.lone(
            Pair { x: -1, y: 12 },
            data::spritemap::SpriteAttributes {
                tile: 17,
                palette: 7,
                priority: 2,
                flip: types::Flip::Down,
            },
        );
        let prior = PriorRoom {
            playback: Playback::OFF,
            encounter: discovery::DiscoveryState::dormant(),
            publication: Some(PriorPublication {
                room: Participation::Ran,
                sounds: vec![SoundOffer {
                    sound: SoundRef(3),
                    allowance: QueueAllowance(2),
                }],
                reply: discovery::DiscoveryReply::Playing,
                groups: Some(vec![PriorDrawGroup::Encounter(draw), PriorDrawGroup::Room]),
            }),
        };
        let saved = canonical::try_to_bytes(&prior).unwrap();
        let mut restored: DiscoveryRoom = canonical::from_bytes(&saved).unwrap();
        assert!(restored.take_publication().is_none());
        let written = canonical::try_to_bytes(&restored).unwrap();
        let decoded: SavedDiscoveryRoom = canonical::from_bytes(&written).unwrap();
        assert_eq!(decoded.playback, prior.playback);
        assert_eq!(decoded.encounter, prior.encounter);
        assert!(decoded.publication.is_none());
        let recovered: DiscoveryRoom = canonical::from_bytes(&written).unwrap();
        assert_eq!(recovered, restored);
    }
}
