use crate::appearance::DashReport;
use crate::movement::change::{PoseChange, Selection};
use crate::movement::chart::{Choice, Decider};
use crate::movement::getaway::{DeferredMotion, Getaway};
use crate::movement::jump_held::{FrameBefore, JumpButton};
use crate::movement::knockback::{Recoil, recoiling};
use crate::movement::moves::MovesMade;
use crate::movement::refused::{Refused, Unmoved};
use crate::movement::rows::{FORWARD, seen};
use crate::movement::rules::MovementRules;
use crate::movement::run::Dashing;
use crate::movement::samus::{Outcome, Samus, StandingAnimation, sprite};
use crate::movement::situation::classify;
use crate::movement::tick::{MovementFrame, Tick};
use crate::movement::touchdown::opportunities;
use crate::movement::vertical::Contact;
use crate::pose::{Action, Pose};
use core::num;
use types::{Cell, Hit, Parts, Position, Px, Radius, Side, World, px};

const VIEW_CENTRE: Px = num::Wrapping(128);
const FIT_HEIGHT: Px = num::Wrapping(21);

fn getaway_choice(had: Pose, candidate: Option<Choice>) -> Choice {
    let Some(choice) = candidate.filter(|choice| choice.pose.action != Action::Leaping) else {
        return Choice::instead(had);
    };
    choice
}

pub struct MovementMoves<'a, W> {
    tick: Tick<'a, W>,
    start: Samus,
    her: Samus,
    made: MovesMade,
    selection: Selection,
    inside: Vec<Cell>,
}

impl<W> MovementMoves<'_, W> {
    pub fn supply_getaway_candidate(&mut self, candidate: Option<Choice>) {
        if matches!(self.start.getaway, Getaway::Travelling(_)) {
            self.selection.choice = getaway_choice(
                self.start.pose,
                candidate.map(|mut choice| {
                    choice.decided_by = Decider::GetawayCandidate;
                    choice
                }),
            );
        }
    }

    #[must_use]
    pub const fn position_after_moves(&self) -> Position {
        self.made.left.position
    }
}

impl Samus {
    pub fn moves<'a, W: World>(
        &self,
        frame: &'a MovementFrame<'a>,
        body: &'a mut dyn FnMut(Pose) -> Radius,
        world: &'a W,
        rules: &'a MovementRules,
    ) -> Result<MovementMoves<'a, W>, Unmoved<W::Reason>> {
        let mut tick = Tick::new(frame, body, world, rules);
        let bounds = self.bounds(&mut tick);
        let inside = tick.inside(bounds)?;
        let mut her = *self;
        let (made, selection) = match self.getaway {
            Getaway::Idle => {
                let situation = classify(self.pose)?;
                let made = her.make_moves(situation, &mut tick)?;
                let selection = her.choose_pose(self, situation, &made, &tick);
                (made, selection)
            }
            Getaway::Pending => (
                MovesMade::still(her),
                Selection::only(recoiling(self.pose.facing)),
            ),
            Getaway::Travelling(side) => {
                let situation = classify(self.pose)?;
                let made = her.getaway_moves(side, &mut tick)?;
                let mut selection = her.choose_pose(self, situation, &made, &tick);
                selection.choice = getaway_choice(self.pose, Some(selection.choice));
                (made, selection)
            }
        };
        Ok(MovementMoves {
            tick,
            start: *self,
            her,
            made,
            selection,
            inside,
        })
    }

    pub fn react<W: World>(
        &mut self,
        moves: MovementMoves<'_, W>,
        hit: Option<Hit>,
    ) -> Result<Outcome, Refused<W::Reason>> {
        let previous = JumpButton::previous_draw(moves.tick.frame);
        self.react_after_draw(moves, hit, previous)
    }

    pub fn react_after_draw<W: World>(
        &mut self,
        moves: MovementMoves<'_, W>,
        hit: Option<Hit>,
        last_draw: JumpButton,
    ) -> Result<Outcome, Refused<W::Reason>> {
        // Spec: GetawayTravels.
        let MovementMoves {
            mut tick,
            start,
            mut her,
            made,
            selection,
            inside,
        } = moves;
        let (frame, rules) = (tick.frame, tick.rules);
        let (change, push_started, deferred_motion) = match start.getaway {
            Getaway::Idle => {
                let (selection, push_started) = her.meet_the_hit(&start, hit, selection, frame);
                let change = her.take_pose(&start, &made, selection, &mut tick)?;
                her.after_the_change(&start, push_started, rules);
                her.getaway_release_speed = None;
                (change, push_started, DeferredMotion::Keep)
            }
            Getaway::Pending => (
                her.start_getaway(selection.choice.pose, &mut tick),
                false,
                DeferredMotion::Clear,
            ),
            Getaway::Travelling(_) => {
                let change = her.take_pose(&start, &made, selection, &mut tick)?;
                (change, false, DeferredMotion::DiscardBackwardLeap)
            }
        };
        let left = FrameBefore::left_behind(made.met, change.handed_over, start.pose, her.pose);
        her.jump_held = start.jump_held.then(rules, frame, last_draw, left);
        her.knockback.count_down();
        *self = her;
        let kicked = change.contact == Some(Contact::WallKick);
        let (touchdown_requests, touchdown_graphics) =
            opportunities(change.floor_response, kicked, start.pose.action, frame);
        let dashed = start.run.dashing == Dashing::On || made.ran;
        Ok(Outcome {
            pose_change: change.pose,
            deferred_motion,
            floor_response: change.floor_response,
            touchdown_requests,
            touchdown_graphics,
            pending_aim: change.pending_aim,
            travelled: made.travelled,
            wall_test: made.wall_test,
            recorded_choice: change.recorded,
            standing_animation: if start.getaway == Getaway::Idle {
                StandingAnimation::of(start.pose, frame.pad)
            } else {
                StandingAnimation::PlaysOn
            },
            sprite: sprite(self.pose, &frame.items),
            skidding: self.run.skids(self.pose.facing),
            reached: tick.reached,
            inside,
            placed: change.placed,
            position_after_moves: made.left.position,
            rising: self.vertical.rising(),
            dash: DashReport {
                dashing_after_moves: made.left.run.dashing == Dashing::On,
                began: start.run.dashing == Dashing::Off && made.ran,
                lost: dashed && self.run.dashing == Dashing::Off,
            },
            handed_over: change.handed_over,
            heading_down: made.left.vertical.heading_down(),
            vertical_speed_after_moves: made
                .left
                .getaway
                .downward_speed()
                .unwrap_or(made.left.vertical.speed),
            push_started,
        })
    }

    pub const fn request_getaway(&mut self) {
        if matches!(self.getaway, Getaway::Idle) {
            self.getaway = Getaway::Pending;
        }
    }

    fn start_getaway<W>(&mut self, pose: Pose, t: &mut Tick<W>) -> PoseChange {
        let relative = self.position.x.pixel() - t.frame.view_left - VIEW_CENTRE;
        self.getaway = Getaway::Travelling(if relative.0.cast_signed() < 0 {
            Side::Left
        } else {
            Side::Right
        });
        let lift = FIT_HEIGHT - t.radius(self.pose).y;
        self.position.y -= px(lift);
        self.pose = pose;
        PoseChange {
            pose: Some(pose),
            handed_over: false,
            placed: if lift.0 == 0 {
                None
            } else {
                Some(self.position.y)
            },
            pending_aim: None,
            floor_response: None,
            contact: None,
            recorded: self.choices.record(Some(pose)),
        }
    }

    fn meet_the_hit(
        &mut self,
        start: &Self,
        hit: Option<Hit>,
        selection: Selection,
        frame: &MovementFrame,
    ) -> (Selection, bool) {
        self.knockback.take(hit);
        if start.knockback.ends() {
            return (Selection::only(start.pose), false);
        }
        let recoil = Recoil::of(start.pose);
        if !self.knockback.due() || recoil == Recoil::Waits {
            return (selection, false);
        }
        let forward_held = seen(frame.pad, start.pose.facing).any(FORWARD);
        self.knockback.push = Some(recoil.push(forward_held));
        let taken = if recoil == Recoil::Recoils {
            Selection::only(recoiling(start.pose.facing))
        } else {
            selection
        };
        (taken, true)
    }

    fn after_the_change(&mut self, start: &Self, push_started: bool, rules: &MovementRules) {
        if push_started {
            self.vertical.recoil(rules);
        }
        if start.knockback.ends() {
            self.knockback.push = None;
            self.vertical.handed_back();
        }
    }
}
