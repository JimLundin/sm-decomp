use crate::appearance::{DashDuringMoves, DashEnd, DashReport, DashStart};
use crate::movement::change::{PoseChange, Selection};
use crate::movement::chart::{Choice, Decider};
use crate::movement::getaway::{DeferredMotion, Getaway};
use crate::movement::jump_held::{DrawnJumpHistory, FrameBefore, JumpButton};
use crate::movement::knockback::{Push, PushStart, Recoil, recoiling};
use crate::movement::moves::MovesMade;
use crate::movement::refused::{Refused, Unmoved};
use crate::movement::rows::{AnimationHandover, FORWARD, seen};
use crate::movement::rules::MovementRules;
use crate::movement::run::{Dashing, RunButtonDash};
use crate::movement::samus::{Outcome, Samus, StandingAnimation, sprite};
use crate::movement::situation::classify;
use crate::movement::tick::{MovementFrame, MovementTurn};
use crate::movement::touchdown::{TouchdownContact, TouchdownOpportunities, opportunities};
use crate::movement::vertical::Contact;
use crate::pose::{Action, Pose};
use core::num;
use types::{Hit, InsideTouch, Parts, Position, Px, Side, World, px};

const VIEW_CENTRE: Px = num::Wrapping(128);
const FIT_HEIGHT: Px = num::Wrapping(21);

fn getaway_choice(had: Pose, candidate: Option<Choice>) -> Choice {
    match candidate {
        Some(choice) if choice.pose.action != Action::Leaping => choice,
        _ => Choice::instead(had),
    }
}

fn dash_report(before: Dashing, made: &MovesMade, after: Dashing) -> DashReport {
    let dashed = before == Dashing::On || made.run_button_dash == RunButtonDash::Gained;
    DashReport {
        dashing_after_moves: match made.left.run.dashing {
            Dashing::On => DashDuringMoves::On,
            Dashing::Off => DashDuringMoves::Off,
        },
        began: if before == Dashing::Off && made.run_button_dash == RunButtonDash::Gained {
            DashStart::Began
        } else {
            DashStart::Kept
        },
        lost: if dashed && after == Dashing::Off {
            DashEnd::Lost
        } else {
            DashEnd::Kept
        },
    }
}

struct MovementSelection {
    made: MovesMade,
    selection: Selection,
}

struct MovementReaction {
    change: PoseChange,
    push_started: PushStart,
    deferred_motion: DeferredMotion,
}

struct HitSelection {
    selection: Selection,
    push_started: PushStart,
}

pub struct MovementMoves<'a, W> {
    tick: MovementTurn<'a, W>,
    start: Samus,
    her: Samus,
    made: MovesMade,
    selection: Selection,
    inside: Vec<InsideTouch>,
}

impl<W> MovementMoves<'_, W> {
    pub fn supply_getaway_candidate(&mut self, candidate: Option<Choice>) {
        if matches!(self.start.getaway, Getaway::Travelling(_)) {
            let selection = self.selection;
            self.selection = Selection {
                choice: getaway_choice(
                    self.start.pose,
                    candidate.map(|choice| Choice {
                        decided_by: Decider::GetawayCandidate,
                        ..choice
                    }),
                ),
                ..selection
            };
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
        mut tick: MovementTurn<'a, W>,
    ) -> Result<MovementMoves<'a, W>, Unmoved<W::Reason>> {
        let bounds = self.bounds(&mut tick);
        let inside = tick.inside(bounds)?;
        let &start = self;
        let mut her = start;
        let MovementSelection { made, selection } = match self.getaway {
            Getaway::Idle => {
                let situation = classify(self.pose)?;
                let made = her.make_moves(situation, &mut tick)?;
                let selection = her.choose_pose(situation, &made, &tick);
                MovementSelection { made, selection }
            }
            Getaway::Pending => MovementSelection {
                made: MovesMade::still(her),
                selection: Selection::only(recoiling(self.pose.facing)),
            },
            Getaway::Travelling(side) => {
                let situation = classify(self.pose)?;
                let made = her.getaway_moves(side, &mut tick)?;
                let chosen = her.choose_pose(situation, &made, &tick);
                let selection = Selection {
                    choice: getaway_choice(self.pose, Some(chosen.choice)),
                    ..chosen
                };
                MovementSelection { made, selection }
            }
        };
        Ok(MovementMoves {
            tick,
            start,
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
        let MovementMoves {
            mut tick,
            start,
            mut her,
            made,
            selection,
            inside,
        } = moves;
        let frame = tick.frame;
        let MovementReaction {
            change,
            push_started,
            deferred_motion,
        } = match start.getaway {
            Getaway::Idle => {
                her.knockback.take(hit);
                let hit_selection = her.meet_the_hit(&start, selection, frame);
                let change = her.take_pose(&made, hit_selection.selection, &mut tick)?;
                her.after_the_change(&start, hit_selection.push_started, tick.rules);
                her.forget_release_speed();
                MovementReaction {
                    change,
                    push_started: hit_selection.push_started,
                    deferred_motion: DeferredMotion::Keep,
                }
            }
            Getaway::Pending => MovementReaction {
                change: her.start_getaway(selection.choice.pose, &mut tick),
                push_started: PushStart::NoPush,
                deferred_motion: DeferredMotion::Clear,
            },
            Getaway::Travelling(_) => {
                let change = her.take_pose(&made, selection, &mut tick)?;
                MovementReaction {
                    change,
                    push_started: PushStart::NoPush,
                    deferred_motion: DeferredMotion::DiscardBackwardLeap,
                }
            }
        };
        let left = FrameBefore::left_behind(made.met, change.handed_over, start.pose, her.pose);
        let jump_at_draw = DrawnJumpHistory {
            jump_held: start.jump_held,
            last_draw,
        };
        her.jump_held = jump_at_draw.played(frame.pad, tick.rules, left);
        her.knockback.count_down();
        *self = her;
        let contact = if change.contact == Some(Contact::WallKick) {
            TouchdownContact::WallKick
        } else {
            TouchdownContact::Other
        };
        let TouchdownOpportunities {
            requests: touchdown_requests,
            graphics: touchdown_graphics,
        } = opportunities(change.floor_response, contact, start.pose.action, frame);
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
            skidding: self.run.skid(self.pose.facing),
            reached: tick.reached,
            inside,
            placed: change.placed,
            position_after_moves: made.left.position,
            rising: self.vertical.ascent(),
            dash: dash_report(start.run.dashing, &made, self.run.dashing),
            handed_over: change.handed_over,
            heading_down: made.left.vertical.drawing_heading(),
            vertical_speed_after_moves: made
                .left
                .getaway
                .downward_speed()
                .unwrap_or(made.left.vertical.speed),
            push_started,
        })
    }

    const fn forget_release_speed(&mut self) {
        self.getaway_release_speed = None;
    }

    pub const fn request_getaway(&mut self) {
        if matches!(self.getaway, Getaway::Idle) {
            self.getaway = Getaway::Pending;
        }
    }

    fn start_getaway<W>(&mut self, pose: Pose, t: &mut MovementTurn<W>) -> PoseChange {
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
            handed_over: AnimationHandover::NoHandover,
            placed: if lift == num::Wrapping(0) {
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
        selection: Selection,
        frame: &MovementFrame,
    ) -> HitSelection {
        if start.knockback.is_push_expired() {
            HitSelection {
                selection: Selection::only(start.pose),
                push_started: PushStart::NoPush,
            }
        } else {
            self.take_the_hit(start, selection, frame)
        }
    }

    fn take_the_hit(
        &mut self,
        start: &Self,
        selection: Selection,
        frame: &MovementFrame,
    ) -> HitSelection {
        let recoil = Recoil::of(start.pose);
        if !self.knockback.can_start() || recoil == Recoil::Waits {
            HitSelection {
                selection,
                push_started: PushStart::NoPush,
            }
        } else {
            self.start_recoil(start, selection, frame)
        }
    }

    fn start_recoil(
        &mut self,
        start: &Self,
        selection: Selection,
        frame: &MovementFrame,
    ) -> HitSelection {
        let recoil = Recoil::of(start.pose);
        let forward = seen(frame.pad, start.pose.facing).any(FORWARD);
        self.knockback
            .start_push(if recoil == Recoil::Recoils && forward {
                Push::Down
            } else {
                Push::Up
            });
        let taken = if recoil == Recoil::Recoils {
            Selection::only(recoiling(start.pose.facing))
        } else {
            selection
        };
        HitSelection {
            selection: taken,
            push_started: PushStart::Started,
        }
    }

    fn after_the_change(&mut self, start: &Self, push_started: PushStart, rules: &MovementRules) {
        if push_started == PushStart::Started {
            self.vertical.recoil(rules);
        }
        if start.knockback.is_push_expired() {
            self.knockback.end_push();
            self.vertical.handed_back();
        }
    }
}
