#![cfg(test)]

use super::background::{TiledLayer, WIDTH};
use super::rows::{Playback, Replay, RowLocation, Turn};
use super::{Outcome, Run};
use super::{colours, seed_controller};
use crate::replay::data_failure;
use crate::replay::landing_site;
use game::production::RoomSnapshot;
use game::state::render::Picture;
use game::state::video::Oam;
use oracle_record::FrameRecord;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_writes_the_first_oam_word_and_publishes_the_room_palette() {
    let row = "any-ceres-arrival";
    let fixture = super::tests::RoomFixture::load().unwrap();
    let (mut run, mut rows, seed) = fixture.start(row, 0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let carried = landing_site::oam(&seed).unwrap();
    run.edit_room(|snapshot| carry_oam(snapshot, &carried));
    let mut cursor = super::RoomTurnCursor::new(seed, controller);
    for cut in 1..=222 {
        let current = rows.record(cut).unwrap();
        let turn = cursor.turn(current, cut, RowLocation::new(row.to_owned(), cut));
        let _ = run.step(&turn).unwrap();
        let video = &run.view().unwrap().video.video;
        if cut <= 192 {
            let native = landing_site::oam(&turn.current).unwrap();
            assert!(video.memory.oam == native, "physical OAM at cut {cut}");
            assert!(video.batch.oam == carried, "prepared OAM at cut {cut}");
        }
        if cut >= 192 {
            assert_room_palette(cut, video, &turn.current);
        }
        cursor.finish(turn.current);
    }
}

fn carry_oam(RoomSnapshot { video: room, .. }: &mut RoomSnapshot, carried: &Oam) {
    room.video.batch.stage_oam(carried);
    room.video.memory.show_oam(*carried);
}

fn assert_room_palette(
    cut: u64,
    video: &game::state::video::Video,
    current: &oracle_record::FrameRecord,
) {
    use game::state::video::CGRAM_COLOURS;

    const PREPARED_PALETTE_START: usize = 0xc000;
    const COLOUR_BYTES: usize = size_of::<u16>();
    const PREPARED_PALETTE_END: usize = PREPARED_PALETTE_START + CGRAM_COLOURS * COLOUR_BYTES;

    let prepared_bytes = current
        .wram
        .get(PREPARED_PALETTE_START..PREPARED_PALETTE_END);
    assert_ne!(
        prepared_bytes, None,
        "cut {cut} prepared palette is incomplete"
    );
    let (prepared_words, _) = prepared_bytes.unwrap().as_chunks::<COLOUR_BYTES>();
    let prepared = prepared_words
        .first_chunk::<CGRAM_COLOURS>()
        .expect("checked prepared palette extent");
    let physical: Option<&[u16; CGRAM_COLOURS]> = current.cgram.as_slice().try_into().ok();
    assert_ne!(
        physical, None,
        "cut {cut} physical palette has the wrong extent"
    );
    check_physical_palette(cut, video, physical.unwrap());
    check_prepared_palette(cut, video, prepared);
}

fn check_physical_palette(
    cut: u64,
    video: &game::state::video::Video,
    physical: &[u16; game::state::video::CGRAM_COLOURS],
) {
    for (slot, (actual, &expected)) in video.memory.cgram.iter().zip(physical).enumerate() {
        if colours::is_slot_shown(slot) {
            assert!(
                *actual == game::state::video::CgramWord(expected),
                "cut {cut} physical palette at slot {slot}"
            );
        }
    }
}

fn check_prepared_palette(
    cut: u64,
    video: &game::state::video::Video,
    prepared: &[[u8; 2]; game::state::video::CGRAM_COLOURS],
) {
    for (slot, (actual, &expected)) in video.batch.cgram.iter().zip(prepared).enumerate() {
        if colours::is_slot_shown(slot) {
            assert!(
                *actual == game::state::video::CgramWord(u16::from_le_bytes(expected)),
                "cut {cut} prepared palette at slot {slot}"
            );
        }
    }
}

fn recorded_bar(record: &FrameRecord) -> Result<Picture, Outcome> {
    bar_pixels(record, &record.cgram)
}

fn bar_pixels(record: &FrameRecord, colours: &[u16]) -> Result<Picture, Outcome> {
    let view = crate::ppu::registers(&record.ppu);
    assert_eq!(crate::replay::light::visible_brightness(&view), 15);
    if !view.sub_screen.contains(game::state::video::Layer::Bg3) {
        return Err(data_failure(Some(record.index), "missing HUD layer"));
    }
    let plane = TiledLayer::from_screen(&view, 2)?;
    let points = (1..=31).flat_map(|y| (0..WIDTH).map(move |x| [x, y]));
    let pixels = points
        .map(|point| {
            plane
                .pixel(point, &record.vram, colours)
                .map(|pixel| pixel.map(|paint| paint.colour))
        })
        .collect::<Result<Vec<_>, Outcome>>()?;
    if pixels.iter().all(Option::is_none) {
        return Err(data_failure(Some(record.index), "no glyph ink"));
    }
    Ok(Picture::StatusBar(pixels.into_boxed_slice()))
}

fn published_bar(run: &Run) -> Picture {
    run.production
        .picture()
        .expect("published status bar")
        .picture
}

fn check_first_bar(run: &Run, first: &Turn) -> Result<Picture, Outcome> {
    let frame = run.production.picture().expect("first published bar");
    let expected = recorded_bar(&first.current)?;
    let clock = super::frame::seed(&first.current.wram)?;
    assert_eq!(frame.frame_count, clock.count.count());
    assert_eq!(frame.finished_frames, clock.finished_frames);
    assert!(frame.picture == expected, "first full light at 222");
    Ok(expected)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn opening_bar_survives_a_skipped_picture_and_a_held_publication() -> Result<(), Outcome> {
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    let mut replay = Replay::new(Playback::new(seed, controller, 1..=224));
    replay.advance_before(&mut rows, &mut run, 222)?;
    assert_eq!(
        run.production.picture().err(),
        Some(game::state::render::Unsupported::Fade)
    );
    let first = replay.turn_at(&mut rows, 222)?;
    let _ = first.advance(&mut run)?;
    let expected = check_first_bar(&run, first)?;
    let mut silent = run.restore_room(222)?;
    let next = replay.turn_at(&mut rows, 223)?;
    let mut held = check_bar_colours(&run, next, &expected)?;
    let direct = next.advance(&mut run)?;
    let shown = published_bar(&run);
    assert!(shown == recorded_bar(&next.current)?, "status bar at 223");
    next.check_continuation(&mut silent, &run, &direct)?;
    let resume = replay.turn_at(&mut rows, 224)?;
    held.release(resume)?;
    let result = resume.advance(&mut run)?;
    resume.check_continuation(&mut silent, &run, &result)?;
    assert!(silent.production == run.production, "simulation at 224");
    let resumed = published_bar(&silent);
    assert!(resumed == published_bar(&run), "resumed at 224");
    assert!(
        resumed == recorded_bar(&resume.current)?,
        "status bar at 224"
    );
    Ok(())
}

fn visible_slot(record: &FrameRecord) -> Result<usize, Outcome> {
    let plane = TiledLayer::from_screen(&crate::ppu::registers(&record.ppu), 2)?;
    for point in (1..=31).flat_map(|y| (0..WIDTH).map(move |x| [x, y])) {
        if let Some(ink) = plane.sample(point, &record.vram)? {
            return Ok(ink.slot);
        }
    }
    Err(data_failure(
        Some(record.index),
        "missing visible status colour",
    ))
}

struct HeldBar<'a> {
    run: Run<'a>,
    slot: usize,
}

impl HeldBar<'_> {
    fn release(&mut self, turn: &Turn) -> Result<(), Outcome> {
        publish_bar(
            &mut self.run,
            turn,
            rooms::doors::PassagePublication::Publishes,
        )?;
        let shown = published_bar(&self.run);
        let expected = changed_bar(&turn.current, self.slot)?;
        assert!(shown == expected, "released colour at {}", turn.cut);
        assert!(
            shown != recorded_bar(&turn.current)?,
            "released ink must be visible"
        );
        Ok(())
    }
}

fn changed_bar(record: &FrameRecord, slot: usize) -> Result<Picture, Outcome> {
    let colours = super::tests::flipped_words(&record.cgram, slot, 1);
    bar_pixels(record, &colours)
}

fn check_bar_colours<'a>(
    run: &Run<'a>,
    next: &Turn,
    prior: &Picture,
) -> Result<HeldBar<'a>, Outcome> {
    use rooms::doors::PassagePublication::{Held, Publishes};
    let expected = recorded_bar(&next.current)?;
    let visible = visible_slot(&next.current)?;
    check_hidden_colour(run, next, &expected)?;

    let mut live = run.restore_room(222)?;
    recolour(&mut live, visible)?;
    let mut held = live.restore_room(222)?;
    publish_bar(&mut live, next, Publishes)?;
    let changed = published_bar(&live);
    assert!(
        changed == changed_bar(&next.current, visible)?,
        "published ink pixels"
    );
    assert!(changed != expected, "published ink must change");
    assert!(changed != *prior, "held control must distinguish new ink");
    publish_bar(&mut held, next, Held)?;
    assert!(published_bar(&held) == *prior, "held bar at 223");
    let restored = held.restore_room(223)?;
    assert!(published_bar(&restored) == *prior, "restored hold at 223");
    Ok(HeldBar {
        run: restored,
        slot: visible,
    })
}

fn check_hidden_colour(run: &Run, next: &Turn, expected: &Picture) -> Result<(), Outcome> {
    let mut hidden = run.restore_room(222)?;
    recolour(&mut hidden, 0)?;
    publish_bar(
        &mut hidden,
        next,
        rooms::doors::PassagePublication::Publishes,
    )?;
    let [game::state::video::CgramWord(colour), ..] = hidden.view()?.video.video.memory.cgram;
    let recorded = next.current.cgram.first().unwrap();
    assert!(colour == (recorded ^ 1), "hidden colour was published");
    assert!(published_bar(&hidden) == *expected, "transparent colour");
    Ok(())
}

fn recolour(run: &mut Run, slot: usize) -> Result<(), Outcome> {
    let original = run.view()?.state.palette.current.get(slot).unwrap();
    let changed = render::Colour::new(original.bits() ^ 1).unwrap();
    run.edit_room(|snapshot| snapshot.room.palette.current.lay_from(slot, &[changed]));
    Ok(())
}

fn publish_bar(
    run: &mut Run,
    turn: &Turn,
    publishes: rooms::doors::PassagePublication,
) -> Result<(), Outcome> {
    use game::production::played::{
        Frame,
        passage::{Passing, Timing},
    };
    use rooms::doors::Doors;
    let inputs = run.room_inputs(turn, &Doors::Play)?;
    let hud = super::hud::frame(&run.room.as_ref().unwrap().hud, turn.controller);
    let Passing { timing, admitted } = run.room_work(turn)?;
    let passing = Passing {
        timing: Timing {
            publishes,
            ..timing
        },
        admitted,
    };
    let _ = run.advance_room(
        Frame {
            inputs: &inputs,
            hud,
            passing: &passing,
        },
        turn,
    )?;
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_last_held_fade_step_reaches_full_light_on_publication() -> Result<(), Outcome> {
    use rooms::doors::PassagePublication::{Held, Publishes};
    let fixture = super::tests::RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    let mut replay = Replay::new(Playback::new(seed, controller, 1..=223));
    replay.advance_before(&mut rows, &mut run, 222)?;
    let last = replay.turn_at(&mut rows, 222)?;
    publish_bar(&mut run, last, Held)?;
    assert_eq!(
        run.production.picture().err(),
        Some(game::state::render::Unsupported::Fade)
    );
    let mut restored = run.restore_room(222)?;
    let release = replay.turn_at(&mut rows, 223)?;
    publish_bar(&mut restored, release, Publishes)?;
    assert_eq!(restored.production.picture().err(), None);
    let video = &restored.view()?.video.video;
    assert_eq!(
        crate::replay::light::visible_brightness(&video.committed),
        15
    );
    assert!(
        published_bar(&restored) == recorded_bar(&release.current)?,
        "last held fade published"
    );
    Ok(())
}
