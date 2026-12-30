use crate::state::video::Oam;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use scenes::explosion::state::ExplosionState;
use scenes::explosion::{HandOn, StationState};
use scenes::zebes::content::SubtitleChoice;
use serde::{Deserialize, Serialize, Serializer};
use types::NamedStart;

#[derive(Serialize, Deserialize)]
pub(crate) struct Colours<Palette, Effects> {
    palette: Palette,
    effects: Effects,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct StoredStation<Scene, Sprites, Palette, Effects> {
    scene: Scene,
    destination: NamedStart,
    health: player::health::State,
    subtitles: SubtitleChoice,
    oam: Sprites,
    colours: Colours<Palette, Effects>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SavedState<Station> {
    model: Station,
}

impl Serialize for crate::production::played::explosion::State {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let state = &self.model;
        let carried = &state.carried;
        SavedState {
            model: StoredStation {
                scene: &state.scene,
                destination: carried.destination,
                health: carried.health,
                subtitles: carried.subtitles,
                oam: &carried.sprites,
                colours: Colours {
                    palette: carried.palette.as_ref(),
                    effects: &state.places,
                },
            },
        }
        .serialize(serializer)
    }
}

impl From<SavedState<StoredStation<ExplosionState, Oam, Palette, ColourEffectsState>>>
    for crate::production::played::explosion::State
{
    fn from(
        SavedState {
            model:
                StoredStation {
                    scene,
                    destination,
                    health,
                    subtitles,
                    oam,
                    colours,
                },
        }: SavedState<StoredStation<ExplosionState, Oam, Palette, ColourEffectsState>>,
    ) -> Self {
        Self {
            model: StationState {
                scene,
                carried: HandOn {
                    health,
                    subtitles,
                    palette: Box::new(colours.palette),
                    sprites: oam,
                    destination,
                },
                places: colours.effects,
            },
        }
    }
}
