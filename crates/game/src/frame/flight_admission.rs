use super::played::{flight, front_end, room_video::EnemyStaging};
use super::{
    AdmissionFault, Content, Production, ProductionFault, ProductionRules, SceneContent,
    SceneFrame, SceneOutputs, Unsupported, systems,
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

impl Continuation {
    #[must_use]
    fn after_intro(
        front: &front_end::State,
        handoff: &flow::modes::HandOn<()>,
        cartridge: &front_end::Cartridge,
        screens: [types::ScreenKind; tilemap::SCREEN_COUNT],
    ) -> Option<(Self, types::save_files::ControlBindings)> {
        if handoff.owner != front_end::Mode::FlightToCeres {
            return None;
        }
        let front_end::State::Screens(front_end::Screens {
            screen: front_end::Screen::Intro(intro),
            enemy_staging,
            ..
        }) = front
        else {
            return None;
        };
        let journey = flight::Journey::after_intro(&intro.scene)?;
        let arrival = ArrivalCarry {
            screens,
            play_time: cartridge.started()?.profile.play_time,
            language: intro.actors.entry.settings.language,
            health: intro.actors.rooms.as_ref()?.actor.health,
            enemy_staging: Some(*enemy_staging),
            quake: super::played::quake::AT_ARRIVAL,
        };
        Some((Self { journey, arrival }, *intro.actors.buttons()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rules {
    pub scene: scenes::flight::Rules,
    pub sprites: render::budget::Rules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceFault {
    Checkpoint,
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
    pub const fn scene(&self) -> &Scene {
        &self.flight.scene
    }

    #[must_use]
    pub const fn format(&self) -> &Format {
        &self.format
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

        if !Video::has_valid_image(video)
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

impl Production {
    pub fn enter_flight(
        &mut self,
        handoff: &flow::modes::HandOn<()>,
        screens: [types::ScreenKind; tilemap::SCREEN_COUNT],
        flight: Arc<CheckpointContent>,
    ) -> Result<types::save_files::ControlBindings, AdmissionFault> {
        let Some(SceneContent::FrontEnd(opening)) = &self.context.content.scene else {
            return Err(AdmissionFault::WrongScope);
        };
        systems::check_scope(self.selection, systems::scene_selection())?;
        if opening.format != flight.format {
            return Err(AdmissionFault::WrongScope);
        }
        let (owners, buttons) = Continuation::after_intro(
            self.front_end().ok_or(AdmissionFault::WrongScope)?,
            handoff,
            self.state
                .cartridge
                .as_deref()
                .ok_or(AdmissionFault::WrongScope)?,
            screens,
        )
        .ok_or(AdmissionFault::WrongScope)?;
        let mut world = self.state.clone();
        world.mode = Some(crate::ModeState::CeresFlight(Box::new(owners)));
        let rules = ProductionRules {
            front_end: None,
            ceres_flight: Some(flight.rules()),
            ..self.context.rules.clone()
        };
        let content = Content {
            scene: Some(SceneContent::CeresFlight(flight)),
            ..self.context.content.clone()
        };
        *self = Self::admit((world, self.selection), content, rules)?;
        Ok(buttons)
    }

    pub fn seed_flight(
        owners: Continuation,
        clock: super::played::frame::State,
        flight: Arc<CheckpointContent>,
    ) -> Result<Self, AdmissionFault> {
        let rules = ProductionRules {
            ceres_flight: Some(flight.rules()),
            ..ProductionRules::default()
        };
        Self::admit_scene_state(
            crate::State {
                mode: Some(crate::ModeState::CeresFlight(Box::new(owners))),
                video: Some(super::played::room_video::RoomVideo::default().video.into()),
                frame_clock: Some(clock),
                ..crate::State::default()
            },
            SceneContent::CeresFlight(flight),
            rules,
        )
    }

    #[must_use]
    pub fn flight(&self) -> Option<&Continuation> {
        let crate::ModeState::CeresFlight(state) = self.state.mode.as_ref()? else {
            return None;
        };
        Some(state)
    }

    pub fn advance_flight(&mut self, cut: Cut<'_>) -> Result<Option<FlightReport>, AdvanceFault> {
        let output = match self.advance(SceneFrame::CeresFlight(cut).into()) {
            Ok(output) => output,
            Err(ProductionFault::Unsupported(Unsupported::CeresFlight(fault))) => {
                return Err(fault);
            }
            Err(_) => return Err(AdvanceFault::Checkpoint),
        };
        let Some(SceneOutputs::CeresFlight(report)) = output.scene else {
            return Err(AdvanceFault::Checkpoint);
        };
        Ok(report.map(|report| *report))
    }
}
