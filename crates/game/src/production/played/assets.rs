//! A played run's content, admitted from its imported bundle.

use super::{Content, HudContent, shaft, warning};
use crate::production::room_loading::Rooms;
use crate::production::{AppearanceContent, MovementContent, ridley};
use crate::samus_appearance_bridge::{Clips, elevator};
use data::assets::played::Assets;
use world_doors::{COLOURS, ColourGroup};

/// The part of the bundle that does not admit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inadmissible(pub &'static str);

impl Content {
    /// Admit the bundle for a new game: its start room's area, and a new file's language.
    ///
    /// # Errors
    /// [`Inadmissible`] names the first part whose content is malformed.
    pub fn new_game(assets: &Assets) -> Result<Self, Inadmissible> {
        Self::admit(
            assets,
            start_area(assets)?,
            types::options::Language::English,
        )
    }

    /// Admit the bundle for a run in `area` whose file reads in `language`.
    ///
    /// # Errors
    /// [`Inadmissible`] names the first part whose content is malformed.
    pub fn admit(
        assets: &Assets,
        area: data::room::Area,
        language: types::options::Language,
    ) -> Result<Self, Inadmissible> {
        let hud = HudContent::admit(&assets.hud, &assets.maps).ok_or(Inadmissible("HUD"))?;
        let clips =
            Clips::import(&assets.delays, &assets.paces).map_err(|_| Inadmissible("her clips"))?;
        let rooms = rooms(assets);
        Ok(Self {
            clock_figures: Some(assets.countdown.clone()),
            standing: Some(
                elevator::Art::from_tables(
                    &assets.poses,
                    &assets.delays,
                    &assets.spritemaps,
                    &assets.samus_tiles.0,
                    assets.samus_tiles.1.clone(),
                )
                .map_err(|_| Inadmissible("her standing art"))?,
            ),
            shaft_track: Some(shaft::track(&assets.shaft)),
            shaft_overlay_art: Some(assets.shaft.clone()),
            wall_jump_dust_art: Some(assets.wall_jump_dust),
            shaft_vent_art: Some(assets.shaft_vents.clone()),
            shaft_burst_art: Some(shaft::BurstArt::new(assets.shaft_burst.clone())),
            shaft_effects: assets.shaft_effects.clone(),
            shaft_raster: Some(assets.shaft_raster),
            ridley_main_screen: Some(assets.ridley_main_screen),
            arrival_graphics: Some(assets.landing_site.clone()),
            arrival_beam_tiles: Some(assets.beam_tiles.clone()),
            arrival_overlay: Some(Box::new(assets.shaft.overlay)),
            movement: MovementContent::import(&assets.poses)
                .map_err(|_| Inadmissible("her poses"))?,
            appearance: AppearanceContent::import(&clips, &assets.samus_palettes)
                .ok_or(Inadmissible("her appearance"))?,
            samus_body_art: Some(assets.samus_body.clone()),
            samus_tiles: Some(assets.samus_tiles.clone()),
            colour_groups: colour_groups(),
            opening_hud: Some(
                super::hud::opening(&assets.opening_hud).ok_or(Inadmissible("opening HUD"))?,
            ),
            map: hud.map_of(area).ok_or(Inadmissible("her map"))?.clone(),
            hud: hud.pictures,
            new_game: assets.start,
            start_room: assets.start_room,
            ridley: ridley::content(&rooms.actors.ceres_ridley, &assets.flyby)
                .map_err(|ridley::ColourFault| Inadmissible("Ceres Ridley"))?,
            ridley_ribs_art: Some(assets.ridley_ribs.clone()),
            warning: warning::Content::new(assets.warning.clone(), language),
            ridley_picture: Some(assets.ridley_picture.clone()),
            tail_worth: samus_health::WholeEnergy::new(rooms.actors.ceres_tail_worth)
                .ok_or(Inadmissible("Ceres Ridley's tail's worth"))?,
            rooms,
        })
    }
}

/// The area of the bundle's new-game start room.
///
/// # Errors
/// [`Inadmissible`] when the world lacks the start room.
pub fn start_area(assets: &Assets) -> Result<data::room::Area, Inadmissible> {
    assets
        .world
        .room(assets.start_room)
        .map(|start| start.place.area)
        .ok_or(Inadmissible("new game's room"))
}

/// The rooms, tilesets and colours a played run's passages load.
#[must_use]
pub fn rooms(assets: &Assets) -> Rooms {
    Rooms {
        world: assets.world.clone(),
        tilesets: assets.tilesets.clone(),
        actors: assets.actors.clone(),
        samus: assets.samus_palettes.clone(),
        slopes: assets.slopes.clone(),
    }
}

/// The doors' colour groups, by colour index: which colours the passage lights, which belong
/// to the HUD's icons, the escape timer and the visor, and the rest.
#[must_use]
pub fn colour_groups() -> [ColourGroup; COLOURS] {
    std::array::from_fn(|index| match index {
        9 | 10 | 13 | 14 | 17..=19 | 29 => ColourGroup::Lit,
        20..=23 | 28 => ColourGroup::Icon,
        209 | 210 | 212 | 221 => ColourGroup::Timer,
        196 => ColourGroup::Visor,
        _ => ColourGroup::Other,
    })
}
