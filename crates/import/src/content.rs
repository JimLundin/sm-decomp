use crate::dma::RomWords;
use data::assets::samus::body::StandingStripId;
use data::assets::{
    Ceres, Content, Looks, RoomGraphics, Rooms, Scenes, Screens, world::rooms::MAGNET_STAIRS_ROOM,
};
use std::collections::BTreeMap;

use crate::rom::{Lorom, Rom};
use crate::{
    actors, audio, blocks, countdown, discovery, explosion, flashback, flight, hud, intro,
    landing_site, map, playback, projectile, ridley_flyby, ridley_picture, ridley_ribs,
    ridley_warning, room_effects, samus, save_files, shaft, slope, start, tileset, world, zebes,
};

use crate::reader::{Refused, Why};

fn required_station(rooms: &Rooms) -> Result<&data::assets::start::StartPlace, Refused> {
    rooms
        .starts
        .station_start()
        .ok_or_else(|| Refused::new("station start", Why::Unknown))
}

fn check_cartridge(rooms: &Rooms) -> Result<(), Refused> {
    world::check_cartridge(&rooms.world)?;
    for id in actors::species_ids() {
        let _ = rooms
            .actors
            .species(id)
            .ok_or_else(|| Refused::new(&format!("species {}", id.0), Why::Unknown))?;
    }
    for id in tileset::TILESETS {
        let _ = rooms
            .tilesets
            .get(id)
            .ok_or_else(|| Refused::new(&format!("tileset {}", id.0), Why::Unknown))?;
    }
    Ok(())
}

impl Lorom<'_> {
    fn rooms(self) -> Result<Rooms, Refused> {
        let world = world::import(self, &world::LOADED)?;
        let starts = start::starts(self)?;
        world::check_mounted_vents(&world, &starts)?;
        Ok(Rooms {
            starts,
            tilesets: tileset::import(self, &world)?,
            world,
            actors: actors::import(self)?,
            samus: samus::palettes::import(self)?,
            slopes: slope::load(self)?,
            reactions: blocks::load(self)?,
        })
    }

    fn screens(self, station: &data::assets::start::StartPlace) -> Result<Screens, Refused> {
        Ok(Screens {
            hud: hud::load(self)?,
            opening: start::hud(self, station)?
                .ok_or_else(|| Refused::new("opening HUD", Why::Unknown))?,
            maps: map::load(self)?,
        })
    }

    fn scenes(self, intro: data::assets::intro::Scene) -> Result<Scenes, Refused> {
        Ok(Scenes {
            intro,
            intro_rooms: intro::room_cells(self)?,
            flight: flight::content(self)?,
            explosion: explosion::import(self)?,
            zebes: zebes::import(self)?,
            discovery: discovery::load(self)?,
            flashback: flashback::load(self)?,
            demo: playback::import(self)?,
        })
    }

    fn ceres(self) -> Result<Ceres, Refused> {
        Ok(Ceres {
            graphics: RoomGraphics {
                standard: landing_site::import(self)?,
                beam: start::beam_tiles(self)?,
                shaft: shaft::import(self)?,
                shaft_effects: countdown::shaft_effects(self)?,
            },
            wall_jump_dust: samus::dust::import(self)?,
            shaft_burst: room_effects::shaft_burst(self)?,
            flyby: ridley_flyby::import(self)?,
            warning: ridley_warning::import(self)?,
        })
    }

    fn looks(self) -> Result<Looks, Refused> {
        Ok(Looks {
            depths: actors::drawing_depths(self)?,
            clock: countdown::import(self)?,
            door_program: actors::door_program(self)?,
            overlay_program: shaft::overlay_program(self)?,
            pad_program: shaft::pad_program(self)?,
            shaft_vents: shaft::vent::import(self)?,
            ridley: ridley_picture::import(self)?,
            ridley_ribs: ridley_ribs::import(self)?,
        })
    }
}

pub struct ImportedContent {
    pub content: Content,
    pub places: Places,
}

pub struct Places {
    pub intro: intro::Places,
    pub projectile: projectile::Places,
    pub samus_poses: samus::rom_tables::records::Poses,
    pub samus_clips: samus::clips::Clips,
    pub samus_sources: Vec<crate::rom::RomAddress>,
    pub samus_standing_sources: BTreeMap<StandingStripId, RomWords>,
    pub samus_tile_pointers: Vec<u16>,
}

struct SamusSourceParts {
    poses: samus::rom_tables::records::Poses,
    tiles: samus::rom_tables::records::tiles::SamusTiles,
    clips: samus::clips::Clips,
    standing: BTreeMap<StandingStripId, RomWords>,
}

impl Places {
    fn imported(
        intro: intro::Places,
        projectile: projectile::Places,
        samus: SamusSourceParts,
    ) -> Self {
        Self {
            intro,
            projectile,
            samus_poses: samus.poses,
            samus_clips: samus.clips,
            samus_sources: samus
                .tiles
                .definitions()
                .iter()
                .map(|entry| entry.source)
                .collect(),
            samus_standing_sources: samus.standing,
            samus_tile_pointers: samus.tiles.into_pointers(),
        }
    }
}

pub fn content(image: &Rom) -> Result<ImportedContent, Refused> {
    let rom = image.lorom();
    let rooms = rom.rooms()?;
    check_cartridge(&rooms)?;
    let station = required_station(&rooms)?;
    let placed_intro = intro::import_with_places(rom)?;
    let projectile::Imported { content, places } = projectile::import(rom)?;
    let samus = samus::read_tables(rom)?;
    let paces = samus::rom_tables::animation::paces(rom)?;
    let samus_art = samus::art_from_tables(&samus, &paces)?;
    let assets = Content {
        screens: rom.screens(station)?,
        start: start::import(rom)?,
        rooms,
        save: save_files::load(rom)?,
        scenes: rom.scenes(placed_intro.scene)?,
        samus_body: samus_art.body,
        samus_poses: samus::pose_content(&samus.poses)?,
        standing_samus: samus_art.standing,
        ceres: rom.ceres()?,
        projectiles: content,
        intro_missile: projectile::import_intro_missile(rom)?,
        sound: audio::resident_ceres(image, MAGNET_STAIRS_ROOM)?,
        looks: rom.looks()?,
    };
    assets
        .validate()
        .map_err(|why| Refused::new(&format!("content {why:?}"), Why::Layout))?;
    let samus_sources = SamusSourceParts {
        poses: samus.poses,
        tiles: samus.tiles,
        clips: samus_art.clips,
        standing: samus_art.standing_sources,
    };
    Ok(ImportedContent {
        content: assets,
        places: Places::imported(placed_intro.places, places, samus_sources),
    })
}

#[cfg(test)]
mod tests;
