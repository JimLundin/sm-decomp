use super::{
    actors, audio, countdown, discovery, explosion, flashback, flight, hud, intro, landing_site,
    playback, projectile, ridley_flyby, ridley_picture, ridley_ribs, ridley_warning, room_effects,
    samus, shaft, start, tilesets, world, zebes,
};
use crate::{blocks, dma, level::slope, map, save_files};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub rooms: Rooms,
    pub start: start::NewGame,
    pub save: save_files::Layout,
    pub screens: Screens,
    pub scenes: Scenes,
    pub samus_motion: samus::motion::Motion,
    pub samus_graphics: dma::Graphics,
    pub samus_body: samus::body::Body,
    pub standing_samus: samus::body::Standing,
    pub ceres: Ceres,
    pub projectiles: projectile::Content,
    pub intro_missile: projectile::IntroMissile,
    pub sound: audio::ResidentAudio,
    pub looks: Looks,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Rooms {
    pub world: world::World,
    pub tilesets: tilesets::Tilesets,
    pub actors: actors::Actors,
    pub samus: samus::palettes::SamusPalettes,
    pub slopes: slope::Slopes,
    pub reactions: blocks::Reactions,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Screens {
    pub hud: hud::HudPictures,
    pub opening: start::Hud,
    pub maps: map::AreaMaps,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Scenes {
    pub intro: intro::Scene,
    pub intro_rooms: intro::RoomCells,
    pub flight: flight::Scene,
    pub explosion: explosion::Station,
    pub zebes: zebes::Zebes,
    pub discovery: discovery::Scene,
    pub flashback: flashback::Scene,
    pub demo: playback::ScenePad,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Ceres {
    pub graphics: std::sync::Arc<RoomGraphics>,
    pub wall_jump_dust: samus::WallJumpDustArt,
    pub shaft_burst: room_effects::ShaftBurst,
    pub flyby: ridley_flyby::Flyby,
    pub warning: ridley_warning::Art,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Looks {
    pub flight: flight::SpritePictures,
    pub clock: countdown::Figures,
    pub shaft_vents: shaft::VentPictures,
    pub ridley: ridley_picture::Art,
    pub ridley_ribs: ridley_ribs::Art,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RoomGraphics {
    pub standard: landing_site::Graphics,
    pub beam: (dma::BusAddress, Vec<u16>),
    pub shaft: shaft::Shaft,
    pub shaft_effects: Vec<u16>,
    pub shaft_raster: [countdown::IndirectHdmaProgram; 3],
    pub ridley_main_screen: dma::DirectHdmaProgram,
}
