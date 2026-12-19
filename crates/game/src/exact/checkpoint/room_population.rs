use actors::SupplementaryActors;
use actors::bosses::ridley::CeresRidley;
use actors::clock::ActorClock;
use actors::population::roster::StationActors;
use actors::population::stage::Stage;
use actors::shaft::pad::PadAndCover;
use actors::vent::Vent;
use actors::warning::state::WarningState;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::production::played::{shaft::EscapeShaft, station::State};

#[derive(Serialize, Deserialize)]
struct StoredStation<Actors, Vents, Cover, Shaft, Ridley, Warning, Population> {
    actors: Actors,
    vents: Vents,
    pad_and_cover: Cover,
    escape_shaft: Shaft,
    ridley: Ridley,
    ridley_clock: ActorClock,
    warning: Warning,
    stage: StoredStage<Population>,
}

#[derive(Serialize, Deserialize)]
enum StoredStage<Population> {
    Calm,
    Escape,
    Getaway,
    WithPopulationV1 {
        stage: Stage,
        supplementary: Population,
    },
}

impl Serialize for State {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let stage = if self.supplementary.occupants().next().is_some() {
            StoredStage::WithPopulationV1 {
                stage: self.stage,
                supplementary: &self.supplementary,
            }
        } else {
            match self.stage {
                Stage::Calm => StoredStage::Calm,
                Stage::Escape => StoredStage::Escape,
                Stage::Getaway => StoredStage::Getaway,
            }
        };
        StoredStation {
            actors: &self.actors,
            vents: &self.vents,
            pad_and_cover: &self.pad_and_cover,
            escape_shaft: &self.escape_shaft,
            ridley: &self.ridley,
            ridley_clock: self.ridley_clock,
            warning: &self.warning,
            stage,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for State {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        type Stored = StoredStation<
            StationActors,
            Vec<Vent>,
            PadAndCover,
            Option<EscapeShaft>,
            Option<CeresRidley>,
            Option<WarningState>,
            SupplementaryActors,
        >;
        let stored = Stored::deserialize(deserializer)?;
        let (stage, supplementary) = match stored.stage {
            StoredStage::Calm => (Stage::Calm, SupplementaryActors::empty()),
            StoredStage::Escape => (Stage::Escape, SupplementaryActors::empty()),
            StoredStage::Getaway => (Stage::Getaway, SupplementaryActors::empty()),
            StoredStage::WithPopulationV1 {
                stage,
                supplementary,
            } => (stage, supplementary),
        };
        Ok(Self {
            actors: stored.actors,
            supplementary,
            vents: stored.vents,
            pad_and_cover: stored.pad_and_cover,
            escape_shaft: stored.escape_shaft,
            ridley: stored.ridley,
            ridley_clock: stored.ridley_clock,
            warning: stored.warning,
            stage,
        })
    }
}
