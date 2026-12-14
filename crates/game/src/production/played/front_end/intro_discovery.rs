use super::super::{discovery, intro::Fault, intro_missiles, intro_rooms as rooms};
use super::{ActorsContent, intro_actor::TurnOwners};
use crate::production::playback::{self, Playback};
use player::movement::{Choice, Moment, UnknownPose};
use scenes::intro::DiscoveryReply;
use types::playback::{PadAction, ScenePhase};
use types::supplies::Ammo;
use types::{Item, Pair, Parity, Parts, Set};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryRoom {
    playback: Playback,
    encounter: discovery::DiscoveryState,
    pub publication: Option<discovery::Publication>,
    pending_pose: Option<Choice>,
}

pub(super) struct DiscoveryTurn {
    pub(super) reply: DiscoveryReply,
    pub(super) sounds: Vec<super::Sound>,
}

pub(super) struct Frame {
    pub(super) dissolve: u16,
    pub(super) closes: bool,
    pub(super) parity: Parity,
}

impl DiscoveryRoom {
    pub(super) fn start(room: &mut rooms::State, content: &ActorsContent) -> Result<Self, Fault> {
        let art = content.discovery.as_ref().ok_or(Fault::DiscoveryRoom)?;
        room.start(
            rooms::Start::Discovery,
            &content.room.rooms,
            &content.room.appearance,
        )
        .map_err(Fault::IntroRoom)?;
        let mut playback = Playback::new(content.pad.clone());
        if playback.start(playback::SceneStart::Discovery)
            != Some(playback::Handoff::StartDiscovery)
        {
            return Err(Fault::IntroControls);
        }
        let mut encounter = discovery::DiscoveryState::dormant();
        let publication = art.turn(
            &mut encounter,
            discovery::CutEnd::Unfinished,
            Some(discovery::DiscoveryRequest::StartDiscovery),
            || Err(Fault::IntroRoomTurn),
        )?;
        Ok(Self {
            playback,
            encounter,
            publication: Some(publication),
            pending_pose: None,
        })
    }

    #[must_use]
    pub const fn encounter(&self) -> &discovery::DiscoveryState {
        &self.encounter
    }

    #[must_use]
    pub const fn pending_pose(&self) -> Option<&Choice> {
        self.pending_pose.as_ref()
    }

    pub(super) fn turn(
        &mut self,
        room: &mut rooms::State,
        owners: &mut TurnOwners<'_>,
        Frame {
            dissolve,
            closes,
            parity,
        }: Frame,
        motion: &rooms::Motion<'_>,
        content: &ActorsContent,
    ) -> Result<DiscoveryTurn, Fault> {
        let art = content.discovery.as_ref().ok_or(Fault::DiscoveryRoom)?;
        let request = if closes {
            Some(discovery::DiscoveryRequest::FinishDiscovery)
        } else {
            None
        };
        let mut sounds = Vec::new();
        let publication = art.turn(
            &mut self.encounter,
            discovery::CutEnd::Finished,
            request,
            || {
                let phase = self.playback.phase();
                let turn = self.playback.turn(
                    playback::WholeX(room.actor.samus.movement.position.x.pixel().0),
                    playback::CrossfadeCount(dissolve),
                );
                let sample = turn.pad.ok_or(Fault::IntroControls)?;
                let pad = rooms::DemoPad {
                    held: playback::buttons(sample.current.held),
                    pressed: playback::buttons(sample.current.pressed),
                };
                let previous_new_press = sample.previous.pressed[PadAction::Fire];
                match (turn.authority, turn.handoff, closes) {
                    (playback::Authority::Releasing, Some(playback::Handoff::Release), true) => {
                        let (actor, proposal) = release(
                            &room.actor,
                            owners,
                            phase,
                            pad,
                            previous_new_press,
                            motion,
                            content,
                        )?;
                        room.actor = actor;
                        self.pending_pose = proposal;
                    }
                    (playback::Authority::Controlled, None, _) => {
                        let control = room
                            .actor
                            .enter_turn(phase, motion.movement)
                            .map_err(Fault::IntroRoom)?;
                        let item_controls = room.actor.recorded_item_controls(
                            control.item_controls,
                            owners.stock_at_start(motion.items),
                        );
                        let (input, eligible) = owners.cannon.inputs(
                            &room.actor,
                            pad,
                            previous_new_press,
                            control.weapons,
                            &content.missiles,
                        )?;
                        owners.cannon.update(
                            &mut room.actor,
                            &mut owners.entry.supplies.ammunition[Ammo::Missiles],
                            &input,
                            eligible,
                            &content.missiles,
                        )?;
                        let turn = room
                            .actor_turn(pad, parity, &content.room.rooms, motion, item_controls)
                            .map_err(Fault::IntroRoom)?;
                        if let Some(outcome) = &turn.movement {
                            owners.cannon.moved(outcome);
                        }
                        sounds = turn.sounds;
                    }
                    _ => return Err(Fault::IntroControls),
                }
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

fn release(
    before: &rooms::Actor,
    owners: &mut TurnOwners<'_>,
    phase: ScenePhase,
    pad: rooms::DemoPad,
    previous_new_press: bool,
    motion: &rooms::Motion<'_>,
    content: &ActorsContent,
) -> Result<(rooms::Actor, Option<Choice>), Fault> {
    let mut actor = before.clone();
    let control = actor
        .enter_turn(phase, motion.movement)
        .map_err(Fault::IntroRoom)?;
    let proposal = ordinary_proposal(&actor.samus.movement, pad, motion.items)?;
    let (input, eligible) = owners.cannon.inputs(
        &actor,
        pad,
        previous_new_press,
        control.weapons,
        &content.missiles,
    )?;
    let spaced = intro_missiles::SpacedRelease::begin(&actor.shots);
    let item_controls =
        actor.recorded_item_controls(control.item_controls, owners.stock_at_start(motion.items));
    actor.samus.appearance = actor.samus.appearance.after_item_controls(item_controls);
    owners.cannon.continue_release(
        &mut actor,
        &mut owners.entry.supplies.ammunition[Ammo::Missiles],
        &input,
        eligible,
        &content.missiles,
        spaced,
    )?;
    actor.carry.demo = pad;
    Ok((actor, proposal))
}

fn ordinary_proposal(
    movement: &player::movement::Samus,
    pad: rooms::DemoPad,
    items: Set<Item>,
) -> Result<Option<Choice>, Fault> {
    Moment {
        pad: pad.held,
        pressed: pad.pressed,
        items,
        speed: movement.run.speed,
        airborne: !movement.vertical.on_ground(),
        animation_ends: None,
        met: None,
    }
    .ordinary_proposal(movement.pose)
    .map_err(|UnknownPose(pose)| {
        Fault::IntroRoom(rooms::Fault::Samus(super::super::Fault::Pose(pose)))
    })
}
