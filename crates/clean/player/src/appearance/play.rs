use types::program::{self, Event, Flow, Frames};

use crate::appearance::clip::{AppearanceProgram, Branch, Clip, Control, Hold, Pace, Paces, Step};
use crate::appearance::inputs::{ButtonHold, Inputs, Submersion};
use crate::appearance::progress::ClipProgress;
use crate::appearance::rules::AppearanceRules;
use crate::appearance::run::{LapEnd, lap_end, stride};
use crate::appearance::sounds::{Sound, spin_sound};
use crate::appearance::state::Animation;
use crate::equipment::Spin;

pub struct ClipPlay<'a> {
    pub inputs: &'a Inputs,
    pub clip: &'a Clip,
    pub paces: &'a Paces,
    pub rules: &'a AppearanceRules,
}

impl ClipPlay<'_> {
    pub fn play(&self, animation: Animation) -> (Animation, Option<Sound>) {
        let mut turn = ClipTurn {
            playing: self,
            animation,
            pace: stride(self.inputs, self.paces, animation.stage),
            sound: None,
        };
        let ran = program::run(
            animation.progress.for_playback(),
            self.clip.program(),
            &mut turn,
        );
        let left = ran
            .after
            .and_then(|cursor| ClipProgress::try_from(cursor).ok());
        let progress = match (left, ran.handed.first()) {
            (Some(left), Some(Event::Show { .. })) => turn.slowed_show(left),
            (Some(left), _) => left,
            // A due position with no successor retains its exact time, whether
            // at the clip's last row or carried past the end of a shorter clip.
            (None, _) => animation.progress,
        };
        (turn.animation.with_progress(progress), turn.sound)
    }
}

struct ClipTurn<'a> {
    playing: &'a ClipPlay<'a>,
    animation: Animation,
    pace: Option<&'a Pace>,
    sound: Option<Sound>,
}

impl<'a> ClipTurn<'a> {
    fn slowed_show(&self, shown: ClipProgress) -> ClipProgress {
        let step = shown.step();
        let hold = self.pace.and_then(|pace| pace.hold(step));
        let slowdown = self.playing.inputs.liquid.step_slowdown;
        let Some(hold) = hold else {
            return ClipProgress::new(step, shown.time_left().slowed(slowdown));
        };
        ClipProgress::new(step, hold.frames().slowed(slowdown))
    }

    fn restart_lap(&mut self) -> Option<&'a Pace> {
        match lap_end(self.playing.inputs, &mut self.animation, self.playing.rules) {
            LapEnd::ContinueClip => None,
            LapEnd::RestartPlain => Some(&self.playing.paces.plain),
            LapEnd::RestartBoosted { pace, sound } => {
                self.sound = sound;
                Some(&self.playing.paces.boosted[pace])
            }
        }
    }

    fn follow(&mut self, control: Control) -> Flow {
        match control {
            Control::Rest | Control::End | Control::EndUnlessJump => Flow::Stay,
            Control::Again(step) => Flow::Goto(step.into()),
            Control::Breathe => self.breathe(),
            Control::Branch(branch) => self.wall_jump(branch),
        }
    }

    fn breathe(&self) -> Flow {
        if self.playing.inputs.energy.get() >= self.playing.rules.breathing_threshold {
            Flow::Goto(Step::FIRST.into())
        } else {
            Flow::Next
        }
    }

    fn wall_jump(&mut self, branch: Branch) -> Flow {
        let inputs = self.playing.inputs;
        let spin = if inputs.liquid.submerged == Submersion::Submerged {
            Spin::Plain
        } else {
            inputs.items.spin()
        };
        let step = match spin {
            Spin::Plain => branch.spin,
            Spin::SpaceJump => branch.space_jump,
            Spin::ScrewAttack => branch.screw_attack,
        };
        self.sound = Some(spin_sound(spin));
        Flow::Goto(step.into())
    }
}

impl program::Owner<AppearanceProgram> for ClipTurn<'_> {
    fn frames(&self, hold: &Hold) -> Frames {
        Frames::new(u16::from(hold.get())).unwrap_or(Frames::ONE)
    }

    fn carry_out(&mut self, control: &Control) -> Flow {
        let running = self.pace.take().is_some();
        if running && self.playing.inputs.run_held == ButtonHold::Held {
            self.pace = self.restart_lap();
        }
        if self.pace.is_some() {
            return Flow::Goto(Step::FIRST.into());
        }
        self.follow(*control)
    }
}
