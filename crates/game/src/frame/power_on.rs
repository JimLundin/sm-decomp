use super::flight::{self, FrameEnd, Journey};
use super::front_end::{self, Cartridge, CartridgeFrame, Platform};
use crate::exact::save_files::Format;
use crate::production::sprite_budget::Refusal;
use crate::state::video::Video;
use render::budget;
use save_files::{BootReport, FlightFrame, FrameOfWork};
use scenes::flight::state::Scene;
use scenes::flight::{FlightReport, Rules};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub stage: Stage,
    pub video: Box<Video>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Screens {
        state: front_end::State,
        cartridge: Cartridge,
    },
    Flight(Flight),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flight {
    pub journey: Journey,
    pub cartridge: Option<Cartridge>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreensReport {
    pub frame: front_end::FrameReport,
    pub booted: Option<BootReport>,
    pub left: Option<Box<front_end::State>>,
}

pub struct FlightWork<'a> {
    pub begun: bool,
    pub end: FrameEnd,
    pub scene: &'a Scene,
    pub rules: Rules,
    pub sprite_budget: budget::Rules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Screens(front_end::Fault),
    Boot(front_end::Fault),
    Flight(flight::Fault),
    Sprites(Refusal),
    Cartridge(front_end::Fault),
    OtherStage,
}

impl Run {
    #[must_use]
    pub const fn at_power_on(cartridge: Cartridge, video: Box<Video>) -> Self {
        Self {
            stage: Stage::Screens {
                state: front_end::State::AT_POWER_ON,
                cartridge,
            },
            video,
        }
    }

    #[must_use]
    pub const fn in_flight(journey: Journey, video: Box<Video>) -> Self {
        Self {
            stage: Stage::Flight(Flight {
                journey,
                cartridge: None,
            }),
            video,
        }
    }

    pub fn step_screens(
        &mut self,
        format: &Format,
        frame: &CartridgeFrame<'_, impl Platform>,
    ) -> Result<ScreensReport, Fault> {
        let Stage::Screens { state, cartridge } = &mut self.stage else {
            return Err(Fault::OtherStage);
        };
        let booting = matches!(state, front_end::State::PowerOn(_));
        let report = state
            .step_with_cartridge_report(cartridge, format, frame)
            .map_err(Fault::Screens)?;
        let booted = if booting && matches!(state, front_end::State::Screens(_)) {
            Some(cartridge.boot(format).map_err(Fault::Boot)?)
        } else {
            None
        };
        let left = if let Some(journey) = report.ceres_flight {
            self.video.dma[0] = state.oam_dma();
            let flight = Stage::Flight(Flight {
                journey,
                cartridge: Some(cartridge.clone()),
            });
            match std::mem::replace(&mut self.stage, flight) {
                Stage::Screens { state, .. } => Some(Box::new(state)),
                Stage::Flight(_) => None,
            }
        } else {
            None
        };
        Ok(ScreensReport {
            frame: report,
            booted,
            left,
        })
    }

    pub fn step_flight(
        &mut self,
        format: &Format,
        frame: &FlightWork<'_>,
    ) -> Result<Option<FlightReport>, Fault> {
        let Stage::Flight(flight) = &mut self.stage else {
            return Err(Fault::OtherStage);
        };
        let report = flight
            .journey
            .step(
                frame.begun,
                &frame.end,
                frame.scene,
                frame.rules,
                frame.sprite_budget,
            )
            .map_err(Fault::Flight)?;
        if let Some(report) = &report {
            flight::publish(&mut self.video, report).map_err(Fault::Sprites)?;
        }
        if let Some(cartridge) = &mut flight.cartridge {
            let work = match flight.journey.stage {
                flight::Stage::Flight(_) => FlightFrame::Continues,
                flight::Stage::Arrival(_) => FlightFrame::HandsOn,
            };
            cartridge
                .frame_end(
                    format,
                    FrameOfWork::Flight(work),
                    matches!(frame.end, FrameEnd::Finished(_)),
                )
                .map_err(Fault::Cartridge)?;
        }
        Ok(report)
    }
}

#[cfg(test)]
#[path = "power_on_tests.rs"]
mod tests;
