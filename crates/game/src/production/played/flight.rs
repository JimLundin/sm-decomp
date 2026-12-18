use super::frame;
use crate::production::scene_mode;
use crate::production::sprite_budget::Refusal;
use crate::state::video::Video;
use render::light::ScreenLight;
use scenes::flight::state::State;
use scenes::flight::{Flight, FlightReport, RandomDraws};
use sound::MusicReply;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    Finished(MusicReply),
    Lagged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum SetupDraw {
    Pending,
    AlreadyDrawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Journey {
    pub stage: Stage,
    pub frame: frame::State,
    setup_draw: SetupDraw,
    arrival_on_next_work: Option<ScreenLight>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
            setup_draw: SetupDraw::Pending,
            arrival_on_next_work: None,
        }
    }

    #[must_use]
    pub fn resume_setup(frame: frame::State) -> Self {
        Self {
            setup_draw: SetupDraw::AlreadyDrawn,
            ..Self::start(frame)
        }
    }

    #[must_use]
    pub const fn arrival_waiting(&self) -> bool {
        self.arrival_on_next_work.is_some()
    }

    #[must_use]
    pub const fn save_work(self, before: Stage) -> ::save_files::FrameOfWork {
        use ::save_files::{FlightFrame, FrameOfWork};

        match (before, self.stage) {
            (Stage::Flight(_), Stage::Arrival(_)) => FrameOfWork::Flight(FlightFrame::HandsOn),
            (Stage::Flight(_), Stage::Flight(_)) => FrameOfWork::Flight(FlightFrame::Continues),
            (Stage::Arrival(_), _) => FrameOfWork::Arrival,
        }
    }

    pub fn step(
        &mut self,
        work: Option<WorkStart>,
        end: &FrameEnd,
        scene: &Flight,
    ) -> Result<Option<FlightReport>, Fault> {
        let finishing =
            rooms::doors::PassageWork::from(matches!(end, FrameEnd::Finished(_))).finishing();
        let mut random = self.frame.random;
        let report = match &mut self.stage {
            Stage::Flight(_) if self.arrival_on_next_work.is_some() => {
                self.stage =
                    Stage::Arrival(self.arrival_on_next_work.take().ok_or(Fault::HandedOn)?);
                let next = work.map(|_| frame::draw(random));
                random = next.unwrap_or(random);
                None
            }
            Stage::Flight(flight) => {
                let report = played(flight, end, scene);
                self.arrival_on_next_work =
                    scene_mode::after_flight(report.as_ref()).map_err(|_| Fault::HandedOn)?;
                random = self.after_flight_draw(report.as_ref(), random);
                report
            }
            Stage::Arrival(_) => return Err(Fault::RoomBegun),
        };
        self.frame = self.frame.after(finishing, random);
        Ok(report)
    }

    fn after_flight_draw(
        &mut self,
        report: Option<&FlightReport>,
        random: shared_random::RandomSequence,
    ) -> shared_random::RandomSequence {
        let draws = report
            .filter(|report| report.random_draws == RandomDraws::One)
            .map(|_| std::mem::replace(&mut self.setup_draw, SetupDraw::Pending))
            .filter(|&setup| setup == SetupDraw::Pending);
        let next = draws.map(|_| frame::draw(random));
        next.unwrap_or(random)
    }
}

fn played(state: &mut State, frame: &FrameEnd, scene: &Flight) -> Option<FlightReport> {
    let FrameEnd::Finished(music) = frame else {
        return None;
    };
    Some(scene.step(state, music))
}

pub fn publish(video: &mut Video, report: &FlightReport) -> Result<(), Refusal> {
    video.batch.write_sprite_frame(&report.sprite_frame)?;
    video.upload_oam();
    crate::exact::encode::display::write_flight(&mut video.batch.registers, report);
    video.commit_registers();
    Ok(())
}

#[cfg(test)]
mod tests;
