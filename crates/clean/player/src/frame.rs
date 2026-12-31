use crate::appearance::{
    Activity, Appearance, AppearanceContent, AppearanceFrame, AppearanceModel, AppearanceMoves,
    AppearanceRefusal, AppearanceRules, BodyLook, BoostSound, ButtonHold, Charge, DustDrawing,
    DustPlacement, ElevatorReach, Figure, GraphicalContact, Inputs, Liquid, MissingClip,
    PlayerSoundOffers, PulseObservations, RotatingView,
};
use crate::controls::{ControllerSample, DrawnControls};
use crate::equipment::Equipment;
use crate::movement::{
    Getaway, GetawaySlowdown, JumpButton, MovementCinematic, MovementFrame, MovementRules,
    MovementTurn, Outcome, Refused, Samus, TravelledDistances, UnknownPose, Unmoved,
};
use crate::pose::{Pose, Sprite};
use core::num::Wrapping;
use render::RowColours;
use serde::{Deserialize, Serialize};
use sound::{EffectOffer, EffectRefusal};
use types::item_controls::ItemControlOutcome;
use types::weapons::FiringDirection;
use types::{
    Buttons, Facing, Fixed, Hit, Pair, Parity, Parts, Position, PushFrames, Px, Radius, Set,
    WholeEnergy, World,
};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub movement: Samus,
    pub appearance: Appearance,
    pub figure: Figure,
    pub last_draw_jump: JumpButton,
    #[serde(default)]
    pub drawn_controls: DrawnControls,
    pub travelled: TravelledDistances,
}

pub trait SamusPoses {
    fn radius(&self, pose: Pose) -> Option<Radius>;
    fn cannon_heading(&self, pose: Pose) -> Option<FiringDirection>;
}

pub struct PlayerContent<'a, P> {
    pub movement: &'a P,
    pub appearance: AppearanceContent<'a>,
    pub movement_rules: &'a MovementRules,
    pub appearance_rules: &'a AppearanceRules,
}

impl<P> Clone for PlayerContent<'_, P> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P> Copy for PlayerContent<'_, P> {}

impl<P> PlayerContent<'_, P> {
    const fn appearance_model(&self) -> AppearanceModel<'_> {
        AppearanceModel {
            content: self.appearance,
            rules: self.appearance_rules,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerFrame {
    pub held: Buttons,
    pub pressed: Buttons,
    pub items: Equipment,
    pub parity: Parity,
    pub liquid: Liquid,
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

#[derive(Clone, Copy)]
pub struct ControlDraw<'a> {
    pub sample: ControllerSample,
    pub bindings: &'a types::save_files::ControlBindings,
}

pub struct FrameTurn<'a> {
    pub inputs: &'a PlayerFrame,
    pub sound: BoostSound<'a>,
}

#[derive(Debug, PartialEq, Eq)]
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

struct Moved {
    samus: Samus,
    outcome: Outcome,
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
            drawn_controls: DrawnControls::default(),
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
            self.travelled = TravelledDistances {
                travels: outcome.travelled,
            };
        }
    }

    pub fn played_controls(
        &mut self,
        samus: Samus,
        report: &PlayerReport,
        draw: ControlDraw<'_>,
    ) -> Result<(), types::save_files::Control> {
        let jump = if report.outcome.is_some() {
            self.draw_controls(draw.sample, draw.bindings)?
        } else {
            self.last_draw_jump
        };
        self.played(samus, report, jump);
        Ok(())
    }

    #[must_use]
    pub const fn drawing_sound(&self) -> Option<EffectOffer> {
        crate::appearance::spin_end(self.appearance.kept_action, self.figure.pose.action)
    }

    pub fn apply_item_controls(&mut self, outcome: ItemControlOutcome) {
        self.appearance = self.appearance.after_item_controls(outcome);
    }

    pub const fn show(&mut self, figure: Figure) {
        self.figure = figure;
    }

    pub const fn drawn_in_passage(&mut self, drawn: &Self) {
        self.movement = drawn.movement;
        self.last_draw_jump = drawn.last_draw_jump;
        self.drawn_controls = drawn.drawn_controls;
    }

    pub fn passage_controls(
        &mut self,
        sample: ControllerSample,
        bindings: &types::save_files::ControlBindings,
    ) -> Result<(), types::save_files::Control> {
        let jump = self.draw_controls(sample, bindings)?;
        self.passage_draw(jump);
        Ok(())
    }

    /// Record a logical draw and supply the held jump sample to its caller.
    pub fn draw_controls(
        &mut self,
        sample: ControllerSample,
        bindings: &types::save_files::ControlBindings,
    ) -> Result<JumpButton, types::save_files::Control> {
        let actions = sample.movement_actions(bindings)?;
        self.drawn_controls.draw(sample);
        Ok(JumpButton::of(actions.held))
    }

    pub fn passage_draw(&mut self, jump: JumpButton) {
        let mut history = crate::movement::DrawnJumpHistory {
            jump_held: self.movement.jump_held,
            last_draw: self.last_draw_jump,
        };
        history.draw(jump);
        self.movement.hold_jump(history.jump_held);
        self.last_draw_jump = history.last_draw;
    }

    pub fn frame<W: World, P: SamusPoses>(
        &self,
        FrameTurn { inputs, sound }: FrameTurn<'_>,
        world: &W,
        content: PlayerContent<'_, P>,
    ) -> Result<PlayerReport, Unplayed<W::Reason>> {
        let start = self.figure;
        let Moved { samus, outcome } = self.moved(inputs, world, &content)?;
        let push_at_draw = crate::appearance::push_at_draw(
            self.movement.knockback.time_left,
            inputs.hit.map(|hit| hit.push),
        );
        let after = Figure {
            pose: samus.pose,
            sprite: outcome.sprite,
        };
        let frame = AppearanceFrame {
            item_controls: inputs.item_controls,
            ..AppearanceFrame::of_play(
                appearance_inputs(start, after, &outcome, inputs),
                Some(inputs.hurt),
            )
        };
        let shown =
            crate::appearance::update(self.appearance, &frame, sound, &content.appearance_model())?;
        Ok(PlayerReport {
            samus,
            outcome: Some(outcome),
            push_at_draw,
            appearance: shown.after,
            figure: after,
            colours: shown.outputs.samus_colours,
            contact: shown.outputs.contact,
            sound_offers: shown.outputs.sounds,
        })
    }

    fn moved<W: World, P: SamusPoses>(
        &self,
        inputs: &PlayerFrame,
        world: &W,
        content: &PlayerContent<'_, P>,
    ) -> Result<Moved, Unplayed<W::Reason>> {
        let start = self.figure;
        let ahead = crate::appearance::Ahead::of(&self.appearance, start, &content.appearance)?;
        let mut samus = self.movement;
        let mut missing_body = None;
        let frame = movement_frame(inputs, start.sprite, ahead);
        let turn = MovementTurn::new(
            &frame,
            |pose| measure_body(content.movement, pose, &mut missing_body),
            world,
            content.movement_rules,
        );
        let moves = samus.moves(turn).map_err(unplayed)?;
        let outcome = samus.react(moves.after_draw(self.last_draw_jump), inputs.hit, |pose| {
            content.movement.cannon_heading(pose)
        })?;
        let unsized_getaway = outcome
            .pose_change
            .filter(|_| samus.getaway != Getaway::Idle)
            .filter(|&pose| content.movement.radius(pose).is_none());
        match unsized_getaway.or(missing_body) {
            Some(pose) => Err(Unplayed::Body(pose)),
            None => Ok(Moved { samus, outcome }),
        }
    }
}

fn movement_frame(
    inputs: &PlayerFrame,
    sprite: Sprite,
    ahead: crate::appearance::Ahead,
) -> MovementFrame {
    MovementFrame {
        sprite_before_movement: sprite,
        cinematic: cinematic(inputs),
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
    }
}

fn cinematic(inputs: &PlayerFrame) -> MovementCinematic {
    if inputs.activities.contains(Activity::Cinematic) {
        MovementCinematic::Active
    } else {
        MovementCinematic::Inactive
    }
}

fn unplayed<R>(unmoved: Unmoved<R>) -> Unplayed<R> {
    match unmoved {
        Unmoved::UnknownPose(UnknownPose(pose)) => Unplayed::Pose(pose),
        Unmoved::Refused(refused) => Unplayed::Refused(refused),
    }
}

fn measure_body(poses: &impl SamusPoses, pose: Pose, missing: &mut Option<Pose>) -> Radius {
    match poses.radius(pose) {
        Some(radius) => radius,
        None => {
            let _ = missing.insert(pose);
            Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            }
        }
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
        run_held: ButtonHold::of(inputs.held, types::button::RUN),
        heading_down: outcome.heading_down,
        vertical_speed: outcome.speed_y_after,
        energy: inputs.energy,
        items: inputs.items,
        liquid: inputs.liquid,
        activities: inputs.activities,
        shoot_held: ButtonHold::of(inputs.held, types::button::SHOOT),
        charge: inputs.charge,
    }
}

impl PlayerReport {
    pub fn draw_kick_dust(&mut self, drawing: DustDrawing) -> DustPlacement {
        self.appearance.draw_kick_dust(drawing)
    }

    pub fn reach_elevator(
        &mut self,
        samus: &mut Samus,
        reach: ElevatorReach,
        content: &AppearanceContent<'_>,
    ) -> Result<(), MissingClip> {
        self.figure = self
            .appearance
            .reach_elevator(Some(reach), self.figure, content)?;
        samus.adopt_pose(self.figure.pose);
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
