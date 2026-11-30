use types::colour_effects::ColourEffectRef;
use types::explosion::{ArtSet, MapDrawing, ScreenPoint, SpacePalette, StationFlashStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicRequest {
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
        request: MusicRequest,
        delay: MusicDelay,
    },
    StartStationFlash {
        style: StationFlashStyle,
        center: ScreenPoint,
    },
    InstallMapDrawing {
        drawing: MapDrawing,
        region: MapRegion,
    },
    BeginZebesFlight,
}
