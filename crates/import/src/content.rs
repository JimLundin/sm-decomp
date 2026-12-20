use data::assets::{
    Ceres, Content, Looks, RoomGraphics, Rooms, Scenes, Screens, world::rooms::MAGNET_STAIRS_ROOM,
};

use crate::rom::{Lorom, Rom};
use crate::{
    actors, audio, blocks, countdown, discovery, explosion, flashback, flight, hud, intro,
    landing_site, map, playback, projectile, ridley_flyby, ridley_picture, ridley_ribs,
    ridley_warning, room_effects, samus, save_files, shaft, slope, start, tileset, world, zebes,
};

use crate::reader::{Refused, Why};

fn rooms(rom: Lorom<'_>) -> Result<Rooms, Refused> {
    let world = world::import(rom, &world::LOADED)?;
    let starts = start::starts(rom)?;
    world::check_mounted_vents(&world, &starts)?;
    Ok(Rooms {
        starts,
        tilesets: tileset::import(rom, &world)?,
        world,
        actors: actors::import(rom)?,
        samus: samus::palettes::import(rom)?,
        slopes: slope::load(rom)?,
        reactions: blocks::load(rom)?,
    })
}

pub struct Places {
    pub intro: intro::Places,
    pub projectile: projectile::Places,
    pub samus_poses: samus::rom_tables::records::Poses,
    pub samus_clips: samus::clips::Clips,
    pub samus_graphics: data::dma::Graphics,
}

pub fn content(image: &Rom) -> Result<(Content, Places), Refused> {
    let rom = image.lorom();
    let rooms = rooms(rom)?;
    let station = rooms
        .starts
        .station_start()
        .ok_or_else(|| Refused::new("station start", Why::Unknown))?;
    let (intro, intro_places) = intro::import_with_places(rom)?;
    let projectile::Imported {
        content: projectiles,
        places: projectile,
    } = projectile::import(rom)?;
    let samus = samus::read_tables(rom)?;
    let paces = samus::rom_tables::animation::paces(rom)?;
    let (samus_body, standing_samus, samus_clips) = samus::art_from_tables(&samus, &paces)?;
    let content = Content {
        screens: Screens {
            hud: hud::load(rom)?,
            opening: start::hud(rom, station)?
                .ok_or_else(|| Refused::new("opening HUD", Why::Unknown))?,
            maps: map::load(rom)?,
        },
        start: start::import(rom)?,
        rooms,
        save: save_files::load(rom)?,
        scenes: Scenes {
            intro,
            intro_rooms: intro::room_cells(rom)?,
            flight: flight::import(rom)?,
            explosion: explosion::import(rom)?,
            zebes: zebes::import(rom)?,
            discovery: discovery::load(rom)?,
            flashback: flashback::load(rom)?,
            demo: playback::import(rom)?,
        },
        samus_body,
        standing_samus,
        ceres: Ceres {
            graphics: std::sync::Arc::new(RoomGraphics {
                standard: landing_site::import(rom)?,
                beam: start::beam_tiles(rom)?,
                shaft: shaft::import(rom)?,
                shaft_effects: countdown::shaft_effects(rom)?,
                shaft_raster: countdown::shaft_raster(rom)?,
                ridley_main_screen: countdown::ridley_main_screen(rom)?,
            }),
            wall_jump_dust: samus::dust::import(rom)?,
            shaft_burst: room_effects::shaft_burst(rom)?,
            flyby: ridley_flyby::import(rom)?,
            warning: ridley_warning::import(rom)?,
        },
        projectiles,
        intro_missile: projectile::import_intro_missile(rom)?,
        sound: audio::resident_ceres(image, MAGNET_STAIRS_ROOM)?,
        looks: Looks {
            depths: actors::drawing_depths(rom)?,
            clock: countdown::import(rom)?,
            shaft_vents: shaft::vent::import(rom)?,
            ridley: ridley_picture::import(rom)?,
            ridley_ribs: ridley_ribs::import(rom)?,
        },
    };
    Ok((
        content,
        Places {
            intro: intro_places,
            projectile,
            samus_poses: samus.poses,
            samus_clips,
            samus_graphics: samus.graphics,
        },
    ))
}
