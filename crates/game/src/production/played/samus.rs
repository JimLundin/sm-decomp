use super::station::Contact;
use super::{Content, Fault, Rules};
use crate::production::connected::inputs::Inputs;
use crate::production::world;
use core::num::Wrapping;
use player::movement::{JumpButton, Outcome};
use player::pose::Pose;
use player::{PlayerFrame, PlayerReport, Unplayed};
use types::{Parts, Px};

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

    fn cannon_heading(&self, pose: Pose) -> Option<player::pose::FiringDirection> {
        Self::cannon_heading(self, pose)
    }
}

pub(in crate::production) const fn frame_inputs(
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

impl super::State {
    pub(super) fn her_frame(
        &self,
        inputs: &Inputs,
        content: &Content,
        rules: &Rules,
        blocking: &[types::Hitbox],
        (hit, energy): (Option<Contact>, types::WholeEnergy),
    ) -> Result<PlayerReport, Fault> {
        let room = &self.passage.room;
        let terrain = world::room(&room.blocks.cells, &room.content, &room.enemies);
        let world = super::ceres_doors::WithDoors::new(terrain, blocking);
        self.samus
            .frame(
                &PlayerFrame {
                    view_left: self.camera.position().x.pixel(),
                    ..frame_inputs(inputs, hit.map(Contact::push), energy)
                },
                &world,
                self::content(content, rules),
            )
            .map_err(unplayed)
    }
}

pub fn step_getaway(
    state: &mut player::State,
    inputs: &Inputs,
    getaway: GetawayInputs,
    doors: &[actors::ceres::CeresDoor],
    content: TurnContent<'_>,
) -> Result<Outcome, Fault> {
    let blocking = actors::ceres::StationActors {
        head: None,
        rest: doors
            .iter()
            .copied()
            .map(actors::ceres::RoomActor::Door)
            .collect(),
    }
    .blocking();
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
) -> Result<Option<crate::state::video::SamusTileUploads>, Fault> {
    content
        .samus_body_art
        .as_ref()
        .filter(|_| her.outcome.is_some())
        .map(|art| art.uploads(her.figure, her.appearance.animation.playhead.step))
        .transpose()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod getaway_tests;
