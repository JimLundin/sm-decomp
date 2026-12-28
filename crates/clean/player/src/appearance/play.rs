use sound::{EffectOffer, EffectRefusal};
use types::program::{self, Event, Flow, Frames};

use crate::appearance::clip::{AppearanceProgram, Branch, Clip, Control, Hold, Paces, Step};
use crate::appearance::inputs::{ButtonHold, Inputs, Submersion};
use crate::appearance::progress::ClipProgress;
use crate::appearance::rules::AppearanceRules;
use crate::appearance::run::{BoostSound, LapEnd, RunPace, lap_end, stride};
use crate::appearance::sounds::spin_cue;
use crate::appearance::state::Animation;
use crate::equipment::Spin;

pub(crate) struct ClipPlay<'a> {
    pub inputs: &'a Inputs,
    pub clip: &'a Clip,
    pub paces: &'a Paces,
    pub rules: &'a AppearanceRules,
}

pub(crate) struct PlayedClip {
    pub(crate) animation: Animation,
    pub(crate) sound: Option<EffectOffer>,
}

impl ClipPlay<'_> {
    pub(crate) fn play(
        &self,
        animation: Animation,
        sound: &mut BoostSound<'_>,
    ) -> Result<PlayedClip, EffectRefusal> {
        let mut turn = ClipTurn {
            playing: self,
            offers: sound,
            animation,
            pace: stride(self.inputs, animation.stage),
            sound: None,
            refused: None,
        };
        let ran = program::run(
            animation.progress.for_playback(),
            self.clip.program(),
            &mut turn,
        );
        match turn.refused {
            Some(refusal) => Err(refusal),
            None => Ok(turn.played(&ran, animation)),
        }
    }
}

struct ClipTurn<'a, 'turn> {
    playing: &'a ClipPlay<'a>,
    offers: &'a mut BoostSound<'turn>,
    animation: Animation,
    pace: Option<RunPace>,
    sound: Option<EffectOffer>,
    refused: Option<EffectRefusal>,
}

impl ClipTurn<'_, '_> {
    fn played(
        &self,
        ran: &program::Ran<'_, AppearanceProgram>,
        animation: Animation,
    ) -> PlayedClip {
        let left = ran
            .after
            .and_then(|cursor| ClipProgress::try_from(cursor).ok());
        let progress = match (left, ran.handed.first()) {
            (Some(remaining), Some(Event::Show { .. })) => self.slowed_show(remaining),
            (Some(remaining), _) => remaining,
            (None, _) => animation.progress,
        };
        PlayedClip {
            animation: self.animation.with_progress(progress),
            sound: self.sound,
        }
    }

    fn slowed_show(&self, shown: ClipProgress) -> ClipProgress {
        let step = shown.step();
        let hold = self
            .pace
            .and_then(|pace| self.playing.paces.for_stride(pace).hold(step));
        let slowdown = self.playing.inputs.liquid.step_slowdown;
        let Some(duration) = hold else {
            return ClipProgress::new(step, shown.time_left().slowed(slowdown));
        };
        ClipProgress::new(step, duration.frames().slowed(slowdown))
    }

    fn restart_lap(&mut self) -> Option<RunPace> {
        match lap_end(
            self.playing.inputs,
            self.animation,
            self.playing.rules,
            self.offers,
        ) {
            Ok(LapEnd::RestartPlain) => Some(RunPace::Plain),
            Ok(LapEnd::Boosted { after, restart }) => {
                self.animation = after;
                let boosted = restart?;
                self.sound = boosted.sound;
                Some(RunPace::Boosted(boosted.pace))
            }
            Err(refusal) => {
                self.refused = Some(refusal);
                None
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
        let step = branch.start(spin);
        let offer = EffectOffer::usual(spin_cue(spin));
        match self.offers.at_offer(offer) {
            Ok(_) => self.sound = Some(offer),
            Err(refusal) => self.refused = Some(refusal),
        }
        Flow::Goto(step.into())
    }
}

impl program::Owner<AppearanceProgram> for ClipTurn<'_, '_> {
    fn frames(&self, hold: &Hold) -> Frames {
        Frames::new(u16::from(hold.get())).unwrap_or(Frames::ONE)
    }

    fn carry_out(&mut self, &control: &Control) -> Flow {
        if self.pace.take().is_some() && self.playing.inputs.run_held == ButtonHold::Held {
            self.pace = self.restart_lap();
        }
        match (&self.refused, &self.pace) {
            (Some(_), _) => Flow::Stay,
            (None, Some(_)) => Flow::Goto(Step::FIRST.into()),
            (None, None) => self.follow(control),
        }
    }
}
