mod census;

pub use census::Census;

use data::assets::{
    Ceres, Content, Looks, RoomGraphics, Rooms, Scenes, Screens, world::rooms::MAGNET_STAIRS_ROOM,
};

use data::assets::samus::{
    map as poses,
    motion::{Motion, PoseContent},
};
use std::num::Wrapping;
use types::Radius;

use crate::rom::{Lorom, Rom};
use crate::{
    actors, audio, blocks, countdown, discovery, explosion, flashback, flight, hud, intro,
    landing_site, map, playback, projectile, ridley_flyby, ridley_picture, ridley_ribs,
    ridley_warning, room_effects, samus, save_files, shaft, slope, start, tileset, world, zebes,
};

use crate::reader::{Refused, Why};

fn rooms(rom: Lorom<'_>) -> Result<Rooms, Refused> {
    let world = world::import(rom, &world::LOADED)?;
    Ok(Rooms {
        tilesets: tileset::import(rom, &world)?,
        world,
        actors: actors::import(rom)?,
        samus: samus::palettes::import(rom)?,
        slopes: slope::load(rom)?,
        reactions: blocks::load(rom)?,
    })
}

pub struct Places {
    pub census: Census,
    pub intro: intro::Places,
    pub projectile: projectile::Places,
    pub samus_poses: samus::rom_tables::records::Poses,
    pub samus_clips: samus::clips::ClipPlaces,
}

impl Places {
    #[must_use]
    pub fn room(at: data::room::RoomKey) -> Option<data::id::RoomId> {
        world::id(at)
    }

    #[must_use]
    pub fn room_key(id: data::id::RoomId) -> Option<data::room::RoomKey> {
        world::key(id)
    }

    #[must_use]
    pub fn doorway(at: crate::rom::RomAddress) -> Option<data::id::DoorwayId> {
        world::doorway(at)
    }

    #[must_use]
    pub fn doorway_pointer(id: data::id::DoorwayId) -> Option<u16> {
        world::doorway_pointer(id)
    }

    #[must_use]
    pub fn flight_letter(word: u16) -> Option<char> {
        flight::letter(word)
    }

    #[must_use]
    pub fn platform(source: crate::rom::RomAddress) -> Option<usize> {
        (0..2_usize).find(|&place| {
            let offset = u16::try_from(place).unwrap_or_default().wrapping_mul(4);
            source
                == crate::rom::RomAddress::new(
                    shaft::PLATFORM.bank,
                    shaft::PLATFORM.offset.wrapping_add(offset),
                )
        })
    }
}

fn motion(
    samus: &samus::Tables,
    rom: Lorom<'_>,
) -> Result<(Motion, samus::clips::ClipPlaces), Refused> {
    use samus::rom_tables::records::Shot;

    let poses = poses::MAP
        .iter()
        .map(|entry| {
            let definition = samus
                .poses
                .get(entry.id)
                .ok_or_else(|| Refused::new("selectable Samus pose", Why::Unknown))?;
            Ok(PoseContent {
                pose: entry.key,
                radius: Radius {
                    x: Wrapping(5),
                    y: Wrapping(u16::from(definition.y_radius)),
                },
                cannon_heading: match definition.shot {
                    Shot::Fires(direction) => Some(direction),
                    Shot::Withheld(_) => None,
                },
            })
        })
        .collect::<Result<_, Refused>>()?;
    let clips =
        samus::clips::Clips::from_lists(&samus.delays, &samus::rom_tables::animation::paces(rom)?)?;
    let (figures, paces, frames) = clips.into_content();
    Ok((
        Motion {
            poses,
            figures,
            paces,
        },
        frames,
    ))
}

pub fn content(image: &Rom) -> Result<(Content, Places), Refused> {
    let rom = image.lorom();
    let start = start::import(rom)?;
    let (intro, intro_places) = intro::import_with_places(rom)?;
    let projectile::Imported {
        content: projectiles,
        places: projectile,
    } = projectile::import(rom)?;
    let samus = samus::read_tables(rom)?;
    let (samus_motion, samus_clips) = motion(&samus, rom)?;
    let (samus_body, standing_samus) = samus::art_from_tables(&samus)?;
    let content = Content {
        rooms: rooms(rom)?,
        screens: Screens {
            hud: hud::load(rom)?,
            opening: start::hud(rom, &start)?
                .ok_or_else(|| Refused::new("opening HUD", Why::Unknown))?,
            maps: map::load(rom)?,
        },
        start,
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
        samus_motion,
        samus_graphics: samus.graphics,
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
            flight: flight::sprite_pictures(rom)?,
            clock: countdown::import(rom)?,
            shaft_vents: shaft::vent::import(rom)?,
            ridley: ridley_picture::import(rom)?,
            ridley_ribs: ridley_ribs::import(rom)?,
        },
    };
    Ok((
        content,
        Places {
            census: census::read(rom)?,
            intro: intro_places,
            projectile,
            samus_poses: samus.poses,
            samus_clips,
        },
    ))
}
