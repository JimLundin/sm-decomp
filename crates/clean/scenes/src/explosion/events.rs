use crate::explosion::state::{ArtSet, MapDrawing, SpacePalette, StationFlashStyle};
use render::colour_effects::ColourEffectRef;
use sound::MusicRequest;
use types::{Fixed, Pair};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapRegion {
    Upper,
    Lower,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneEvent {
    InstallArt(ArtSet),
    ReplaceSpacePalette(SpacePalette),
    StopColourEffects,
    StartColourEffect(ColourEffectRef),
    RequestMusic(MusicRequest),
    StartStationFlash {
        style: StationFlashStyle,
        center: Pair<Fixed>,
    },
    InstallMapDrawing {
        drawing: MapDrawing,
        region: MapRegion,
    },
    BeginZebesFlight,
}
