use crate::appearance::{
    Activity, Appearance, AppearanceContent, AppearanceFrame, AppearanceMoves, AppearanceRefusal,
    AppearanceRules, BodyLook, BoostSound, Charge, DustDrawing, DustPlacement, ElevatorReach,
    Figure, GraphicalContact, Inputs, Liquid, MissingClip, PlayerSoundOffers, PulseObservations,
    RotatingView,
};
use crate::equipment::Equipment;
use crate::movement::{
    Getaway, GetawaySlowdown, JumpButton, MovementFrame, MovementRules, Outcome, Refused, Samus,
    TravelledDistances, UnknownPose, Unmoved,
};
use crate::pose::{Pose, Sprite};
use core::num::Wrapping;
use render::RowColours;
use serde::{Deserialize, Serialize};
use sound::{EffectBatch, EffectOffer, EffectRefusal, SoundsWaiting};
use types::item_controls::ItemControlOutcome;
use types::weapons::FiringDirection;
use types::{
    Buttons, Facing, Fixed, Hit, Pair, Parity, Parts, Position, PushFrames, Px, Radius, Set,
    WholeEnergy, World,
};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub movement: Samus,
    pub appearance: Appearance,
    pub figure: Figure,
    pub last_draw_jump: JumpButton,
    pub travelled: TravelledDistances,
}

pub trait HerPoses {
    fn radius(&self, pose: Pose) -> Option<Radius>;
    fn cannon_heading(&self, pose: Pose) -> Option<FiringDirection>;
}

pub struct PlayerContent<'a, P, A> {
    pub movement: &'a P,
    pub appearance: &'a A,
    pub movement_rules: &'a MovementRules,
    pub appearance_rules: &'a AppearanceRules,
}

impl<P, A> Clone for PlayerContent<'_, P, A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P, A> Copy for PlayerContent<'_, P, A> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerFrame {
    pub held: Buttons,
    pub pressed: Buttons,
    pub items: Equipment,
    pub parity: Parity,
    pub liquid: Liquid,
    pub boost_waiting: SoundsWaiting,
    pub activities: Set<Activity>,
    pub charge: Charge,
    pub hurt: PulseObservations,
    pub item_controls: ItemControlOutcome,
    pub view_left: Px,
    pub getaway_slowdown: GetawaySlowdown,
    pub getaway_carry: Fixed,
    pub hit: Option<Hit>,
    pub energy: WholeEnergy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerReport {
    pub samus: Samus,
    pub outcome: Option<Outcome>,
    pub push_at_draw: PushFrames,
    pub appearance: Appearance,
    pub figure: Figure,
    pub colours: Option<RowColours>,
    pub contact: Option<GraphicalContact>,
    pub sound_offers: PlayerSoundOffers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unplayed<R> {
    Clip(Figure),
    Sound(EffectRefusal),
    Pose(Pose),
    Body(Pose),
    Refused(Refused<R>),
}

impl<R> From<MissingClip> for Unplayed<R> {
    fn from(MissingClip(figure): MissingClip) -> Self {
        Self::Clip(figure)
    }
}

impl<R> From<AppearanceRefusal> for Unplayed<R> {
    fn from(refused: AppearanceRefusal) -> Self {
        match refused {
            AppearanceRefusal::Clip(clip) => clip.into(),
            AppearanceRefusal::Sound(refusal) => Self::Sound(refusal),
        }
    }
}

impl<R> From<Refused<R>> for Unplayed<R> {
    fn from(refused: Refused<R>) -> Self {
        Self::Refused(refused)
    }
}

impl State {
    #[must_use]
    pub fn appears(place: Position, facing: Facing, energy: WholeEnergy) -> Self {
        let made = Samus::appears(place, facing);
        Self {
            movement: made.samus,
            appearance: Appearance::initialized(energy),
            figure: Figure {
                pose: made.samus.pose,
                sprite: Sprite::Plain,
            },
            last_draw_jump: made.last_draw,
            travelled: made.travelled,
        }
    }

    #[must_use]
    pub const fn held(&self) -> PlayerReport {
        PlayerReport {
            samus: self.movement,
            outcome: None,
            push_at_draw: self.movement.knockback.time_left,
            appearance: self.appearance,
            figure: self.figure,
            colours: None,
            contact: None,
            sound_offers: PlayerSoundOffers::NONE,
        }
    }

    pub const fn played(&mut self, samus: Samus, report: &PlayerReport, jump: JumpButton) {
        self.movement = samus;
        self.appearance = report.appearance;
        self.figure = report.figure;
        if let Some(outcome) = &report.outcome {
            self.last_draw_jump = jump;
            self.travelled.travels = outcome.travelled;
        }
    }

    #[must_use]
    pub const fn drawing_sound(&self) -> Option<EffectOffer> {
        crate::appearance::spin_end(self.appearance.kept_action, self.figure.pose.action)
    }

    pub fn passage_draw(&mut self, jump: JumpButton) {
        let mut history = crate::movement::DrawnJumpHistory {
            jump_held: self.movement.jump_held,
            last_draw: self.last_draw_jump,
        };
        history.draw(jump);
        self.movement.jump_held = history.jump_held;
        self.last_draw_jump = history.last_draw;
    }

    pub fn frame<W: World, P: HerPoses, A: AppearanceContent>(
        &self,
        (inputs, sound): (&PlayerFrame, Option<&mut EffectBatch>),
        world: &W,
        content: PlayerContent<'_, P, A>,
    ) -> Result<PlayerReport, Unplayed<W::Reason>> {
        let start = self.figure;
        let (samus, outcome) = self.moved(inputs, world, &content)?;
        let push_at_draw = crate::appearance::push_at_the_draw(
            self.movement.knockback.time_left,
            inputs.hit.map(|hit| hit.push),
        );
        let after = Figure {
            pose: samus.pose,
            sprite: outcome.sprite,
        };
        let mut frame = AppearanceFrame::of_play(
            appearance_inputs(start, after, &outcome, inputs),
            Some(inputs.hurt),
        );
        frame.item_controls = inputs.item_controls;
        let sound = match (sound, inputs.boost_waiting) {
            (Some(sound), _) => BoostSound::Live(sound),
            (None, waiting) => BoostSound::Observed(waiting),
        };
        let (appearance, shown) = crate::appearance::update(
            self.appearance,
            (&frame, sound),
            content.appearance,
            content.appearance_rules,
        )?;
        Ok(PlayerReport {
            samus,
            outcome: Some(outcome),
            push_at_draw,
            appearance,
            figure: after,
            colours: shown.her_colours,
            contact: shown.contact,
            sound_offers: shown.sounds,
        })
    }

    fn moved<W: World, P: HerPoses, A: AppearanceContent>(
        &self,
        inputs: &PlayerFrame,
        world: &W,
        content: &PlayerContent<'_, P, A>,
    ) -> Result<(Samus, Outcome), Unplayed<W::Reason>> {
        let start = self.figure;
        let ahead = crate::appearance::Ahead::of(&self.appearance, start, content.appearance)?;
        let mut samus = self.movement;
        let mut missing_body = None;
        let mut body = |pose: Pose| body_or_missing(content.movement, pose, &mut missing_body);
        let heading = |pose| content.movement.cannon_heading(pose);
        let frame = MovementFrame {
            sprite_before_movement: start.sprite,
            cinematic: inputs.activities[Activity::Cinematic].into(),
            pad: inputs.held,
            pressed: inputs.pressed,
            items: inputs.items,
            spin_turn: ahead.spin_turn,
            elevator: crate::movement::ElevatorMotion::Held,
            parity: inputs.parity,
            animation_ends: ahead.end,
            view_left: inputs.view_left,
            getaway_slowdown: inputs.getaway_slowdown,
            getaway_carry: inputs.getaway_carry,
            cannon_heading: &heading,
        };
        let moves = samus
            .moves(crate::movement::MovementTurn::new(
                &frame,
                &mut body,
                world,
                content.movement_rules,
            ))
            .map_err(|unmoved| match unmoved {
                Unmoved::UnknownPose(UnknownPose(pose)) => Unplayed::Pose(pose),
                Unmoved::Refused(refused) => Unplayed::Refused(refused),
            })?;
        let outcome = samus.react_after_draw(moves, inputs.hit, self.last_draw_jump)?;
        if let Some(pose) = outcome.pose_change
            && samus.getaway != Getaway::Idle
            && content.movement.radius(pose).is_none()
        {
            return Err(Unplayed::Body(pose));
        }
        if let Some(pose) = missing_body {
            return Err(Unplayed::Body(pose));
        }
        Ok((samus, outcome))
    }
}

fn body_or_missing(poses: &impl HerPoses, pose: Pose, missing: &mut Option<Pose>) -> Radius {
    if let Some(radius) = poses.radius(pose) {
        return radius;
    }
    *missing = Some(pose);
    Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    }
}

#[must_use]
pub fn appearance_inputs(
    start: Figure,
    after: Figure,
    outcome: &Outcome,
    inputs: &PlayerFrame,
) -> Inputs {
    Inputs {
        figure: start,
        figure_after: after,
        moves: outcome.appearance_moves(),
        dash: outcome.dash.dash(),
        run_held: inputs.held.any(types::button::RUN).into(),
        heading_down: outcome.heading_down,
        vertical_speed: outcome.vertical_speed_after_moves,
        energy: inputs.energy,
        items: inputs.items,
        liquid: inputs.liquid,
        activities: inputs.activities,
        shoot_held: inputs.held.any(types::button::SHOOT).into(),
        charge: inputs.charge,
    }
}

impl PlayerReport {
    pub fn draw_wall_jump_dust(&mut self, drawing: DustDrawing) -> DustPlacement {
        self.appearance.draw_wall_jump_dust(drawing)
    }

    pub fn reach_elevator(
        &mut self,
        samus: &mut Samus,
        reach: ElevatorReach,
        content: &impl AppearanceContent,
    ) -> Result<(), MissingClip> {
        self.figure = self
            .appearance
            .reach_elevator(Some(reach), self.figure, content)?;
        samus.pose = self.figure.pose;
        Ok(())
    }

    #[must_use]
    pub const fn body_look(&self) -> BodyLook {
        BodyLook {
            figure: self.figure,
            step: self.appearance.animation.progress.step(),
        }
    }

    #[must_use]
    pub fn body_drawing(
        &self,
        camera: Position,
        rotating: Option<RotatingView>,
    ) -> crate::appearance::BodyDrawing {
        let pixels = |at: Position| Pair {
            x: at.x.pixel(),
            y: at.y.pixel(),
        };
        crate::appearance::BodyDrawing {
            look: self.body_look(),
            centre: pixels(self.samus.position),
            layer_origin: pixels(camera),
            rotating,
        }
    }

    #[must_use]
    pub fn touchdown_moves(&self) -> AppearanceMoves {
        let Some(outcome) = &self.outcome else {
            return AppearanceMoves::Held;
        };
        outcome.touchdown_moves(self.samus.position)
    }

    #[must_use]
    pub const fn after_moves(&self) -> Position {
        let Some(outcome) = &self.outcome else {
            return self.samus.position;
        };
        outcome.position_after_moves
    }
}
