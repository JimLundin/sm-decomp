use super::frame;
use crate::production::scene_mode;
use crate::production::sprite_budget::Refusal;
use crate::state::video::Video;
use render::budget;
use render::light::ScreenLight;
use scenes::flight::state::{Scene, State};
use scenes::flight::{FlightReport, RandomDraws, Rules, step};
use sound::MusicReply;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    Finished(MusicReply),
    Lagged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Journey {
    pub stage: Stage,
    pub frame: frame::State,
    setup_already_drew: bool,
    arrival_on_next_work: Option<ScreenLight>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Flight(State),
    Arrival(ScreenLight),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    RoomBegun,
    HandedOn,
}

impl Journey {
    #[must_use]
    pub fn after_intro(intro: &super::intro::State, frame: frame::State) -> Option<Self> {
        if intro.intro.stage != scenes::intro::state::IntroStage::Done {
            return None;
        }
        Some(Self::start(frame))
    }

    #[must_use]
    pub fn start(frame: frame::State) -> Self {
        Self {
            stage: Stage::Flight(State::begins()),
            frame,
            setup_already_drew: false,
            arrival_on_next_work: None,
        }
    }

    #[must_use]
    pub fn resume_setup(frame: frame::State) -> Self {
        Self {
            setup_already_drew: true,
            ..Self::start(frame)
        }
    }

    pub fn step(
        &mut self,
        begun: bool,
        end: &FrameEnd,
        scene: &Scene,
        rules: Rules,
        sprite_budget: budget::Rules,
    ) -> Result<Option<FlightReport>, Fault> {
        let finishing = frame::finishing(matches!(end, FrameEnd::Finished(_)));
        let (report, drew) = match &mut self.stage {
            Stage::Flight(_) if self.arrival_on_next_work.is_some() => {
                self.stage =
                    Stage::Arrival(self.arrival_on_next_work.take().ok_or(Fault::HandedOn)?);
                (None, begun)
            }
            Stage::Flight(flight) => {
                let report = played(flight, end, scene, rules, sprite_budget);
                self.arrival_on_next_work =
                    scene_mode::after_flight(report.as_ref()).map_err(|_| Fault::HandedOn)?;
                let draws = report
                    .as_ref()
                    .is_some_and(|report| report.random_draws == RandomDraws::One);
                let drew = draws && !std::mem::take(&mut self.setup_already_drew);
                (report, drew)
            }
            Stage::Arrival(_) => return Err(Fault::RoomBegun),
        };
        let random = if drew {
            frame::draw(self.frame.random)
        } else {
            self.frame.random
        };
        self.frame = self.frame.after(finishing, random);
        Ok(report)
    }
}

fn played(
    state: &mut State,
    frame: &FrameEnd,
    scene: &Scene,
    rules: Rules,
    sprite_budget: budget::Rules,
) -> Option<FlightReport> {
    let FrameEnd::Finished(music) = frame else {
        return None;
    };
    Some(step(state, scene, music, rules, sprite_budget))
}

pub fn publish(video: &mut Video, report: &FlightReport) -> Result<(), Refusal> {
    video.batch.write_sprite_frame(&report.sprite_frame)?;
    video.upload_oam();
    crate::exact::flight::write(&mut video.batch.registers, report);
    video.commit_registers();
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
