use super::{
    OAM_SPRITES, Outcome, SHAFT_HUD_LINES, SpritePicture, TiledLayer, Video, compare_arrival_hud,
    compare_shaft_backdrop, lit, picture_origin, read_tile, texel_address,
};
use crate::replay::played::ReplayStop;
use crate::replay::played::rows::RowLocation;
use crate::replay::played::{rows::Playback, rows::Turn, seed_controller, tests::RoomFixture};
use crate::replay::sprites::TILE_WORDS;
use data::assets::art::{Cell, TileRef};
use game::production::RoomSnapshot;
use game::state::video::ObjectSelect;

fn change_tile(video: &mut Video, address: usize) {
    let tile = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(address..address.strict_add(TILE_WORDS))
        .expect("changed tile words");
    for word in tile {
        *word ^= u16::MAX;
    }
}

const fn alternate_object_bank(ObjectSelect(bits): ObjectSelect) -> ObjectSelect {
    ObjectSelect(bits ^ 1)
}

const HALL: &str = "chain-any-0010-DF8D";

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_hud_reads_only_the_selected_glyphs() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    let cut = 194;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=cut))?,
        ReplayStop::expected_end(cut)
    );
    let sample = rows.record(cut)?;
    let mut video = run.view()?.video.video.as_ref().clone();
    let native = crate::ppu::registers(&sample.ppu);
    let hud = TiledLayer::from_screen(&native, 2)?;
    let range = hud.map();
    let cells = sample
        .vram
        .get(range.start..range.start.strict_add(128))
        .expect("arrival HUD cells");
    let tiles = cells.iter().map(|&cell| Cell::from_tilemap_word(cell).tile);
    let used = tiles.clone().next().unwrap();
    let unused = (0..256)
        .map(TileRef)
        .find(|&tile| !tiles.clone().any(|occupied| occupied == tile))
        .unwrap();
    let mut map = video.clone();
    map.committed.tilemaps[2] = game::state::video::TilemapBase(0);
    let mut bank = video.clone();
    bank.committed.tile_bases[1] = game::state::video::TileBases(0);
    for wrong in [&map, &bank] {
        assert_eq!(
            compare_arrival_hud(wrong, &sample, cut),
            Err(Outcome::Difference {
                cut,
                field: "room-video.arrival-hud-glyphs".into()
            })
        );
    }
    video.memory.vram.as_mut_slice()[hud.tile_address(unused)] ^= u16::MAX;
    compare_arrival_hud(&video, &sample, cut)?;
    video.memory.vram.as_mut_slice()[hud.tile_address(used)] ^= u16::MAX;
    assert_eq!(
        compare_arrival_hud(&video, &sample, cut),
        Err(Outcome::Difference {
            cut,
            field: "room-video.arrival-hud-glyphs".into()
        })
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_affine_picture_reads_only_the_sampled_texels() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start(HALL, 0)?;
    let controller = seed_controller(&seed)?;
    let cut = 239;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=cut))?,
        ReplayStop::expected_end(cut)
    );
    let mut sample = rows.record(cut)?;
    let mut video = run.view()?.video.video.as_ref().clone();
    let view = crate::ppu::registers(&sample.ppu);
    let [x, y] = picture_origin(&view).unwrap();
    let exposed = texel_address(&sample.vram, [x, y + SHAFT_HUD_LINES + 1]).unwrap();

    video.memory.vram.as_mut_slice()[0x3fff] ^= 1;
    sample.ppu.bgmode ^= 0x0e;
    compare_shaft_backdrop(&video, &sample, cut)?;

    let index = video.memory.vram.as_slice()[exposed].to_le_bytes()[1];
    video.memory.vram.as_mut_slice()[exposed] ^= if index == 0 {
        0x100
    } else {
        u16::from(index) << 8
    };
    assert_eq!(
        compare_shaft_backdrop(&video, &sample, cut),
        Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-affine-art".into()
        }),
    );
    Ok(())
}

struct VisibleTile {
    address: usize,
    colour: usize,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn restored_shaft_draw_publishes_selected_overlay_art() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start(HALL, 0)?;
    let controller = seed_controller(&seed)?;
    let cut = 240;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=cut - 1))?,
        ReplayStop::expected_end(cut - 1)
    );
    let previous = rows.record(cut - 1)?;
    let current = rows.record(cut)?;
    let trace = SpritePicture::published(&current.oam, &crate::ppu::registers(&current.ppu))?;
    let tiles = trace.tiles(0..12);
    let overlay = 0x7000..0x7200;
    let VisibleTile {
        address: shown,
        colour,
    } = tiles
        .iter()
        .filter(|tile| overlay.contains(&tile.address))
        .find_map(|tile| {
            let art = read_tile(&current.vram, tile.address).unwrap();
            let index = tile.pixels(&art).find(|&index| index != 0)?;
            Some(VisibleTile {
                address: tile.address,
                colour: tile.palette_start() + usize::from(index),
            })
        })
        .unwrap();
    let unused = overlay
        .step_by(TILE_WORDS)
        .find(|&address| !tiles.iter().any(|tile| tile.address == address))
        .unwrap();
    let turn = Turn {
        controller: seed_controller(&previous)?,
        previous: &previous,
        current: &current,
        cut,
        place: RowLocation::new(HALL, cut),
    };
    let mut equivalent = run.restore_room(cut - 1)?;
    let mut changed = run.restore_room(cut - 1)?;
    let mut palette = run.restore_room(cut - 1)?;
    let baseline = turn.fields(&mut run)?;
    equivalent.edit_room(|RoomSnapshot { video: room, .. }| change_tile(&mut room.video, unused));
    let observations = turn.fields(&mut equivalent)?;
    assert!(
        observations == baseline,
        "undrawn art changes no observation"
    );
    changed.edit_room(|RoomSnapshot { video: room, .. }| {
        room.video
            .memory
            .vram
            .as_mut_slice()
            .get_mut(shown..shown + TILE_WORDS)
            .expect("shown overlay tile")
            .fill(0);
    });
    let difference = Err(Outcome::Difference {
        cut,
        field: "room-video.shaft-overlay-published".into(),
    });
    assert_eq!(turn.fields(&mut changed).map(|_| ()), difference);

    let mut decorated = current.clone();
    decorated.cgram[colour] ^= 0x8000;
    let alternative = Turn {
        current: &decorated,
        ..turn
    };
    let colour_residue_is_inert = alternative.fields(&mut palette.clone())? == baseline;
    assert!(colour_residue_is_inert);
    decorated.cgram[colour] ^= 0x001f;
    let alternate_turn = Turn {
        current: &decorated,
        ..turn
    };
    assert_eq!(
        alternate_turn.fields(&mut palette).map(|_| ()),
        Err(Outcome::Difference {
            cut,
            field: "doors.colours.published".into(),
        })
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn carried_arrival_art_uses_the_published_object_bank() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    let cut = 340;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=cut - 1))?,
        ReplayStop::expected_end(cut - 1)
    );
    let previous = rows.record(cut - 1)?;
    let current = rows.record(cut)?;
    let place = rows.place(cut)?;
    assert_eq!(
        place.borrowed(),
        RowLocation::new("chain-any-0001-DF45", 117)
    );
    let objects = SpritePicture::published(&current.oam, &crate::ppu::registers(&current.ppu))?;
    let tiles = objects.tiles(0..OAM_SPRITES);
    let beam = 0x6300..0x6380;
    let shown = tiles
        .iter()
        .find(|tile| beam.contains(&tile.address))
        .unwrap()
        .address;
    let unused = beam
        .step_by(TILE_WORDS)
        .find(|&address| !tiles.iter().any(|tile| tile.address == address))
        .unwrap();
    let turn = Turn {
        controller: seed_controller(&previous)?,
        previous: &previous,
        current: &current,
        cut,
        place: place.borrowed(),
    };
    let mut equivalent = run.clone();
    let mut changed = run.clone();
    let mut wrong_bank = run.clone();
    let baseline = turn.fields(&mut run)?;
    equivalent.edit_room(|RoomSnapshot { video: room, .. }| change_tile(&mut room.video, unused));
    assert!(
        turn.fields(&mut equivalent)? == baseline,
        "an undrawn tile is inert"
    );
    changed.edit_room(|RoomSnapshot { video: room, .. }| change_tile(&mut room.video, shown));
    let difference = Err(Outcome::Difference {
        cut,
        field: "room-video.arrival-beam-art".into(),
    });
    assert_eq!(turn.fields(&mut changed).map(|_| ()), difference);
    wrong_bank.edit_room(|RoomSnapshot { video: room, .. }| {
        let committed_selection = room.video.committed.objects;
        room.video.committed.objects = alternate_object_bank(committed_selection);
    });
    assert_eq!(turn.fields(&mut wrong_bank).map(|_| ()), difference);

    let dormant = 514;
    let next_controller = turn.controller.read(&current);
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(current, next_controller, cut + 1..=dormant - 1)
        )?,
        ReplayStop::expected_end(dormant - cut - 1)
    );
    let before_dormant = rows.record(dormant - 1)?;
    let dormant_record = rows.record(dormant)?;
    let dormant_place = rows.place(dormant)?;
    assert_eq!(
        dormant_place.borrowed(),
        RowLocation::new("chain-any-0001-DF45", 291)
    );
    let dormant_turn = Turn {
        controller: seed_controller(&before_dormant)?,
        previous: &before_dormant,
        current: &dormant_record,
        cut: dormant,
        place: dormant_place.borrowed(),
    };
    let mut dormant_copy = run.clone();
    dormant_copy.edit_room(|RoomSnapshot { video: room, .. }| {
        let committed_selection = room.video.committed.objects;
        room.video.committed.objects = alternate_object_bank(committed_selection);
    });
    let same = dormant_turn.fields(&mut dormant_copy)? == dormant_turn.fields(&mut run)?;
    assert!(same, "the object bank has no effect on the black picture");
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_light_shows_the_ready_common_sprite_colour() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    let ReplayStop { held, stop } = run.witness_through(
        &mut rows,
        Playback::new(seed, controller, 1..=194),
        |current, cut, _| {
            if cut >= 192 {
                assert_eq!(lit(&current.view()?.video.video.committed), cut == 194);
            }
            Ok(())
        },
    )?;
    assert_eq!(ReplayStop { held, stop }, ReplayStop::expected_end(194));
    let sample = rows.record(194)?;
    let native = crate::ppu::registers(&sample.ppu);
    assert!(lit(&native));
    let sprites = SpritePicture::published(&sample.oam, &native)?;
    let ink = sprites.ink(&sample.vram)?;
    let hits = Vec::from_iter(ink.iter().filter(|pixel| pixel.x == 136 && pixel.y == 93));
    let [pixel] = hits
        .as_array::<1>()
        .expect("expected one opaque sprite sample");
    let slot = pixel.slot;
    let shown = |colours: &[u16]| {
        render::Colour::new(colours.get(slot).copied().expect("sampled colour slot") & 0x7fff)
            .unwrap()
    };
    let video = &run.view()?.video.video;
    let actual = video.memory.cgram.map(|rgb| rgb.0);
    assert_eq!(shown(&sample.cgram), render::Colour::BLACK);
    assert_eq!(shown(&actual), shown(&sample.cgram));
    let mut unchanged = actual;
    unchanged[slot] = run.view()?.state.palette.target.0[slot].bits();
    assert_ne!(shown(&unchanged), shown(&actual));
    Ok(())
}
