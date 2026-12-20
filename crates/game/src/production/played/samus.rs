use super::station::Contact;
use super::{Content, Fault, Rules};
use crate::production::played::Inputs;
use crate::production::world;
use crate::state::video::SamusTileUploads;
use core::num::Wrapping;
use player::movement::{JumpButton, Outcome};
use player::pose::Pose;
use player::{PlayerFrame, PlayerReport, Unplayed};
use types::{Parts, Position, Px};

pub type TurnContent<'a> =
    player::PlayerContent<'a, super::MovementContent, super::AppearanceContent>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayPass;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayInputs {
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
        sounds_waiting: inputs.sounds_waiting,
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

pub(super) const fn content<'a>(content: &'a Content, rules: &'a Rules) -> TurnContent<'a> {
    TurnContent {
        movement: &content.movement,
        appearance: &content.appearance,
        movement_rules: &rules.movement,
        appearance_rules: &rules.appearance,
    }
}

pub(super) const fn unplayed(unplayed: Unplayed<tilemap::MotionRefusal>) -> Fault {
    match unplayed {
        Unplayed::Clip(figure) => Fault::Clip(figure),
        Unplayed::Pose(pose) => Fault::Pose(pose),
        Unplayed::Body(pose) => Fault::Body(pose),
        Unplayed::Refused(refused) => Fault::Refused(refused),
    }
}

pub(super) struct RoomTurn {
    pub(super) report: PlayerReport,
    pub(super) early_map_position: Position,
    pub(super) camera: Option<camera::Samus>,
}

pub(super) struct MovingPlayer<'a> {
    pub(super) state: &'a super::State,
    pub(super) inputs: &'a Inputs,
    pub(super) content: &'a super::Content,
    pub(super) rules: &'a super::Rules,
}

impl play::EncounteredPlayerTurn for MovingPlayer<'_> {
    type Candidate = RoomTurn;
    type Refusal = Fault;

    fn turn(self, encounter: &play::PopulationEncounter) -> Result<RoomTurn, Fault> {
        let energy = self.state.energy_the_hit_leaves(encounter.hit);
        self.state.her_frame(
            (self.inputs, &encounter.blocking.0),
            content(self.content, self.rules),
            (encounter.hit, energy),
        )
    }
}

impl RoomTurn {
    pub(super) const fn held(player: &player::State) -> Self {
        let report = player.held();
        Self {
            early_map_position: report.samus.position,
            report,
            camera: None,
        }
    }

    fn running(turn: play::Running) -> Result<Self, Fault> {
        let early_map_position = turn.mini_map().ok_or(Fault::Hud)?;
        let completed = turn.camera();
        let camera =
            super::super::camera_semantic::subject(&completed.samus, completed.outcome.as_ref());
        Ok(Self {
            report: turn.into_candidate(),
            early_map_position,
            camera: Some(camera),
        })
    }
}

impl super::State {
    pub(super) fn her_frame(
        &self,
        (inputs, blocking): (&Inputs, &[types::Hitbox]),
        content: TurnContent<'_>,
        (hit, energy): (Option<Contact>, types::WholeEnergy),
    ) -> Result<RoomTurn, Fault> {
        let room = &self.passage.room;
        let terrain = world::room(&room.blocks.cells, &room.content, &room.enemies);
        let world = super::ceres_doors::WithDoors::new(terrain, blocking);
        let player = play::Player {
            state: &self.samus,
            world: &world,
            content,
        };
        play::RunningFrame {
            player,
            map: play::EarlyMiniMap::Present,
        }
        .run(&PlayerFrame {
            view_left: self.camera.position().x.pixel(),
            ..frame_inputs(inputs, hit.map(|contact| contact.hit), energy)
        })
        .map_err(unplayed)
        .and_then(RoomTurn::running)
    }
}

pub fn step_getaway(
    state: &mut player::State,
    (inputs, getaway): (&Inputs, GetawayInputs),
    (doors, rules, program): (
        &[actors::door::CeresDoor],
        &actors::population::rules::Rules,
        &actors::door::DoorProgram,
    ),
    content: TurnContent<'_>,
) -> Result<Outcome, Fault> {
    let blocking = actors::population::roster::blocking(doors, rules, program);
    let geometry = &inputs.geometry;
    let world = super::ceres_doors::WithDoors::new(geometry.room(), &blocking);
    let her = state
        .frame(
            &PlayerFrame {
                view_left: getaway.view_left,
                getaway_slowdown: getaway.slowdown,
                getaway_carry: getaway.carry,
                ..frame_inputs(inputs, None, inputs.energy)
            },
            &world,
            content,
        )
        .map_err(unplayed)?;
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
    let (Some(_), Some(_)) = (&content.samus_uploads, &her.outcome) else {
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

#[cfg(test)]
mod tests;

#[cfg(test)]
mod getaway_tests;
