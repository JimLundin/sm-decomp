//! The played run's content in one bundle, imported from the player's ROM.

use data::assets::played::Assets;
use data::rom::Rom;

/// The part of the bundle that did not import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Missing(pub &'static str);

/// Import everything a played run reads.
///
/// # Errors
/// [`Missing`] names the first part the ROM does not hold.
pub fn assets(rom: &Rom) -> Result<Assets, Missing> {
    let rom = rom.lorom();
    let start = crate::start::import(rom).map_err(|_| Missing("new game's start"))?;
    let world = crate::world::import(rom, &crate::world::LOADED).map_err(|_| Missing("rooms"))?;
    let poses = data::pose::Poses::load(rom).map_err(|_| Missing("poses"))?;
    let delays = data::pose::animation::AnimationDelays::load(rom, &poses)
        .map_err(|_| Missing("animation clips"))?;
    Ok(Assets {
        opening_hud: crate::start::hud(rom, &start).map_err(|_| Missing("opening HUD"))?,
        start_room: crate::world::id(start.room).ok_or(Missing("new game's room"))?,
        start,
        tilesets: crate::tileset::import(rom, &world).map_err(|_| Missing("tilesets"))?,
        world,
        actors: crate::actors::import(rom).map_err(|_| Missing("actors"))?,
        samus_palettes: crate::samus::palettes::import(rom).map_err(|_| Missing("her palettes"))?,
        slopes: data::level::slope::Slopes::load(rom).map_err(|_| Missing("slopes"))?,
        paces: data::pose::animation::RunPaces::load(rom).map_err(|_| Missing("run paces"))?,
        spritemaps: data::pose::spritemap::SamusSpritemaps::load(rom)
            .map_err(|_| Missing("her sprite maps"))?,
        samus_tiles: crate::samus::tile_uploads(rom).map_err(|_| Missing("her tiles"))?,
        poses,
        delays,
        samus_body: crate::samus::import(rom).map_err(|_| Missing("her body art"))?,
        wall_jump_dust: crate::samus::dust::import(rom).map_err(|_| Missing("wall-jump dust"))?,
        hud: data::hud::HudPictures::load(rom).map_err(|_| Missing("HUD pictures"))?,
        maps: data::map::AreaMaps::load(rom).map_err(|_| Missing("area maps"))?,
        flyby: crate::ridley_flyby::import(rom).map_err(|_| Missing("Ridley's flyby"))?,
        ridley_picture: crate::ridley_picture::import(rom)
            .map_err(|_| Missing("Ridley's sprite maps"))?,
        ridley_ribs: crate::ridley_ribs::import(rom).map_err(|_| Missing("Ridley's ribs"))?,
        warning: crate::ridley_warning::import(rom).map_err(|_| Missing("warning art"))?,
        countdown: crate::countdown::import(rom).map_err(|_| Missing("countdown figures"))?,
        shaft: crate::shaft::import(rom).map_err(|_| Missing("escape shaft"))?,
        shaft_vents: crate::shaft::vent::import(rom).map_err(|_| Missing("shaft vents"))?,
        shaft_burst: crate::room_effects::shaft_burst(rom).map_err(|_| Missing("shaft burst"))?,
        shaft_effects: crate::countdown::shaft_effects(rom)
            .map_err(|_| Missing("shaft effects"))?,
        shaft_raster: crate::countdown::shaft_raster(rom).map_err(|_| Missing("shaft raster"))?,
        ridley_main_screen: crate::countdown::ridley_main_screen(rom)
            .map_err(|_| Missing("Ridley's main-screen raster"))?,
        landing_site: crate::landing_site::import(rom).map_err(|_| Missing("standard graphics"))?,
        beam_tiles: crate::start::beam_tiles(rom).map_err(|_| Missing("beam tiles"))?,
    })
}
