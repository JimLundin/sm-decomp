#![cfg(test)]

use super::{
    OAM_SPRITES, Outcome, SHAFT_HUD_LINES, SpritePicture, TiledLayer, Video, compare_arrival_hud,
    compare_shaft_backdrop, is_lit, picture_origin, read_tile, texel_address,
};
use crate::replay::played::rows::RowLocation;
use crate::replay::played::tests::flipped_words;
use crate::replay::played::{NoWitness, ReplayStop, Witness, WitnessedCut};
use crate::replay::played::{
    rows::Playback, rows::Turn, seed_controller, tests::RoomFixture, tests::play_span,
};
use crate::replay::sprites::TILE_WORDS;
use data::assets::art::{Cell, TileRef};
use game::production::RoomSnapshot;
use game::state::video::{ObjectSelect, Registers, TileBases, TilemapBase, VideoMemory, Vram};
use oracle_record::{FrameRecord, PpuRegisters};

fn change_tile(video: &mut Video, address: usize) {
    let tile = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(address..address.strict_add(TILE_WORDS))
        .expect("changed tile words");
    let inverted: Vec<u16> = tile.iter().map(|word| word ^ u16::MAX).collect();
    tile.copy_from_slice(&inverted);
}

fn replaced_word(words: &[u16], at: usize, word: u16) -> Vec<u16> {
    let (before, rest) = words.split_at_checked(at).expect("replaced word");
    let (_, after) = rest.split_first().expect("replaced word");
    before
        .iter()
        .copied()
        .chain([word])
        .chain(after.iter().copied())
        .collect()
}

fn with_vram_flipped(video: &Video, at: usize, bits: u16) -> Video {
    let vram = flipped_words(video.memory.vram.as_slice(), at, bits);
    Video {
        memory: VideoMemory {
            vram: Vram::try_from(vram).expect("flipped VRAM"),
            ..video.memory.clone()
        },
        ..video.clone()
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
    let cut = 194;
    play_span(&mut run, &mut rows, seed, 1..=cut)?;
    let sample = rows.record(cut)?;
    let video = run.view()?.video.video.as_ref().clone();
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
    for wrong in &misplaced_hud(&video) {
        assert_eq!(
            compare_arrival_hud(wrong, &sample, cut),
            hud_glyph_difference(cut)
        );
    }
    let unused_changed = with_vram_flipped(&video, hud.tile_address(unused), u16::MAX);
    compare_arrival_hud(&unused_changed, &sample, cut)?;
    let used_changed = with_vram_flipped(&unused_changed, hud.tile_address(used), u16::MAX);
    assert_eq!(
        compare_arrival_hud(&used_changed, &sample, cut),
        hud_glyph_difference(cut)
    );
    Ok(())
}

fn misplaced_hud(video: &Video) -> [Video; 2] {
    let committed = video.committed;
    let [first_map, second_map, _, fourth_map] = committed.tilemaps;
    let map = Video {
        committed: Registers {
            tilemaps: [first_map, second_map, TilemapBase(0), fourth_map],
            ..committed
        },
        ..video.clone()
    };
    let [first_bank, _] = committed.tile_bases;
    let bank = Video {
        committed: Registers {
            tile_bases: [first_bank, TileBases(0)],
            ..committed
        },
        ..video.clone()
    };
    [map, bank]
}

fn hud_glyph_difference(cut: u64) -> Result<(), Outcome> {
    Err(Outcome::Difference {
        cut,
        field: "room-video.arrival-hud-glyphs".into(),
    })
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_affine_picture_reads_only_the_sampled_texels() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start(HALL, 0)?;
    let cut = 239;
    play_span(&mut run, &mut rows, seed, 1..=cut)?;
    let recorded = rows.record(cut)?;
    let live = run.view()?.video.video.as_ref().clone();
    let view = crate::ppu::registers(&recorded.ppu);
    let [x, y] = picture_origin(&view).unwrap();
    let exposed = texel_address(&recorded.vram, [x, y + SHAFT_HUD_LINES + 1]).unwrap();

    let video = with_vram_flipped(&live, 0x3fff, 1);
    let ppu = recorded.ppu;
    let sample = FrameRecord {
        ppu: PpuRegisters {
            bgmode: ppu.bgmode ^ 0x0e,
            ..ppu
        },
        ..recorded
    };
    compare_shaft_backdrop(&video, &sample, cut)?;

    let exposed_changed = with_texel_changed(&video, exposed);
    assert_eq!(
        compare_shaft_backdrop(&exposed_changed, &sample, cut),
        Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-affine-art".into()
        }),
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn rotating_shaft_samples_published_ink() -> Result<(), Outcome> {
    // The Hall row joins DF45 at absolute cut 279. Its first rotation change is
    // local cut 96. Continue through the last pre-dispatch picture.
    const FIRST_ROTATION: u64 = 279 + 96;
    const LAST_PICTURE: u64 = 279 + 239;
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, previous) = fixture.start(HALL, 0)?;
    let mut cursor = crate::replay::played::RoomTurnCursor::seeded(previous)?;
    for cut in 1..=LAST_PICTURE {
        let turn = cursor.turn(rows.record(cut)?, cut, rows.place(cut)?);
        if cut >= FIRST_ROTATION {
            let _ = turn.advance_checked(&mut run)?;
            check_rotating_ink(&turn, &run.view()?.video.video)?;
        } else {
            let _ = turn.fields(&mut run)?;
        }
        cursor.finish(turn.current);
    }
    Ok(())
}

fn check_rotating_ink(turn: &Turn, video: &Video) -> Result<(), Outcome> {
    let record = &turn.current;
    let native = crate::ppu::registers(&record.ppu);
    assert_eq!(record.ppu.m7sel & 0x83, 0, "cut {}", turn.cut);
    assert_eq!(video.committed.mode7.select.0 & 0x83, 0, "cut {}", turn.cut);
    let mut displayed = video.committed;
    // Use the recorded offset to isolate the transform and fetched art from
    // the separate affine scroll discrepancy.
    let [native_scroll, ..] = native.scroll;
    let [actual_scroll, ..] = &mut displayed.scroll;
    *actual_scroll = native_scroll;
    compare_affine_ink(turn, video, &native, &displayed)
}

fn compare_affine_ink(
    turn: &Turn,
    video: &Video,
    native: &Registers,
    displayed: &Registers,
) -> Result<(), Outcome> {
    let record = &turn.current;
    let colours = video.memory.cgram.map(|word| word.0);
    let expected = super::Art::new(&record.vram, &record.cgram);
    let actual = super::Art::new(video.memory.vram.as_slice(), &colours);
    for line in SHAFT_HUD_LINES.strict_add(1)..=super::HEIGHT {
        check_rotating_line([native, displayed], [&expected, &actual], line, turn.cut)?;
    }
    Ok(())
}

fn check_rotating_line(
    [expected_view, actual_view]: [&Registers; 2],
    [expected_art, actual_art]: [&super::Art; 2],
    line: usize,
    cut: u64,
) -> Result<(), Outcome> {
    use crate::replay::played::cinematic::art::PlaneRow;
    let expected = PlaneRow::new(expected_view, line)?;
    let actual = PlaneRow::new(actual_view, line)?;
    for column in 0..=u8::MAX {
        let native = super::texel(expected_art, expected.repeating_point(column))?;
        let produced = super::texel(actual_art, actual.repeating_point(column))?;
        if native != produced {
            return Err(Outcome::Difference {
                cut,
                field: format!("room-video.shaft-rotating-ink ({column}, {line})"),
            });
        }
    }
    Ok(())
}

fn with_texel_changed(video: &Video, exposed: usize) -> Video {
    let [_, index] = video
        .memory
        .vram
        .as_slice()
        .get(exposed)
        .copied()
        .expect("exposed texel")
        .to_le_bytes();
    let bits = if index == 0 {
        0x100
    } else {
        u16::from(index) << 8
    };
    with_vram_flipped(video, exposed, bits)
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
    let cut = 240;
    play_span(&mut run, &mut rows, seed, 1..=cut - 1)?;
    let previous = rows.record(cut - 1)?;
    let current = rows.record(cut)?;
    let OverlayTiles {
        shown: VisibleTile {
            address: shown,
            colour,
        },
        unused,
    } = overlay_tiles(&current)?;
    let turn = Turn {
        controller: seed_controller(&previous)?,
        previous,
        current,
        cut,
        place: RowLocation::new(HALL.to_owned(), cut),
    };
    let mut equivalent = run.changed_tile(cut - 1, unused)?;
    let mut changed = run.cleared_tile(cut - 1, shown)?;
    let palette = run.restore_room(cut - 1)?;
    let baseline = turn.fields(&mut run)?;
    let observations = turn.fields(&mut equivalent)?;
    assert!(
        observations == baseline,
        "undrawn art changes no observation"
    );
    let difference = Err(Outcome::Difference {
        cut,
        field: "room-video.shaft-overlay-published".into(),
    });
    assert_eq!(turn.fields(&mut changed).map(|_| ()), difference);
    check_colour_residue(&turn, palette, colour, &baseline)
}

impl crate::replay::played::Run<'_> {
    fn changed_tile(&self, cut: u64, address: usize) -> Result<Self, Outcome> {
        let mut restored = self.restore_room(cut)?;
        let mut room = restored.room_snapshot();
        change_tile(&mut room.video.video, address);
        restored.admit_room(room);
        Ok(restored)
    }

    fn cleared_tile(&self, cut: u64, address: usize) -> Result<Self, Outcome> {
        let mut restored = self.restore_room(cut)?;
        let mut room = restored.room_snapshot();
        clear_tile(&mut room.video.video, address);
        restored.admit_room(room);
        Ok(restored)
    }
}

struct OverlayTiles {
    shown: VisibleTile,
    unused: usize,
}

fn overlay_tiles(current: &FrameRecord) -> Result<OverlayTiles, Outcome> {
    let trace = SpritePicture::published(&current.oam, &crate::ppu::registers(&current.ppu))?;
    let tiles = trace.tiles(0..12);
    let overlay = 0x7000..0x7200;
    let shown = tiles
        .iter()
        .filter(|tile| overlay.contains(&tile.address))
        .find_map(|tile| visible_tile(tile, current))
        .unwrap();
    Ok(OverlayTiles {
        shown,
        unused: unused_tile(overlay, &tiles),
    })
}

fn visible_tile(tile: &super::SpriteTile, current: &FrameRecord) -> Option<VisibleTile> {
    let art = read_tile(&current.vram, tile.address).unwrap();
    let index = tile.pixels(&art).into_iter().find(|&index| index != 0)?;
    Some(VisibleTile {
        address: tile.address,
        colour: tile.palette_start().strict_add(usize::from(index)),
    })
}

fn unused_tile(range: core::ops::Range<usize>, tiles: &[super::SpriteTile]) -> usize {
    range
        .step_by(TILE_WORDS)
        .find(|&address| !tiles.iter().any(|tile| tile.address == address))
        .unwrap()
}

fn clear_tile(video: &mut Video, address: usize) {
    video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(address..address.strict_add(TILE_WORDS))
        .expect("shown overlay tile")
        .fill(0);
}

fn check_colour_residue(
    turn: &Turn,
    mut palette: crate::replay::played::Run,
    colour: usize,
    baseline: &[crate::replay::compare::Observation],
) -> Result<(), Outcome> {
    let decorated = FrameRecord {
        cgram: flipped_words(&turn.current.cgram, colour, 0x8000),
        ..turn.current.clone()
    };
    let alternative = Turn {
        current: decorated,
        ..turn.clone()
    };
    assert!(
        alternative.fields(&mut palette.clone())? == baseline,
        "colour residue is inert"
    );
    let redecorated = FrameRecord {
        cgram: flipped_words(&alternative.current.cgram, colour, 0x001f),
        ..alternative.current.clone()
    };
    let alternate_turn = Turn {
        current: redecorated,
        ..alternative
    };
    assert_eq!(
        alternate_turn.fields(&mut palette).map(|_| ()),
        Err(Outcome::Difference {
            cut: turn.cut,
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
    let cut = 340;
    play_span(&mut run, &mut rows, seed, 1..=cut - 1)?;
    let previous = rows.record(cut - 1)?;
    let current = rows.record(cut)?;
    let place = rows.place(cut)?;
    assert_eq!(
        place.borrowed(),
        RowLocation::new("chain-any-0001-DF45", 117)
    );
    let turn = Turn {
        controller: seed_controller(&previous)?,
        previous,
        current,
        cut,
        place,
    };
    check_beam_edits(&turn, &mut run)?;

    let dormant = 514;
    let next_controller = turn.controller.read(&turn.current);
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(turn.current, next_controller, cut + 1..=dormant - 1)
        )?,
        ReplayStop::expected_end(dormant - cut - 1)
    );
    check_dormant_bank(&mut run, &mut rows, dormant)
}

fn check_beam_edits(turn: &Turn, run: &mut crate::replay::played::Run) -> Result<(), Outcome> {
    let current = &turn.current;
    let objects = SpritePicture::published(&current.oam, &crate::ppu::registers(&current.ppu))?;
    let tiles = objects.tiles(0..OAM_SPRITES);
    let beam = 0x6300..0x6380;
    let shown = tiles
        .iter()
        .find(|tile| beam.contains(&tile.address))
        .unwrap()
        .address;
    let unused = unused_tile(beam, &tiles);
    let mut equivalent = run.clone();
    let mut changed = run.clone();
    let mut wrong_bank = run.clone();
    let baseline = turn.fields(run)?;
    let mut equivalent_room = equivalent.room_snapshot();
    change_tile(&mut equivalent_room.video.video, unused);
    equivalent.admit_room(equivalent_room);
    assert!(
        turn.fields(&mut equivalent)? == baseline,
        "an undrawn tile is inert"
    );
    let mut changed_room = changed.room_snapshot();
    change_tile(&mut changed_room.video.video, shown);
    changed.admit_room(changed_room);
    let difference = Err(Outcome::Difference {
        cut: turn.cut,
        field: "room-video.arrival-beam-art".into(),
    });
    assert_eq!(turn.fields(&mut changed).map(|_| ()), difference);
    wrong_bank.edit_room(select_alternate_bank);
    assert_eq!(turn.fields(&mut wrong_bank).map(|_| ()), difference);
    Ok(())
}

fn select_alternate_bank(RoomSnapshot { video: room, .. }: &mut RoomSnapshot) {
    let video = std::mem::take(&mut room.video);
    room.restore_video(Box::new(game::state::video::Video {
        committed: game::state::video::Registers {
            objects: alternate_object_bank(video.committed.objects),
            ..video.committed
        },
        ..*video
    }));
}

fn check_dormant_bank(
    run: &mut crate::replay::played::Run,
    rows: &mut crate::replay::played::rows::Rows,
    dormant: u64,
) -> Result<(), Outcome> {
    let before_dormant = rows.record(dormant.strict_sub(1))?;
    let dormant_record = rows.record(dormant)?;
    let dormant_place = rows.place(dormant)?;
    assert_eq!(
        dormant_place.borrowed(),
        RowLocation::new("chain-any-0001-DF45", 291)
    );
    let dormant_turn = Turn {
        controller: seed_controller(&before_dormant)?,
        previous: before_dormant,
        current: dormant_record,
        cut: dormant,
        place: dormant_place,
    };
    let mut dormant_copy = run.clone();
    dormant_copy.edit_room(select_alternate_bank);
    assert!(
        dormant_turn.fields(&mut dormant_copy)? == dormant_turn.fields(run)?,
        "the object bank has no effect on the black picture"
    );
    Ok(())
}

fn check_first_light(
    unwitnessed: NoWitness,
    current: &crate::replay::played::Run<'_>,
    WitnessedCut { cut, .. }: WitnessedCut,
) -> Result<NoWitness, Outcome> {
    if cut >= 192 {
        assert_eq!(is_lit(&current.view()?.video.video.committed), cut == 194);
    }
    Ok(unwitnessed)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn first_light_shows_the_ready_common_sprite_colour() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    let ReplayStop { held, stop } = run
        .witness_through(
            &mut rows,
            Witness {
                playback: Playback::new(seed, controller, 1..=194),
                value: NoWitness,
            },
            check_first_light,
        )?
        .replay;
    assert_eq!(ReplayStop { held, stop }, ReplayStop::expected_end(194));
    let sample = rows.record(194)?;
    let native = crate::ppu::registers(&sample.ppu);
    assert_ne!(crate::replay::light::visible_brightness(&native), 0);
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
    let actual = video.memory.cgram.map(game::state::video::CgramWord::bits);
    assert_eq!(shown(&sample.cgram), render::Colour::BLACK);
    assert_eq!(shown(&actual), shown(&sample.cgram));
    let target = run.view()?.state.palette.target.get(slot);
    let unchanged = replaced_word(&actual, slot, target.expect("sampled colour slot").bits());
    assert_ne!(shown(&unchanged), shown(&actual));
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn seeded_and_continuous_shaft_show_the_native_object_layer() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    for (row, start, shaft) in [
        ("any-ceres-arrival", 0, 4757),
        ("chain-any-0006-E0B5", 1270, 2910),
        (HALL, 0, 279),
    ] {
        check_shaft_object_route(&fixture, row, start, shaft)?;
    }
    Ok(())
}

fn check_shaft_object_route(
    fixture: &RoomFixture,
    row: &str,
    start: u64,
    shaft: u64,
) -> Result<(), Outcome> {
    let (mut run, mut rows, previous) = fixture.start(row, start)?;
    let mut cursor = crate::replay::played::RoomTurnCursor::seeded(previous)?;
    for cut in start.strict_add(1)..=shaft.strict_add(2) {
        let turn = cursor.turn(rows.record(cut)?, cut, rows.place(cut)?);
        if cut >= shaft {
            let _ = turn.advance_checked(&mut run)?;
            assert_eq!(turn.place.row, "chain-any-0011-DF45");
            check_shaft_objects(&turn, &run.view()?.video.video)?;
        } else {
            let _ = turn.fields(&mut run)?;
        }
        cursor.finish(turn.current);
    }
    Ok(())
}

fn check_shaft_objects(turn: &Turn, video: &Video) -> Result<(), Outcome> {
    use crate::replay::sprites::oam_bytes;
    let record = &turn.current;
    let native = crate::ppu::registers(&record.ppu);
    let native_picture = SpritePicture::published(&record.oam, &native)?;
    let published_picture =
        SpritePicture::published(&oam_bytes(&video.memory.oam), &video.committed)?;
    let palette = video.memory.cgram.map(|word| word.0);
    let expected = object_ink(&native_picture, &record.vram, &record.cgram)?;
    let actual = object_ink(&published_picture, video.memory.vram.as_slice(), &palette)?;
    assert!(!expected.is_empty());
    let first = expected
        .keys()
        .chain(actual.keys())
        .filter(|point| expected.get(*point) != actual.get(*point))
        .min();
    if let Some([x, y]) = first {
        return Err(Outcome::Difference {
            cut: turn.cut,
            field: format!("room-video.shaft-object-ink ({x}, {y})"),
        });
    }
    Ok(())
}

fn object_ink(
    picture: &SpritePicture,
    art: &[u16],
    colours: &[u16],
) -> Result<std::collections::BTreeMap<[u8; 2], (render::Colour, u8)>, Outcome> {
    picture
        .ink(art)?
        .into_iter()
        .map(|ink| {
            let colour = super::palette_colour(colours, ink.slot)?;
            Ok(([ink.x, ink.y], (colour, ink.priority)))
        })
        .collect()
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn continuous_arrival_publishes_shaft_scroll_with_its_picture() -> Result<(), Outcome> {
    check_shaft_scroll_route("any-ceres-arrival", 4757)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn abbreviated_hall_publishes_shaft_scroll_with_its_picture() -> Result<(), Outcome> {
    check_shaft_scroll_route(HALL, 279)
}

fn check_shaft_scroll_route(row: &str, first: u64) -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, previous) = fixture.start(row, 0)?;
    let mut cursor = crate::replay::played::RoomTurnCursor::seeded(previous)?;
    for cut in 1..=first.strict_add(239) {
        let turn = cursor.turn(rows.record(cut)?, cut, rows.place(cut)?);
        if cut >= first {
            let _ = turn.advance_checked(&mut run)?;
            check_published_shaft_scroll(&turn, &run.view()?.video.video)?;
        } else {
            let _ = turn.fields(&mut run)?;
        }
        cursor.finish(turn.current);
    }
    Ok(())
}

pub(in crate::replay::played) fn check_published_shaft_scroll(
    turn: &Turn,
    video: &Video,
) -> Result<(), Outcome> {
    assert_eq!(turn.place.row, "chain-any-0011-DF45");
    let native = crate::ppu::registers(&turn.current.ppu);
    let [shown, ..] = video.committed.scroll;
    let [expected, ..] = native.scroll;
    let [prepared, ..] = video.batch.registers.scroll;
    if turn.place.local_cut == 239 {
        use game::state::video::SCROLL_BITS;
        let prepared_offset = [prepared.x & SCROLL_BITS, prepared.y & SCROLL_BITS];
        assert_ne!(prepared_offset, [expected.x, expected.y]);
    }
    if shown != expected {
        return Err(Outcome::Difference {
            cut: turn.cut,
            field: "room-video.shaft-published-scroll".into(),
        });
    }
    compare_affine_ink(turn, video, &native, &video.committed)
}
