//! Everything a played run reads, imported together.
//!
//! The new game's start, the rooms and their actors, her poses and art, the HUD and its maps,
//! the station's art and its rooms' effects. Verify and the application admit the same bundle.

use crate::assets::{
    actors, countdown, landing_site, ridley_flyby, ridley_picture, ridley_ribs, ridley_warning,
    room_effects, samus, shaft, start, tilesets, world,
};
use crate::dma::{BusAddress, DirectHdmaProgram};
use crate::level::slope::Slopes;
use crate::pose::Poses;
use crate::pose::animation::{AnimationDelays, RunPaces};
use crate::pose::spritemap::SamusSpritemaps;
use crate::pose::tiles::{Graphics, SamusTiles};

/// The played run's content, in our own formats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assets {
    /// Where a new game starts.
    pub start: start::NewGame,
    /// The room a new game starts in.
    pub start_room: crate::id::RoomId,
    /// The status bar and mini-map window a new game's first room publishes.
    pub opening_hud: start::Hud,
    /// The rooms a played run passes through.
    pub world: world::World,
    /// Their tilesets.
    pub tilesets: tilesets::Tilesets,
    /// The actors the rooms place.
    pub actors: actors::Actors,
    /// Her suits' colours.
    pub samus_palettes: samus::palettes::SamusPalettes,
    /// The slopes' shapes.
    pub slopes: Slopes,
    /// Her poses.
    pub poses: Poses,
    /// Her animation's steps.
    pub delays: AnimationDelays,
    /// Her run's paces.
    pub paces: RunPaces,
    /// Her sprite maps.
    pub spritemaps: SamusSpritemaps,
    /// Her tiles and the graphics they read.
    pub samus_tiles: (SamusTiles, Graphics),
    /// Her ordinary body maps.
    pub samus_body: samus::SamusAssets,
    /// The wall-jump dust.
    pub wall_jump_dust: samus::WallJumpDustArt,
    /// The HUD's pictures.
    pub hud: crate::hud::HudPictures,
    /// Each area's map.
    pub maps: crate::map::AreaMaps,
    /// Ridley's flyby.
    pub flyby: ridley_flyby::Flyby,
    /// Ridley's and the baby's sprite maps.
    pub ridley_picture: ridley_picture::Art,
    /// Ridley's ribs.
    pub ridley_ribs: ridley_ribs::Art,
    /// The evacuation warning.
    pub warning: ridley_warning::Art,
    /// The escape countdown's figures.
    pub countdown: countdown::Figures,
    /// The escape shaft's overlay, tilt and art.
    pub shaft: shaft::Shaft,
    /// The shaft's vents.
    pub shaft_vents: shaft::VentPictures,
    /// The shaft's bursts.
    pub shaft_burst: room_effects::ShaftBurst,
    /// The escape shaft's effects tilemap.
    pub shaft_effects: Vec<u16>,
    /// The escape shaft's haze, mode split and HUD scroll.
    pub shaft_raster: [countdown::IndirectHdmaProgram; 3],
    /// Ridley's room's main-screen raster.
    pub ridley_main_screen: DirectHdmaProgram,
    /// The standard background and object graphics a room loads.
    pub landing_site: landing_site::Graphics,
    /// A new game's beam tiles and their cartridge source.
    pub beam_tiles: (BusAddress, Vec<u16>),
}
