use super::{Content, Fault, Rules};
use crate::production::played::Inputs;
use crate::production::world;
use crate::production::{AppearanceContent, MovementContent};
use crate::state::video::SamusTileUploads;
use core::num::Wrapping;
use player::movement::{JumpButton, Outcome};
use player::pose::Pose;
use player::{PlayerContent, PlayerFrame, PlayerReport};
use types::{Parts, Position, Px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetawayPass {
    Due,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayInputs {
    pub energy: types::WholeEnergy,
    pub waiting: sound::SoundsWaiting,
    pub view_left: Px,
    pub pass: Option<GetawayPass>,
    pub slowdown: player::movement::GetawaySlowdown,
    pub carry: types::Fixed,
}

impl player::HerPoses for super::MovementContent {
    fn radius(&self, pose: Pose) -> Option<types::Radius> {
        Self::radius(self, pose)
    }

    fn cannon_heading(&self, pose: Pose) -> Option<types::weapons::FiringDirection> {
        Self::cannon_heading(self, pose)
    }
}

#[must_use]
pub const fn frame_inputs(
    inputs: &Inputs,
    hit: Option<types::Hit>,
    energy: types::WholeEnergy,
) -> PlayerFrame {
    PlayerFrame {
        held: inputs.held,
        pressed: inputs.pressed,
        items: inputs.items,
        parity: inputs.parity,
        liquid: inputs.liquid,
        activities: inputs.activities,
        charge: inputs.charge,
        hurt: player::appearance::PulseObservations {
            suit: player::appearance::Reading::Read(inputs.suit),
            grapple: player::appearance::Reading::Read(inputs.grapple),
        },
        item_controls: types::item_controls::ItemControlOutcome::Skipped,
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: types::ZERO,
        hit,
        energy,
    }
}

pub(super) const fn content<'a>(
    content: &'a Content,
    rules: &'a Rules,
) -> PlayerContent<'a, MovementContent, AppearanceContent> {
    PlayerContent {
        movement: &content.movement,
        appearance: &content.appearance,
        movement_rules: &rules.movement,
        appearance_rules: &rules.appearance,
    }
}

pub(super) struct RoomTurn {
    pub(super) report: PlayerReport,
    pub(super) early_map_position: Position,
}

pub(super) struct MovingPlayer<'a> {
    pub(super) state: &'a super::State,
    pub(super) inputs: &'a Inputs,
    pub(super) content: &'a super::Content,
    pub(super) rules: &'a super::Rules,
}

impl From<play::RunningRefusal<Self, Self>> for Fault {
    fn from(refusal: play::RunningRefusal<Self, Self>) -> Self {
        match refusal {
            play::RunningRefusal::Sound(fault) => Self::Sound(fault),
            play::RunningRefusal::Population(fault) | play::RunningRefusal::Player(fault) => fault,
        }
    }
}

impl play::EncounteredPlayerTurn for MovingPlayer<'_> {
    type Candidate = RoomTurn;
    type Refusal = Fault;

    fn turn(
        self,
        encounter: &play::PopulationEncounter,
        sound: &mut sound::EffectBatch,
    ) -> Result<RoomTurn, Fault> {
        let energy = self.state.energy_after_hit(encounter.hit);
        let play::FrameStartBlocking(blocking) = &encounter.blocking;
        self.her_frame(
            blocking,
            sound,
            HerContact {
                hit: encounter.hit,
                energy,
            },
        )
    }
}

impl RoomTurn {
    pub(super) fn from_admission(
        moved: Option<Self>,
        player: player::State,
        admission: play::RoomPlayerAdmission,
        timing: super::passage::Timing,
    ) -> Self {
        if let Some(turn) = moved {
            return turn;
        }
        let mut held = player;
        let drawing = timing
            .ordinary_route()
            .ordinary_draw(|| prepared_held_drawing(admission, &mut held))
            .flatten();
        let drawn = held.held();
        let offers = drawn.sound_offers;
        let report = PlayerReport {
            sound_offers: player::PlayerSoundOffers { drawing, ..offers },
            ..drawn
        };
        Self {
            early_map_position: report.samus.position,
            report,
        }
    }

    fn running(turn: play::Running) -> Result<Self, Fault> {
        let early_map_position = turn.mini_map().ok_or(Fault::Hud)?;
        Ok(Self {
            report: turn.into_candidate(),
            early_map_position,
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct HerContact {
    hit: Option<play::PopulationHit>,
    energy: types::WholeEnergy,
}

impl MovingPlayer<'_> {
    fn her_frame(
        &self,
        blocking: &[types::Hitbox],
        sound: &mut sound::EffectBatch,
        HerContact { hit, energy }: HerContact,
    ) -> Result<RoomTurn, Fault> {
        play::admit_scroll_player(&self.state.samus, &self.inputs.items)
            .map_err(Fault::ScrollPlayer)?;
        let room = &self.state.passage.room;
        let terrain = tilemap::RoomWorld {
            cells: &room.blocks.cells,
            content: &room.content,
            enemies: &room.enemies,
        };
        let world = super::ceres_doors::WithDoors::new(terrain, blocking);
        let player = play::Player {
            state: &self.state.samus,
            world: &world,
            content: content(self.content, self.rules),
        };
        play::RunningFrame {
            player,
            map: play::EarlyMiniMap::Present,
        }
        .run(
            &PlayerFrame {
                view_left: self.state.camera.position().x.pixel(),
                ..frame_inputs(self.inputs, hit.map(|contact| contact.hit), energy)
            },
            player::appearance::BoostSound::Live(sound),
        )
        .map_err(Fault::Player)
        .and_then(RoomTurn::running)
    }
}

#[derive(Clone, Copy)]
pub struct GetawayTurn<'a> {
    pub inputs: &'a Inputs,
    pub getaway: GetawayInputs,
    pub geometry: &'a world::MovementWorld,
}

pub fn step_getaway(
    state: &mut player::State,
    turn: GetawayTurn<'_>,
    blocking: &[types::Hitbox],
    content: PlayerContent<'_, MovementContent, AppearanceContent>,
) -> Result<Outcome, Fault> {
    let GetawayTurn {
        inputs,
        getaway,
        geometry,
    } = turn;
    let world = super::ceres_doors::WithDoors::new(geometry.room(), blocking);
    let her = state
        .frame(
            player::FrameTurn {
                inputs: &PlayerFrame {
                    view_left: getaway.view_left,
                    getaway_slowdown: getaway.slowdown,
                    getaway_carry: getaway.carry,
                    ..frame_inputs(inputs, None, getaway.energy)
                },
                sound: player::appearance::BoostSound::Observed(getaway.waiting),
            },
            &world.movement(),
            content,
        )
        .map_err(Fault::Player)?;
    let mut moved = her.samus;
    if getaway.pass.is_some() {
        moved.request_getaway();
    }
    let outcome = her.outcome.clone().ok_or(Fault::Geometry)?;
    state.played(moved, &her, JumpButton::of(inputs.held));
    Ok(outcome)
}

pub(super) fn tiles(
    her: &PlayerReport,
    content: &super::Content,
) -> Result<Option<SamusTileUploads>, Fault> {
    let Some(_) = &content.samus_uploads else {
        return Ok(None);
    };
    let Some(_) = &her.outcome else {
        return Ok(None);
    };
    let look = her.body_look();
    let tiles = look
        .frame(content)
        .and_then(|frame| frame.tiles)
        .ok_or(Fault::SamusTiles(look.figure))?;
    Ok(Some(SamusTileUploads {
        top: Some(tiles.top),
        bottom: tiles.bottom,
    }))
}

const fn prepared_held_drawing(
    admission: play::RoomPlayerAdmission,
    held: &mut player::State,
) -> Option<sound::EffectOffer> {
    admission.prepare_held(held);
    admission.held_drawing(held)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod getaway_tests;
