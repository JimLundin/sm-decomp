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
    pub samus_sources: std::sync::Arc<[data::dma::GraphicsRef]>,
    pub samus_standing_sources: data::dma::StandingStripSources,
    pub samus_tile_pointers: Vec<u16>,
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
    let samus_art = samus::art_from_tables(&samus, &paces)?;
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
        samus_body: samus_art.body,
        samus_poses: samus::pose_content(&samus.poses)?,
        standing_samus: samus_art.standing,
        ceres: Ceres {
            graphics: std::sync::Arc::new(RoomGraphics {
                standard: landing_site::import(rom)?,
                beam: start::beam_tiles(rom)?,
                shaft: shaft::import(rom)?,
                shaft_effects: countdown::shaft_effects(rom)?,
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
            door_program: actors::door_program(rom)?,
            overlay_program: shaft::overlay_program(rom)?,
            pad_program: shaft::pad_program(rom)?,
            shaft_vents: shaft::vent::import(rom)?,
            ridley: ridley_picture::import(rom)?,
            ridley_ribs: ridley_ribs::import(rom)?,
        },
    };
    content
        .validate()
        .map_err(|why| Refused::new(&format!("content {why:?}"), Why::Layout))?;
    Ok((
        content,
        Places {
            intro: intro_places,
            projectile,
            samus_poses: samus.poses,
            samus_clips: samus_art.clips,
            samus_sources: samus
                .tiles
                .definitions()
                .iter()
                .map(|entry| entry.source)
                .collect(),
            samus_standing_sources: samus_art.standing_sources,
            samus_tile_pointers: samus.tiles.into_pointers(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::content;
    use crate::rom::{Rom, test_rom_path};
    use actors::bosses::ridley::picture_program::PictureProgramKind;
    use actors::door::DoorVariant;
    use actors::vent::puff::VentFacing;
    use types::program::Step;

    #[test]
    #[ignore = "player ROM"]
    fn pinned_rom_content_round_trips_through_the_runtime_codec() {
        use data::assets::Content;

        let image = Rom::new(std::fs::read(test_rom_path()).unwrap()).unwrap();
        let (imported, _) = content(&image).unwrap();
        imported.validate().unwrap();
        let encoded = canonical::try_to_bytes(&imported).unwrap();
        let decoded = canonical::from_bytes::<Content>(&encoded).unwrap();
        decoded.validate().unwrap();
        assert!(
            decoded == imported,
            "decoded runtime content differs from direct import"
        );
        assert!(
            canonical::try_to_bytes(&decoded).unwrap() == encoded,
            "the runtime content has a different canonical encoding after reading"
        );
        assert_eq!(
            canonical::from_bytes::<Content>(&encoded[..encoded.len() - 1]).err(),
            Some(canonical::DecodeError::UnexpectedEnd),
        );

        let mut damaged = decoded;
        damaged.rooms.actors.species.swap(0, 1);
        assert_eq!(
            damaged.validate(),
            Err(data::assets::InvalidContent::Species(
                data::assets::actors::MORPH_BALL_EYE
            )),
        );
        damaged.rooms.actors.species.swap(0, 1);
        let strip = *damaged.standing_samus.uploads.keys().next().unwrap();
        damaged.standing_samus.uploads.remove(&strip);
        let damaged = canonical::try_to_bytes(&damaged).unwrap();
        assert_eq!(
            canonical::from_bytes::<Content>(&damaged)
                .unwrap()
                .validate(),
            Err(data::assets::InvalidContent::StandingStrip(strip)),
        );
    }

    #[test]
    #[ignore = "player ROM"]
    fn pinned_rom_samus_art_round_trips_through_the_runtime_codec() {
        use crate::samus;
        use data::assets::samus::body::{Body, Standing};

        let image = Rom::new(std::fs::read(test_rom_path()).unwrap()).unwrap();
        let lorom = image.lorom();
        let tables = samus::read_tables(lorom).unwrap();
        let paces = samus::rom_tables::animation::paces(lorom).unwrap();
        let samus::ImportedArt { body, standing, .. } =
            samus::art_from_tables(&tables, &paces).unwrap();
        let encoded = canonical::try_to_bytes(&(&body, &standing)).unwrap();
        let decoded: (Body, Standing) = canonical::from_bytes(&encoded).unwrap();
        assert!(
            decoded == (body, standing),
            "decoded Samus art differs from direct import"
        );
    }

    #[test]
    #[ignore = "player ROM"]
    fn imports_the_six_actor_program_families_with_their_content() {
        let image = Rom::new(std::fs::read(test_rom_path()).unwrap()).unwrap();
        let (assets, _) = content(&image).unwrap();
        let looks = &assets.looks;
        assert_ne!(
            looks.door_program.entry(DoorVariant::DoorRight),
            looks.door_program.entry(DoorVariant::RidleyDoor)
        );
        for kind in [PictureProgramKind::Roar, PictureProgramKind::Takeoff] {
            assert_eq!(
                looks
                    .ridley
                    .pictures
                    .program(kind)
                    .rows()
                    .0
                    .iter()
                    .filter(|row| matches!(row, Step::Show { .. }))
                    .count(),
                5
            );
        }
        assert_eq!(
            looks
                .ridley
                .baby_program
                .rows()
                .0
                .iter()
                .filter(|row| matches!(row, Step::Show { .. }))
                .count(),
            20
        );
        assert_eq!(
            looks.shaft_vents.programs[VentFacing::Left].rows().0.len(),
            9
        );
        assert_eq!(looks.pad_program.rows().0.len(), 3);
        let Some(Step::Show { shows, .. }) = looks.overlay_program.rows().0.first() else {
            panic!("missing overlay show");
        };
        assert!(
            assets
                .ceres
                .graphics
                .shaft
                .overlays
                .iter()
                .any(|(key, art)| key == shows && !art.pieces().is_empty())
        );
    }
}
