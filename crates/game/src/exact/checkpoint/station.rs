use crate::state::video::Oam;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use scenes::explosion::state::ExplosionState;
use scenes::explosion::{HandOn, StationState};
use scenes::zebes::content::SubtitleChoice;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use types::NamedStart;

#[derive(Serialize, Deserialize)]
struct Colours<Palette, Effects> {
    palette: Palette,
    effects: Effects,
}

#[derive(Serialize, Deserialize)]
struct StoredStation<Scene, Sprites, Palette, Effects> {
    scene: Scene,
    destination: NamedStart,
    health: player::health::State,
    subtitles: SubtitleChoice,
    oam: Sprites,
    colours: Colours<Palette, Effects>,
}

pub(crate) fn serialize<S: Serializer>(
    state: &StationState<player::health::State, Oam>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let carried = &state.carried;
    StoredStation {
        scene: &state.scene,
        destination: carried.destination,
        health: carried.health,
        subtitles: carried.subtitles,
        oam: &carried.sprites,
        colours: Colours {
            palette: carried.palette.as_ref(),
            effects: &state.places,
        },
    }
    .serialize(serializer)
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<StationState<player::health::State, Oam>, D::Error> {
    let StoredStation {
        scene,
        destination,
        health,
        subtitles,
        oam,
        colours,
    } = StoredStation::<ExplosionState, Oam, Palette, ColourEffectsState>::deserialize(
        deserializer,
    )?;
    Ok(StationState {
        scene,
        carried: HandOn {
            health,
            subtitles,
            palette: Box::new(colours.palette),
            sprites: oam,
            destination,
        },
        places: colours.effects,
    })
}
