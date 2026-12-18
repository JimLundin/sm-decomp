use super::played::{flight, front_end, room_video::EnemyStaging};
use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionRules,
    SavedProduction, SceneContent, Selection, System,
};
use crate::exact::save_files::Format;
use crate::state::video::Video;
use scenes::flight::{
    Flight, FlightReport,
    state::{FlightStage, Scene},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrivalCarry {
    #[serde(with = "serde_big_array::BigArray")]
    pub screens: [types::ScreenKind; tilemap::SCREEN_COUNT],
    pub play_time: types::PlayTime,
    pub language: types::options::Language,
    pub health: player::health::State,
    pub quake: effects::quake::State,
    pub enemy_staging: Option<EnemyStaging>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Continuation {
    pub journey: flight::Journey,
    pub arrival: ArrivalCarry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rules {
    pub scene: scenes::flight::Rules,
    pub sprites: render::budget::Rules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceFault {
    Journey(flight::Fault),
    Sprites(super::sprite_budget::Refusal),
    Cartridge(front_end::Fault),
}

#[derive(Clone, Copy, Debug)]
pub struct Cut<'a> {
    pub work: Option<flight::WorkStart>,
    pub end: &'a flight::FrameEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointContent {
    flight: Flight,
    format: Format,
}

impl Serialize for CheckpointContent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (&self.flight.scene, &self.format).serialize(serializer)
    }
}

impl CheckpointContent {
    #[must_use]
    pub const fn new(scene: Scene, format: Format, rules: Rules) -> Self {
        Self {
            flight: Flight {
                scene,
                rules: rules.scene,
                sprite_budget: rules.sprites,
            },
            format,
        }
    }

    #[must_use]
    pub const fn rules(&self) -> Rules {
        Rules {
            scene: self.flight.rules,
            sprites: self.flight.sprite_budget,
        }
    }

    pub(super) fn advance(
        &self,
        (state, video, cartridge, clock): (
            &mut Continuation,
            &mut Video,
            Option<&mut front_end::Cartridge>,
            &mut super::played::frame::State,
        ),
        cut: Cut<'_>,
    ) -> Result<Option<FlightReport>, AdvanceFault> {
        let mut journey = state.journey;
        let mut next_clock = *clock;
        let report = journey
            .step(&mut next_clock, (cut.work, cut.end), &self.flight)
            .map_err(AdvanceFault::Journey)?;
        let mut candidate = cartridge.as_deref().cloned();
        if let Some(cartridge) = &mut candidate {
            let end = match cut.end {
                flight::FrameEnd::Finished(_) => scenes::cut::CutEnd::Finished,
                flight::FrameEnd::Lagged => scenes::cut::CutEnd::Unfinished,
            };
            cartridge
                .frame_end(
                    &self.format,
                    save_work(state.journey.stage, journey.stage),
                    end,
                )
                .map_err(AdvanceFault::Cartridge)?;
        }
        if let Some(report) = &report {
            flight::publish(video, report).map_err(AdvanceFault::Sprites)?;
        }
        state.journey = journey;
        *clock = next_clock;
        if let Some((cartridge, candidate)) = cartridge.zip(candidate) {
            *cartridge = candidate;
        }
        Ok(report)
    }

    pub(super) fn validate(
        &self,
        state: &Continuation,
        video: Option<&Video>,
    ) -> Result<(), AdmissionFault> {
        use canonical::DecodeError::Refused;

        if !matches!(video, Some(video) if video.has_vram())
            || matches!(state.journey.stage, flight::Stage::Arrival(_))
                && state.journey.arrival_waiting()
        {
            return Err(AdmissionFault::Checkpoint(Refused));
        }
        let flight::Stage::Flight(scene) = state.journey.stage else {
            return Ok(());
        };
        let art = &self.flight.scene;
        if matches!(scene.stage, FlightStage::Label(cursor) if art.label.showing(cursor).is_none())
            || matches!(scene.sprites.vortex.and_then(|vortex| vortex.cursor), Some(cursor) if art.vortex.showing(cursor).is_none())
        {
            return Err(AdmissionFault::Checkpoint(Refused));
        }
        Ok(())
    }
}

#[must_use]
pub const fn save_work(before: flight::Stage, after: flight::Stage) -> ::save_files::FrameOfWork {
    use ::save_files::{FlightFrame, FrameOfWork};
    use flight::Stage;

    match (before, after) {
        (Stage::Flight(_), Stage::Arrival(_)) => FrameOfWork::Flight(FlightFrame::HandsOn),
        (Stage::Flight(_), Stage::Flight(_)) => FrameOfWork::Flight(FlightFrame::Continues),
        (Stage::Arrival(_), _) => FrameOfWork::Arrival,
    }
}

pub type FlightSnapshot = (
    Continuation,
    Box<Video>,
    Option<Box<front_end::Cartridge>>,
    super::played::frame::State,
);

pub struct Admission {
    content: Arc<CheckpointContent>,
    identity: Identity,
}

impl Admission {
    pub fn new(scene: Scene, format: Format, rules: Rules) -> Result<Self, AdmissionFault> {
        let content = Arc::new(CheckpointContent::new(scene, format, rules));
        let identity = Identity::new(
            &context_content(Arc::clone(&content)),
            &context_rules(rules),
        )?;
        Ok(Self { content, identity })
    }

    #[must_use]
    pub fn scene(&self) -> &Scene {
        &self.content.flight.scene
    }

    #[must_use]
    pub fn format(&self) -> &Format {
        &self.content.format
    }

    pub fn advance(
        &self,
        (state, video, cartridge, clock): (
            &mut Continuation,
            &mut Video,
            Option<&mut front_end::Cartridge>,
            &mut super::played::frame::State,
        ),
        work: Option<flight::WorkStart>,
        end: &flight::FrameEnd,
    ) -> Result<Option<FlightReport>, AdvanceFault> {
        self.content
            .advance((state, video, cartridge, clock), Cut { work, end })
    }

    pub fn save(
        &self,
        state: &Continuation,
        (video, cartridge, clock): (
            &Video,
            Option<&front_end::Cartridge>,
            super::played::frame::State,
        ),
    ) -> Result<SavedProduction, canonical::EncodeError> {
        SavedProduction::for_scene(
            &crate::State {
                mode: Some(crate::ModeState::CeresFlight(Box::new(state.clone()))),
                video: Some(Box::new(video.clone()).into()),
                cartridge: cartridge.cloned().map(Box::new),
                frame_clock: Some(clock),
                ..crate::State::default()
            },
            self.identity,
        )
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<FlightSnapshot, AdmissionFault> {
        if saved.selection != Selection::from_fn(|system| system == System::Scene) {
            return Err(AdmissionFault::WrongScope);
        }
        let context = Context {
            content: context_content(Arc::clone(&self.content)),
            rules: context_rules(self.content.rules()),
            identity: self.identity,
        };
        let world = Production::restore_admitted(saved, &context)?;
        let Some(crate::ModeState::CeresFlight(state)) = world.mode else {
            return Err(AdmissionFault::WrongScope);
        };
        Ok((
            *state,
            world
                .video
                .and_then(crate::VideoState::into_platform)
                .ok_or(AdmissionFault::WrongScope)?,
            world.cartridge,
            world.frame_clock.ok_or(AdmissionFault::WrongScope)?,
        ))
    }
}

fn context_content(content: Arc<CheckpointContent>) -> ProductionContent {
    Content {
        scene: Some(SceneContent::CeresFlight(content)),
        ..Content::default()
    }
}

fn context_rules(rules: Rules) -> ProductionRules {
    ProductionRules {
        ceres_flight: Some(rules),
        ..ProductionRules::default()
    }
}
