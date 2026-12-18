use super::played::{flight, front_end, room_video::EnemyStaging};
use super::{AdmissionFault, Identity, SavedProduction};
use crate::exact::save_files::Format;
use crate::state::video::{VRAM_WORDS, Video};
use scenes::flight::{
    Flight, FlightReport,
    state::{FlightStage, Scene},
};
use serde::{Deserialize, Serialize};

const FLIGHT_CONTENT: &[u8] = b"game.production.ceres-flight.content";
const FLIGHT_RULES: &[u8] = b"game.production.ceres-flight.rules";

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
    pub video: Box<Video>,
    pub cartridge: Option<front_end::Cartridge>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Rules {
    pub scene: scenes::flight::Rules,
    pub sprites: render::budget::Rules,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AdvanceFault {
    Journey(flight::Fault),
    Sprites(super::sprite_budget::Refusal),
}

pub struct Admission {
    scene: Flight,
    format: Format,
    identity: Identity,
}

impl Admission {
    pub fn new(scene: Scene, format: Format, rules: Rules) -> Result<Self, AdmissionFault> {
        let identity =
            Identity::in_domain((FLIGHT_CONTENT, FLIGHT_RULES), &(&scene, &format), &rules)?;
        Ok(Self {
            scene: Flight {
                scene,
                rules: rules.scene,
                sprite_budget: rules.sprites,
            },
            format,
            identity,
        })
    }

    #[must_use]
    pub const fn scene(&self) -> &Scene {
        &self.scene.scene
    }

    #[must_use]
    pub const fn format(&self) -> &Format {
        &self.format
    }

    pub fn advance(
        &self,
        state: &mut Continuation,
        work: Option<flight::WorkStart>,
        end: &flight::FrameEnd,
    ) -> Result<Option<FlightReport>, AdvanceFault> {
        let mut journey = state.journey;
        let report = journey
            .step(work, end, &self.scene)
            .map_err(AdvanceFault::Journey)?;
        if let Some(report) = &report {
            flight::publish(&mut state.video, report).map_err(AdvanceFault::Sprites)?;
        }
        state.journey = journey;
        Ok(report)
    }

    pub fn save(&self, state: &Continuation) -> Result<SavedProduction, canonical::EncodeError> {
        Ok(SavedProduction {
            state: canonical::try_to_bytes(state)?,
            selection: None,
            identity: self.identity,
        })
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<Continuation, AdmissionFault> {
        saved.identity.check_content(self.identity.content)?;
        saved.identity.check_rules(self.identity.rules)?;
        let state: Continuation =
            canonical::from_bytes(&saved.state).map_err(AdmissionFault::Checkpoint)?;
        self.validate(&state)?;
        Ok(state)
    }

    fn validate(&self, state: &Continuation) -> Result<(), AdmissionFault> {
        use canonical::DecodeError::Refused;

        if state.video.memory.vram.len() != VRAM_WORDS
            || matches!(state.journey.stage, flight::Stage::Arrival(_))
                && state.journey.arrival_waiting()
        {
            return Err(AdmissionFault::Checkpoint(Refused));
        }
        let flight::Stage::Flight(scene) = state.journey.stage else {
            return Ok(());
        };
        let art = self.scene();
        if matches!(scene.stage, FlightStage::Label(cursor) if art.label.showing(cursor).is_none())
            || matches!(scene.sprites.vortex.and_then(|vortex| vortex.cursor), Some(cursor) if art.vortex.showing(cursor).is_none())
        {
            return Err(AdmissionFault::Checkpoint(Refused));
        }
        Ok(())
    }
}
