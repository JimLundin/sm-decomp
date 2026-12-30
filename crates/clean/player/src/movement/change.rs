use core::num::Wrapping;

use crate::movement::chart::{Choice, Moment, PoseSupport};
use crate::movement::collide::{Probe, Stop};
use crate::movement::fit::{Fitted, crouched};
use crate::movement::getaway::Getaway;
use crate::movement::moves::MovesMade;
use crate::movement::refused::Refused;
use crate::movement::rows::{AimStep, AnimationHandover, Effect, Footing, Met, Situation};
use crate::movement::rules::Lowers;
use crate::movement::rules::MovementRules;
use crate::movement::samus::Samus;
use crate::movement::situation::ENTERING;
use crate::movement::tick::{MovementFrame, MovementTurn};
use crate::movement::touchdown::{FloorResponse, FloorResponseKind};
use crate::movement::vertical::Contact;
use crate::pose::{Action, Aim, Body, Pose, Turn};
use types::{Facing, Fixed, Item, Parts, Radius, Side, VerticalSpeed, World, px};

pub(crate) struct PoseChange {
    pub pose: Option<crate::pose::Pose>,
    pub handed_over: AnimationHandover,
    pub placed: Option<Fixed>,
    pub firing: Option<crate::pose::Pose>,
    pub floor_response: Option<FloorResponse>,
    pub contact: Option<Contact>,
    pub recorded: Option<crate::pose::Pose>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    pub choice: Choice,
    pub contact: Option<Contact>,
}

impl Selection {
    pub(crate) const fn only(pose: crate::pose::Pose) -> Self {
        Self {
            choice: Choice::instead(pose),
            contact: None,
        }
    }
}

struct FittedChoice {
    accepted: Choice,
    fitting: Fitted,
}

impl Samus {
    pub(crate) fn choose_pose(
        &self,
        situation: &Situation,
        moves: &MovesMade,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) -> Selection {
        let start = &moves.start;
        let frame = t.frame;
        let contact = self.contact(moves, situation, t);
        if start.is_riding_elevator(frame) {
            Selection {
                choice: Choice::instead(start.pose),
                contact,
            }
        } else {
            let &items = frame.items.switched_on();
            let moment = Moment {
                pad: frame.pad,
                pressed: start.jump_held.pressed(frame.pressed, t.rules),
                items,
                animation_ends: frame.animation_ends,
                speed: start.run.speed,
                support: self.support_after(contact),
                met: moves.met,
            };
            Selection {
                choice: moment.choose(start.pose, situation),
                contact,
            }
        }
    }

    fn contact(
        &self,
        moves: &MovesMade,
        situation: &Situation,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) -> Option<Contact> {
        let met = moves.met?;
        if met == Met::Floor
            && situation.footing == Footing::Ball
            && moves.start.pose.body == Body::SpringBall
            && t.frame.pad.has_any(types::button::JUMP)
        {
            Some(Contact::Hop)
        } else {
            self.vertical.contact(met, situation.footing, t.rules)
        }
    }

    pub(crate) fn take_pose<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        moves: &MovesMade,
        selection: Selection,
        t: &mut MovementTurn<W, B>,
    ) -> Result<PoseChange, Refused<W::Reason>> {
        let start = &moves.start;
        let Selection {
            choice: chosen,
            contact,
        } = selection;
        let stepped = self.aim_step(start, chosen, t)?;
        let FittedChoice {
            accepted,
            fitting: fitted,
        } = self.fit_choice(stepped, t)?;
        let fitted_contact = contact.filter(|_| fitted.has_accepted_pose());
        self.pose = accepted.pose;
        let recorded = self.choices.record(self.picked(chosen, start));
        let firing = transition_firing_pose(start.pose, accepted.pose, t.frame);
        if let Some(lower) = accepted.lower {
            self.lower(lower, t)?;
        }
        let placed = self.placed(fitted, accepted, start);
        let response = fitted_contact.and_then(|c| self.respond(c, start, t));
        self.apply_effects(moves, accepted, t);
        Ok(PoseChange {
            pose: self.changed_pose(start),
            handed_over: chosen.handed_over,
            placed,
            firing,
            floor_response: response.or(moves.floor_stop),
            contact: fitted_contact,
            recorded,
        })
    }

    fn placed(&self, fitted: Fitted, accepted: Choice, start: &Self) -> Option<Fixed> {
        if matches!(
            fitted,
            Fitted::Pushed
                | Fitted::Crouched {
                    rise: Wrapping(1..)
                }
        ) || accepted.lower.is_some()
        {
            Some(self.position.y.with_sub(start.position.y.sub()))
        } else {
            None
        }
    }

    fn picked(&self, chosen: Choice, start: &Self) -> Option<crate::pose::Pose> {
        if chosen.is_new_choice(start.pose) {
            Some(self.pose)
        } else {
            None
        }
    }

    fn changed_pose(&self, start: &Self) -> Option<crate::pose::Pose> {
        if self.pose == start.pose {
            None
        } else {
            Some(self.pose)
        }
    }

    const fn support_after(&self, contact: Option<Contact>) -> PoseSupport {
        let airborne = match contact {
            Some(touch) => touch.is_rising(),
            None => !self.vertical.is_on_ground(),
        };
        if airborne {
            PoseSupport::Airborne
        } else {
            PoseSupport::Grounded
        }
    }

    fn aim_step<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        start: &Self,
        chosen: Choice,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Choice, Refused<W::Reason>> {
        match chosen.aim_step {
            AimStep::StepsForward => self.step_forward(start, chosen, t),
            AimStep::KeepsPlace => Ok(chosen),
        }
    }

    fn step_forward<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        start: &Self,
        chosen: Choice,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Choice, Refused<W::Reason>> {
        let before = self.position;
        let heading = Side::of(start.pose.facing).heading();
        let from = self.bounds(t);
        let moved = t.sideways(from.axis(heading, t.rules.aim_step, self.horizontal_probe()))?;
        self.position = match moved.stop {
            Some(Stop::Enemy) => types::Position {
                x: before.x,
                y: moved.to.y,
            },
            Some(Stop::Flat | Stop::Seats) | None => moved.to,
        };
        Ok(match moved.stop {
            Some(_) => chosen.blocked(),
            None => chosen,
        })
    }

    fn fit_choice<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        chosen: Choice,
        t: &mut MovementTurn<W, B>,
    ) -> Result<FittedChoice, Refused<W::Reason>> {
        let Some(changing) = self.pose_to_fit(chosen) else {
            return Ok(FittedChoice {
                accepted: chosen,
                fitting: Fitted::Taken,
            });
        };
        let fitted = if changing.pose.action == Action::Morphing
            && !t.frame.items.switched_on().contains(Item::MorphBall)
        {
            Fitted::Refused
        } else {
            self.fit(changing.pose, t)?
        };
        let accepted = match fitted {
            Fitted::Taken | Fitted::Pushed => changing,
            Fitted::Refused => Choice::instead(self.pose),
            Fitted::Crouched { .. } => Choice::instead(crouched(self.pose.facing)),
        };
        Ok(FittedChoice {
            accepted,
            fitting: fitted,
        })
    }

    fn pose_to_fit(&self, chosen: Choice) -> Option<Choice> {
        if chosen.handed_over == AnimationHandover::HandedOver
            || chosen.pose == self.pose
            || chosen.pose.facing == Facing::Screen
        {
            None
        } else {
            Some(chosen)
        }
    }

    fn lower<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        lower: Lowers,
        t: &mut MovementTurn<W, B>,
    ) -> Result<(), Refused<W::Reason>> {
        let from = self.bounds(t);
        let looked = t.probe_vertical(from.vertical(t.rules.lowers(lower), Probe::Blocks))?;
        self.take_result(&looked);
        self.place_at_height(self.position.y + px(looked.gone));
        Ok(())
    }

    fn respond(
        &mut self,
        contact: Contact,
        start: &Self,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) -> Option<FloorResponse> {
        let kind = match contact {
            Contact::WallKick => None,
            Contact::Hop => Some(FloorResponseKind::SpringHop),
            Contact::Bounce(rebound) => Some(FloorResponseKind::Rebound(rebound.then)),
            Contact::Land => Some(match start.pose.body {
                Body::Upright => FloorResponseKind::UprightTouchdown,
                Body::Crouched | Body::Ball | Body::SpringBall => FloorResponseKind::BallSettles,
            }),
        };
        let response = kind.map(|floor| FloorResponse {
            kind: floor,
            speed: VerticalSpeed(self.vertical.speed),
        });
        self.vertical.meet(contact, self.run.dash, t);
        self.run.meet(contact);
        response
    }

    fn apply_effects(
        &mut self,
        moves: &MovesMade,
        accepted: Choice,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) {
        let start = &moves.start;
        if accepted.effects.iter().any(|e| e.should_end_dash()) {
            self.run.end_dash();
        }
        if matches!(start.getaway, Getaway::Travelling(_)) && moves.left.getaway == Getaway::Idle {
            return self.apply_release_effects(moves, accepted, t);
        }
        for effect in ordered_effects(start, &accepted) {
            self.apply(effect, start, t);
        }
    }

    fn apply_release_effects(
        &mut self,
        moves: &MovesMade,
        accepted: Choice,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) {
        let was = moves.start.pose.action;
        let stopped = &moves.left;
        let entered = ENTERING
            .iter()
            .filter(|e| e.is_entered(was, accepted.pose))
            .map(|e| e.effect);
        for effect in entered {
            self.apply(effect, stopped, t);
        }
        for &effect in accepted.effects {
            self.apply_release_command(effect, stopped, t);
        }
    }

    fn apply_release_command(
        &mut self,
        effect: Effect,
        stopped: &Self,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) {
        self.apply(effect, stopped, t);
        if effect == Effect::LoseDash
            && self.pose.body == Body::Upright
            && self.pose.action == Action::Falling
            && !(stopped.pose.body == Body::Upright && stopped.pose.action == Action::Falling)
        {
            self.vertical.fall_from_rest();
        }
    }
}

fn transition_firing_pose(
    old: crate::pose::Pose,
    new: crate::pose::Pose,
    frame: &MovementFrame,
) -> Option<crate::pose::Pose> {
    if old == new {
        None
    } else {
        firing_pose(old, new, frame)
    }
}

fn firing_pose(
    old: crate::pose::Pose,
    new: crate::pose::Pose,
    frame: &MovementFrame,
) -> Option<crate::pose::Pose> {
    if new.body == Body::Upright
        && new.action == Action::Jumping
        && frame.pressed.has_any(types::button::SHOOT)
    {
        Some(new)
    } else {
        moonwalk_turn(old, new)
    }
}

const fn moonwalk_turn(
    old: crate::pose::Pose,
    new: crate::pose::Pose,
) -> Option<crate::pose::Pose> {
    if matches!(old.action, Action::Moonwalking)
        && matches!(
            new.action,
            Action::Turning(Turn::Ground | Turn::MoonwalkJump)
        )
    {
        Some(old)
    } else {
        None
    }
}

impl Effect {
    pub(crate) const fn should_end_dash(self) -> bool {
        matches!(
            self,
            Self::EndSkid | Self::AsRunning | Self::LoseDash | Self::Halt | Self::LeapLetGo
        )
    }
}
impl Samus {
    pub(crate) fn apply(
        &mut self,
        effect: Effect,
        start: &Self,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) {
        let pose = self.pose;
        match effect {
            Effect::Rise => self.vertical.jump(self.run.dash, &t.frame.items, t.rules),
            Effect::LiftIfUnaimed => self.lift_if_unaimed(start, t.rules),
            Effect::TurnRound => self.run.turn_round(pose.facing),
            Effect::TurnIfFlipped => self.turn_if_flipped(start),
            Effect::EndSkid => self.run.end_skid(pose.facing),
            Effect::AsRunning => self.run.as_running(start.run.speed),
            Effect::LoseDash => self.run.drop_dash(),
            Effect::Halt => self.run.halt(),
            Effect::Moonfall => {
                self.vertical
                    .spin_from_turn(self.run.dash, t.frame, t.rules);
            }
            Effect::Launch => self.run.launch(pose.facing),
            Effect::SettleOnGround => self.vertical.settle_on_ground(),
            Effect::EndsTheBounce => self.vertical.end_bounce(),
            Effect::AlongSamusFacing => self.run.head(Side::of(pose.facing)),
            Effect::LeapLetGo => self.run.follow_the_pad(),
        }
    }

    fn lift_if_unaimed(&mut self, start: &Self, rules: &MovementRules) {
        if start.pose.aim == Aim::Forward {
            self.place_at_height(self.position.y - rules.crouch_lift);
        }
    }

    fn turn_if_flipped(&mut self, start: &Self) {
        if self.pose.facing != start.pose.facing {
            self.run.turn_round(self.pose.facing);
            self.run.end_dash();
        }
    }
}

fn ordered_effects(start: &Samus, accepted: &Choice) -> impl Iterator<Item = Effect> {
    let entered = ENTERING
        .iter()
        .filter(move |e| e.is_entered(start.pose.action, accepted.pose))
        .map(|e| e.effect);
    let effects = accepted.effects.iter().copied();
    let before = effects.clone().filter(|e| !e.is_after_change());
    let after = effects.filter(|e| e.is_after_change());
    before.chain(entered).chain(after)
}
