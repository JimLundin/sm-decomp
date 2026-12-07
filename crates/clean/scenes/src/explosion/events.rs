use crate::explosion::state::{ArtSet, MapDrawing, SpacePalette, StationFlashStyle};
use render::colour_effects::ColourEffectRef;
use types::{Fixed, Pair};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationMusic {
    Stop,
    CeresMusicData,
    ZebesFlightSong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicDelay(pub u8);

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
    RequestMusic {
        request: StationMusic,
        delay: MusicDelay,
    },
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
