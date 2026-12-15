use crate::appearance::clip::{
    BoostStage, Branch, Clip, Control, Hold, Instruction, Pace, Paces, Step,
};
use types::Item;

use crate::appearance::inputs::Inputs;
use crate::appearance::rules::AppearanceRules;
use crate::appearance::run::{boosting_lap_stage, hold_on, next_stage, stride};
use crate::appearance::sounds::{Sound, Spin};
use crate::appearance::state::{Animation, Laps, LapsLeft, Playhead, RunDown};

pub struct ClipPlay<'a> {
    pub inputs: &'a Inputs,
    pub clip: &'a Clip,
    pub paces: &'a Paces,
    pub rules: &'a AppearanceRules,
}

impl ClipPlay<'_> {
    pub fn play(&self, animation: Animation) -> (Animation, Option<Sound>) {
        let (step, instruction) = match animation.playhead.run_down(self.clip) {
            RunDown::Stays(playhead) => return (animation.with_playhead(playhead), None),
            RunDown::MovesOn(step, instruction) => (step, instruction),
        };
        let pace = stride(self.inputs, self.paces, animation.stage);
        match instruction {
            Instruction::Show(_) => {
                let playhead = self.slowed(step, hold_on(step, pace, self.clip));
                (animation.with_playhead(playhead), None)
            }
            Instruction::Control(control) if pace.is_some() && self.inputs.run_held => {
                self.lap_end(animation, step, control)
            }
            Instruction::Control(control) => self.follow(animation, step, control),
        }
    }

    fn slowed(&self, step: Step, hold: Option<Hold>) -> Playhead {
        Playhead::on(step, hold, &[self.inputs.liquid.step_slowdown])
    }

    fn lap_end(
        &self,
        animation: Animation,
        at: Step,
        control: Control,
    ) -> (Animation, Option<Sound>) {
        if !self.inputs.items[Item::SpeedBooster] {
            let playhead = self.lap_start(&self.paces.plain);
            return (animation.with_playhead(playhead), None);
        }
        if let Some(laps) = animation.laps_left.after_lap() {
            return self.counted_lap(animation, laps, at, control);
        }
        let new_stage = next_stage(animation.stage);
        let starts_boosting =
            new_stage == BoostStage::Boosting && animation.stage != BoostStage::Boosting;
        let lap_stage = if starts_boosting {
            boosting_lap_stage(self.inputs.sounds_waiting)
        } else {
            new_stage
        };
        let next_lap = Animation {
            playhead: self.lap_start(&self.paces.boosted[lap_stage]),
            stage: new_stage,
            laps_left: LapsLeft::WithBooster(self.rules.laps_per_stage[lap_stage]),
        };
        let sound = if starts_boosting {
            Some(Sound::Boosting)
        } else {
            None
        };
        (next_lap, sound)
    }

    fn counted_lap(
        &self,
        animation: Animation,
        laps: Laps,
        at: Step,
        control: Control,
    ) -> (Animation, Option<Sound>) {
        let counted = Animation {
            laps_left: LapsLeft::WithBooster(laps),
            ..animation
        };
        self.follow(counted, at, control)
    }

    fn lap_start(&self, pace: &Pace) -> Playhead {
        self.slowed(Step::FIRST, hold_on(Step::FIRST, Some(pace), self.clip))
    }

    fn follow(
        &self,
        animation: Animation,
        at: Step,
        control: Control,
    ) -> (Animation, Option<Sound>) {
        let (to, sound) = match control {
            Control::Rest | Control::End | Control::EndUnlessJump => (at, None),
            Control::Again(to) => (to, None),
            Control::Breathe => (self.breath(at), None),
            Control::Branch(branch) => {
                let (to, sound) = self.wall_jump(branch);
                (to, Some(sound))
            }
        };
        let playhead = self.slowed(to, self.clip.hold(to));
        (animation.with_playhead(playhead), sound)
    }

    fn breath(&self, at: Step) -> Step {
        if self.inputs.energy.get() >= self.rules.breathing_threshold {
            Step::FIRST
        } else {
            at.next().unwrap_or(at)
        }
    }

    fn wall_jump(&self, branch: Branch) -> (Step, Sound) {
        let spin = if self.inputs.liquid.submerged {
            Spin::Plain
        } else {
            Spin::of(&self.inputs.items)
        };
        let to = match spin {
            Spin::Plain => branch.spin,
            Spin::SpaceJump => branch.space_jump,
            Spin::ScrewAttack => branch.screw_attack,
        };
        (to, spin.sound())
    }
}
