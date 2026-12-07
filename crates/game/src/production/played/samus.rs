use super::station::Contact;
use super::{Content, Fault, Rules};
use crate::production::animation;
use crate::production::connected::inputs::Inputs;
use crate::production::world::Refusal;
use core::num::Wrapping;
use player::appearance::{Ahead, DashReport, Figure, MissingClip, MoveEvent};
use player::movement::{
    Dashing, DrawnJumpHistory, JumpButton, JumpHeld, StandingAnimation, Unmoved, WallTest,
};
use serde::{Deserialize, Serialize};
use types::{Parts, Pose, Px, Set};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub movement: player::movement::Samus,
    pub appearance: player::appearance::AppearanceState,
    pub figure: player::appearance::Figure,
    pub last_draw_jump: player::movement::JumpButton,
    pub travelled: player::movement::TravelledDistances,
}

impl State {
    pub(super) const fn held(&self) -> Her {
        Her {
            samus: self.movement,
            outcome: None,
            push_at_draw: player::appearance::PushTime(self.movement.knockback.time_left.frames()),
            appearance: self.appearance,
            figure: self.figure,
            colours: None,
            sounds: Vec::new(),
        }
    }

    pub(super) const fn played(
        &mut self,
        samus: player::movement::Samus,
        her: &Her,
        jump: JumpButton,
    ) {
        self.movement = samus;
        self.appearance = her.appearance;
        self.figure = her.figure;
        if let Some(outcome) = &her.outcome {
            self.last_draw_jump = jump;
            self.travelled.travels = outcome.travelled;
        }
    }
}

pub(super) const fn jump_button(held: types::Buttons) -> JumpButton {
    if held.any(types::button::JUMP) {
        JumpButton::Held
    } else {
        JumpButton::Up
    }
}

#[derive(Clone, Copy)]
pub(super) struct TurnInputs {
    pub held: types::Buttons,
    pub pressed: types::Buttons,
    pub items: Set<types::Item>,
    pub parity: types::Parity,
    pub liquid: player::appearance::Liquid,
    pub sounds_waiting: player::appearance::SoundsWaiting,
    pub activities: Set<player::appearance::Activity>,
    pub charge: player::appearance::Charge,
    pub hurt: player::appearance::PulseObservations,
    pub item_controls: player::appearance::ItemControls,
    pub view_left: Px,
    pub getaway_slowdown: player::movement::Slowdown,
    pub getaway_carry: types::Fixed,
}

impl From<&Inputs> for TurnInputs {
    fn from(inputs: &Inputs) -> Self {
        Self {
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
            item_controls: player::appearance::ItemControls::Skipped,
            view_left: Wrapping(0),
            getaway_slowdown: player::movement::Slowdown::NONE,
            getaway_carry: types::ZERO,
        }
    }
}

#[derive(Clone, Copy)]
pub struct TurnContent<'a> {
    pub movement: &'a super::MovementContent,
    pub appearance: &'a super::AppearanceContent,
    pub movement_rules: &'a player::movement::Rules,
    pub appearance_rules: &'a player::appearance::Rules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayPass;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayInputs {
    pub view_left: Px,
    pub pass: Option<GetawayPass>,
    pub slowdown: player::movement::Slowdown,
    pub carry: types::Fixed,
}

pub(in crate::production) fn passage_jump_draw(
    held: &mut JumpHeld,
    last_draw: &mut JumpButton,
    jump: JumpButton,
) {
    let mut history = DrawnJumpHistory {
        jump_held: *held,
        last_draw: *last_draw,
    };
    history.draw(jump);
    *held = history.jump_held;
    *last_draw = history.last_draw;
}

impl super::State {
    pub(super) fn her_frame<T>(
        &self,
        inputs: &Inputs,
        content: &Content,
        rules: &Rules,
        blocking: &[types::Hitbox],
        between: impl FnOnce(types::Position) -> Result<Between<T>, Fault>,
    ) -> Result<(Her, T), Fault> {
        let world = super::ceres_doors::WithDoors::new(&self.passage.room.geometry, blocking);
        self.samus.turn(
            TurnInputs {
                view_left: self.camera.position().x.pixel(),
                ..inputs.into()
            },
            &world,
            TurnContent {
                movement: &content.movement,
                appearance: &content.appearance,
                movement_rules: &rules.movement,
                appearance_rules: &rules.appearance,
            },
            between,
        )
    }
}

impl State {
    pub fn step_getaway(
        &mut self,
        inputs: &Inputs,
        getaway: GetawayInputs,
        doors: &[boss_ceres_ridley::CeresDoor],
        content: TurnContent<'_>,
    ) -> Result<player::movement::Outcome, Fault> {
        let blocking = super::ceres_doors::blocking(doors, &boss_ceres_ridley::Rules::default());
        let world = super::ceres_doors::WithDoors::new(&inputs.geometry, &blocking);
        let (her, ()) = self.turn(
            TurnInputs {
                view_left: getaway.view_left,
                getaway_slowdown: getaway.slowdown,
                getaway_carry: getaway.carry,
                ..inputs.into()
            },
            &world,
            content,
            |_| {
                Ok(Between {
                    played: (),
                    hit: None,
                    energy: inputs.energy,
                })
            },
        )?;
        let mut moved = her.samus;
        if getaway.pass.is_some() {
            moved.request_getaway();
        }
        let outcome = her.outcome.clone().ok_or(Fault::Geometry)?;
        self.played(moved, &her, jump_button(inputs.held));
        Ok(outcome)
    }

    pub(super) fn turn<T>(
        &self,
        inputs: TurnInputs,
        world: &impl types::World<Reason = Refusal>,
        content: TurnContent<'_>,
        between: impl FnOnce(types::Position) -> Result<Between<T>, Fault>,
    ) -> Result<(Her, T), Fault> {
        let start = self.figure;
        let (samus, outcome, between) = self.movement(inputs, world, &content, between)?;
        let push_at_draw = player::appearance::PushTime(self.movement.knockback.time_left.frames())
            .at_the_draw(
                between
                    .hit
                    .and_then(|hit| core::num::NonZeroU8::new(hit.push().push.frames())),
            );
        let after = Figure {
            pose: samus.pose,
            sprite: outcome.sprite,
        };
        let mut appearance = self.appearance;
        let seen = turn_animation_inputs(start, after, &outcome, inputs, between.energy);

        let mut frame = animation::frame_of_play(seen, Some(inputs.hurt));
        frame.item_controls = inputs.item_controls;
        let shown = animation::play(
            &mut appearance,
            content.appearance,
            content.appearance_rules,
            &frame,
        )
        .map_err(|fault| match fault {
            animation::ClipFault::Missing(figure) | animation::ClipFault::Conflicting(figure) => {
                Fault::Clip(figure)
            }
        })?;
        Ok((
            Her {
                samus,
                outcome: Some(outcome),
                push_at_draw,
                appearance,
                figure: after,
                colours: shown.her_colours,
                sounds: shown.sounds,
            },
            between.played,
        ))
    }

    fn movement<T>(
        &self,
        inputs: TurnInputs,
        world: &impl types::World<Reason = Refusal>,
        content: &TurnContent<'_>,
        between: impl FnOnce(types::Position) -> Result<Between<T>, Fault>,
    ) -> Result<
        (
            player::movement::Samus,
            player::movement::Outcome,
            Between<T>,
        ),
        Fault,
    > {
        let start = self.figure;
        let ahead = Ahead::of(&self.appearance, start, content.appearance)
            .map_err(|MissingClip(figure)| Fault::Clip(figure))?;
        let mut samus = self.movement;
        let mut missing_body = None;
        let mut body = |pose: Pose| {
            content.movement.radius(pose).unwrap_or_else(|| {
                missing_body = Some(pose);
                types::Pair {
                    x: Wrapping(0),
                    y: Wrapping(0),
                }
            })
        };
        let heading = |pose| content.movement.cannon_heading(pose);
        let frame = player::movement::Frame {
            sprite_before_movement: start.sprite,
            cinematic_active: inputs.activities[player::appearance::Activity::Cinematic],
            pad: inputs.held,
            pressed: inputs.pressed,
            items: inputs.items,
            spin_turned_far: ahead.turned_far,
            elevator_moving: false,
            parity: inputs.parity,
            animation_ends: ahead.end,
            view_left: inputs.view_left,
            getaway_slowdown: inputs.getaway_slowdown,
            getaway_carry: inputs.getaway_carry,
            cannon_heading: &heading,
        };
        let moves = samus
            .moves(&frame, &mut body, world, content.movement_rules)
            .map_err(|unmoved| match unmoved {
                Unmoved::UnknownPose(player::movement::UnknownPose(pose)) => Fault::Pose(pose),
                Unmoved::Refused(refused) => Fault::Refused(refused),
            })?;
        let between = between(moves.position_after_moves())?;
        let outcome = samus
            .react_after_draw(moves, between.hit.map(Contact::push), self.last_draw_jump)
            .map_err(Fault::Refused)?;
        if let Some(pose) = outcome.pose_change
            && samus.getaway != player::movement::Getaway::Idle
            && content.movement.radius(pose).is_none()
        {
            return Err(Fault::Body(pose));
        }
        missing_body.map_or(Ok((samus, outcome, between)), |pose| Err(Fault::Body(pose)))
    }
}

pub(super) struct Between<T> {
    pub(super) played: T,
    pub(super) hit: Option<Contact>,
    pub(super) energy: types::WholeEnergy,
}

pub(super) struct Her {
    pub(super) samus: player::movement::Samus,
    pub(super) outcome: Option<player::movement::Outcome>,
    pub(super) push_at_draw: player::appearance::PushTime,
    appearance: player::appearance::AppearanceState,
    figure: Figure,
    pub(super) colours: Option<render::RowColours>,
    pub(super) sounds: Vec<player::appearance::SoundOffer>,
}

impl Her {
    pub(super) fn draw_wall_jump_dust(
        &mut self,
        drawing: player::appearance::DustDrawing,
    ) -> player::appearance::DustPlacement {
        self.appearance.draw_wall_jump_dust(drawing)
    }

    pub(super) fn reach_elevator(
        &mut self,
        samus: &mut player::movement::Samus,
        reach: player::appearance::ElevatorReach,
        appearance: &super::AppearanceContent,
    ) -> Result<(), Fault> {
        self.figure = self
            .appearance
            .reach_elevator(Some(reach), self.figure, appearance)
            .map_err(|MissingClip(figure)| Fault::Clip(figure))?;
        samus.pose = self.figure.pose;
        Ok(())
    }

    pub(super) fn body_drawing(
        &self,
        camera: types::Position,
        rotating: Option<player::appearance::RotatingView>,
    ) -> player::appearance::BodyDrawing {
        let pixels = |at: types::Position| types::Pair {
            x: at.x.pixel(),
            y: at.y.pixel(),
        };
        player::appearance::BodyDrawing {
            look: player::appearance::BodyLook {
                figure: self.figure,
                step: self.appearance.animation.playhead.step,
            },
            centre: pixels(self.samus.position),
            layer_origin: pixels(camera),
            rotating,
        }
    }

    pub(super) fn tiles(
        &self,
        content: &super::Content,
    ) -> Result<Option<crate::state::video::SamusTileUploads>, Fault> {
        content
            .samus_body_art
            .as_ref()
            .filter(|_| self.outcome.is_some())
            .map(|art| art.uploads(self.figure, self.appearance.animation.playhead.step))
            .transpose()
    }

    pub(super) fn after_moves(&self) -> types::Position {
        self.outcome
            .as_ref()
            .map_or(self.samus.position, |outcome| outcome.position_after_moves)
    }
}

pub(in crate::production) fn animation_inputs(
    start: Figure,
    after: Figure,
    outcome: &player::movement::Outcome,
    inputs: &Inputs,
    energy: types::WholeEnergy,
) -> player::appearance::Inputs {
    turn_animation_inputs(start, after, outcome, inputs.into(), energy)
}

fn turn_animation_inputs(
    start: Figure,
    after: Figure,
    outcome: &player::movement::Outcome,
    inputs: TurnInputs,
    energy: types::WholeEnergy,
) -> player::appearance::Inputs {
    let mut moves = Set::default();
    moves[MoveEvent::StandingRestart] = outcome.standing_animation == StandingAnimation::Restarts;
    moves[MoveEvent::WallJumpReadied] = outcome.wall_test == WallTest::Readied;
    moves[MoveEvent::HandedOver] = outcome.handed_over;
    moves[MoveEvent::PushStarted] = outcome.push_started;
    moves[MoveEvent::ForcedRecoil] =
        outcome.deferred_motion == player::movement::DeferredMotion::Clear;
    player::appearance::Inputs {
        figure: start,
        figure_after: after,
        moves,
        dash: DashReport {
            dashing_after_moves: outcome.dashing_after_moves == Dashing::On,
            began: outcome.dash_began,
            lost: outcome.dash_lost,
        }
        .dash(),
        run_held: inputs.held.any(types::button::RUN),
        heading_down: outcome.heading_down,
        vertical_speed: outcome.vertical_speed_after_moves,
        energy,
        items: inputs.items,
        liquid: inputs.liquid,
        sounds_waiting: inputs.sounds_waiting,
        activities: inputs.activities,
        shoot_held: inputs.held.any(types::button::SHOOT),
        charge: inputs.charge,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod getaway_tests;
