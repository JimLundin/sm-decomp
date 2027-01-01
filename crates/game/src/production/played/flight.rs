use super::frame;
use crate::production::flight_admission::Cut;
use crate::production::sprite_budget::Refusal;
use crate::state::video::Video;
use flow::modes::{
    IntroCutTiming, Mode, OpeningCut, OpeningCutRefusal, OpeningMusicContext, OpeningMusicState,
    OpeningRecipient, OpeningSceneWork, OpeningWorkReport, OpeningWorkTiming, take_opening_cut,
};
use render::light::ScreenLight;
use scenes::flight::state::State;
use scenes::flight::{Flight, FlightReport, RandomDraws};
use sound::{DemoPlayback, MusicBank};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub scene: Option<FlightReport>,
    pub music: flow::modes::OpeningCutReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum SetupDraw {
    Pending,
    AlreadyDrawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Journey {
    pub stage: Stage,
    setup_draw: SetupDraw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    Flight(State),
    Arrival(ScreenLight),
}

pub struct FlightWork<'a> {
    pub clock: &'a mut frame::State,
    pub opening: &'a mut OpeningMusicState,
    pub scene: &'a Flight,
    pub bank: &'a MusicBank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    RoomBegun,
    HandedOn,
    Opening(OpeningCutRefusal),
    NoOwnerSet(render::NoOwnerSet),
}

impl Journey {
    pub const fn arrive_in(&mut self, light: ScreenLight) {
        self.stage = Stage::Arrival(light);
    }

    #[must_use]
    pub fn after_intro(intro: &super::intro::State) -> Option<Self> {
        if intro.intro.stage == scenes::intro::state::IntroStage::Done {
            Some(Self::start())
        } else {
            None
        }
    }

    #[must_use]
    pub fn start() -> Self {
        Self {
            stage: Stage::Flight(State::begins()),
            setup_draw: SetupDraw::Pending,
        }
    }

    #[must_use]
    pub fn resume_setup() -> Self {
        Self {
            setup_draw: SetupDraw::AlreadyDrawn,
            ..Self::start()
        }
    }

    #[must_use]
    pub fn pending_arrival(&self) -> Option<ScreenLight> {
        let Stage::Flight(flight) = &self.stage else {
            return None;
        };
        scenes::flight::hands_on(flight)
    }

    pub fn step(
        &mut self,
        FlightWork {
            clock,
            opening,
            scene,
            bank,
        }: FlightWork<'_>,
        cut: Cut,
    ) -> Result<Report, Fault> {
        let Stage::Flight(mut state) = self.stage else {
            return Err(Fault::RoomBegun);
        };
        let context = Self::flight_context(bank);
        let mut report = None;
        let flow = take_opening_cut(opening, Self::flight_timing(&cut), context, |work| {
            let music = flight_music(work).map_err(Fault::Opening)?;
            let finished = scene.step(&mut state, music).map_err(Fault::NoOwnerSet)?;
            Ok(OpeningWorkReport::from_flight(report.insert(finished)))
        })
        .map_err(crate::production::flight_admission::flight_fault)?;
        let draws = if flow.active == Mode::Arrival {
            let light = self.pending_arrival().ok_or(Fault::HandedOn)?;
            self.stage = Stage::Arrival(light);
            cut.work.has_begun()
        } else {
            self.stage = Stage::Flight(state);
            has_one_draw(report.as_ref()) && self.take_setup_draw() == SetupDraw::Pending
        };
        let random = if draws {
            frame::draw(clock.random)
        } else {
            clock.random
        };
        clock.advance(cut.finishing(), random);
        Ok(Report {
            scene: report,
            music: flow,
        })
    }

    const fn flight_context(bank: &MusicBank) -> OpeningMusicContext<'_> {
        OpeningMusicContext {
            bank,
            demo: DemoPlayback::Inactive,
        }
    }

    const fn flight_timing(cut: &Cut) -> OpeningCut {
        OpeningCut {
            recipient: OpeningRecipient::FlightToCeres,
            frames: cut.end,
            intro: IntroCutTiming::Ordinary,
            work: OpeningWorkTiming::AtFrameEnd,
            load: cut.load,
        }
    }

    const fn take_setup_draw(&mut self) -> SetupDraw {
        std::mem::replace(&mut self.setup_draw, SetupDraw::Pending)
    }
}

fn has_one_draw(report: Option<&FlightReport>) -> bool {
    matches!(report, Some(observed) if observed.random_draws == RandomDraws::One)
}

const fn flight_music(work: &OpeningSceneWork) -> Result<&sound::MusicReply, OpeningCutRefusal> {
    let OpeningSceneWork::Flight(music) = work else {
        return Err(OpeningCutRefusal::WrongReport);
    };
    Ok(music)
}

pub fn publish(video: &mut Video, report: &FlightReport) -> Result<(), Refusal> {
    let mut table=crate::exact::sprites::table::admit(video.batch.sprites.rules,&video.batch.oam)?;
    crate::exact::sprites::table::apply(&mut table,&report.sprite_frame,None)?;
    show(video,report,&table);
    Ok(())
}
pub(in crate::production) fn show(video:&mut Video,report:&FlightReport,table:&render::sprite::SpriteTable){
    video.batch.stage_oam(&crate::exact::sprites::table::encode(table,&video.batch.oam));
    video.batch.restart_sprites();
    video.upload_oam();
    crate::exact::encode::display::write_flight(&mut video.batch, report);
    video.commit_registers();
}

#[cfg(test)]
mod tests;
