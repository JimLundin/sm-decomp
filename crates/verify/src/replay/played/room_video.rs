#[cfg(test)]
use crate::replay::played::rows::Playback;

mod witnesses;
use crate::replay::blackout::{observe::oam_bytes, standing::packed_oam};
pub(crate) use witnesses::{Lane, Picture, RoomVideoWitnesses};

#[cfg(test)]
use super::{open_rows, read_lock, tests::sources};
use game::production::played::{
    arrival::Readiness,
    room_video::{EnemyStaging, RoomVideo},
};
#[cfg(test)]
use import::rom::Rom;
use oracle_record::FrameRecord;

use super::{Observation, Outcome};
#[cfg(test)]
use game::production::played::room_video::ShaftOverlay;
use game::state::video::Video;

type Fields<'a> = (
    &'a mut Vec<super::Observation>,
    &'a mut Vec<super::Observation>,
);

const ENEMY_STAGING_WRAM: core::ops::Range<usize> = 0x7000..0x9800;

pub(crate) fn admit_enemy_staging(wram: &[u8]) -> Option<EnemyStaging> {
    if wram.get(ENEMY_STAGING_WRAM)?.iter().any(|&byte| byte != 0) {
        return None;
    }
    Some(EnemyStaging::Cleared)
}

#[cfg(test)]
pub(super) fn rom_words_match(bytes: &[u8], words: &[u16]) -> bool {
    words
        .iter()
        .copied()
        .flat_map(u16::to_le_bytes)
        .eq(bytes.iter().copied())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_sprite_strips_match_rom_and_native_publication() -> Result<(), Outcome> {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};
    use import::rom::RomAddress;

    let sources = sources();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let rom = rom.lorom();
    let word = rom.read(RomAddress::new(0x90, 0xc3b1), 2).unwrap();
    let beam = u16::from_le_bytes(word.try_into().unwrap());
    let beam = rom.read(RomAddress::new(0x9a, beam), 0x100).unwrap();
    let overlay = rom.read(RomAddress::new(0xb0, 0xc400), 0x400).unwrap();
    let lock = read_lock(&sources)?;
    let mut rows = open_rows(&sources, &lock, "any-ceres-arrival")?;
    let seed = rows.record(0)?;
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom)?,
        appearance: appearance::Content::load(&sources.rom)?,
    };
    let witnesses = crate::replay::played::witnesses::indexed()?;
    let mut run = Run::from_record(&seed, &content, &witnesses)?;
    let mut prior = seed;
    for (first, cut, range, rom) in [
        (1, 86, 0x6300..0x6380, beam),
        (87, 191, 0x7000..0x7200, overlay),
    ] {
        let controller = seed_controller(&prior)?;
        assert_eq!(
            run.through(&mut rows, Playback::new(prior, controller, first..=cut))?,
            (cut.saturating_sub(first).saturating_add(1), Stop::End)
        );
        prior = rows.record(cut)?;
        assert!(
            rom_words_match(rom, &prior.vram[range.clone()]),
            "native strip at {cut}"
        );
        let actual = &run.view()?.video.video.memory.vram[range];
        assert!(rom_words_match(rom, actual), "published strip at {cut}");
    }
    let controller = seed_controller(&prior)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, controller, 192..=222))?,
        (31, Stop::End)
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_overlay_placement_publishes_its_complete_strip() {
    let sources = sources();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let art = &crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .graphics
        .shaft;
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "chain-any-0010-DF8D").unwrap();
    let prior = rows.record(224).unwrap();
    let placed = rows.record(225).unwrap();
    let mut video = Video::default();
    video.memory.vram = prior.vram.to_vec();
    let before = video.clone();
    let strip = 0x7000..0x7200;

    let matches = prior.vram[strip.clone()] != placed.vram[strip.clone()];
    assert!(matches, "native strip changed");
    assert_eq!(ShaftOverlay::publish(&mut video, art), Some(()));
    let matches = video.memory.vram[strip.clone()] == placed.vram[strip.clone()];
    assert!(matches, "published strip");
    let source = rom
        .lorom()
        .read(import::rom::RomAddress::new(0xb0, 0xc400), 0x400)
        .unwrap();
    assert!(
        rom_words_match(source, &video.memory.vram[strip.clone()]),
        "ROM strip"
    );
    let matches = video.memory.vram[..strip.start] == before.memory.vram[..strip.start];
    assert!(matches, "prefix retained");
    let matches = video.memory.vram[strip.end..] == before.memory.vram[strip.end..];
    assert!(matches, "suffix retained");
    let matches = video.batch == before.batch;
    assert!(matches, "pending batch retained");
    let matches = video.committed == before.committed;
    assert!(matches, "registers retained");
    assert!(video.memory.cgram == before.memory.cgram && video.memory.oam == before.memory.oam);
}

pub(crate) fn compare(
    room: &RoomVideo,
    station: &game::production::played::station::State,
    frame: &super::Frame<'_>,
    (expected, actual): Fields<'_>,
) -> Result<(), super::Outcome> {
    let trace = frame.witnesses.room_video()?;
    let passing = frame.passing;
    let overlay_due = trace.overlay_placement.contains(frame.place);
    if overlay_due && !station.shaft_overlay() {
        return Err(super::Outcome::Difference {
            cut: frame.cut,
            field: "room-video.shaft-overlay-placement".into(),
        });
    }
    if overlay_due {
        compare_live_overlay(&room.video, frame, (expected, actual))?;
    }
    compare_shaft_picture(room, frame, trace, (expected, actual))?;
    compare_shaft_sheet(room, frame, trace)?;
    if let Some(field) = if trace
        .ridley_dma
        .iter()
        .any(|window| window.contains(frame.place))
    {
        Some("room-video.ridley-main-screen-dma")
    } else if trace.ridley_reset.contains(frame.place) {
        Some("room-video.ridley-main-screen-reset")
    } else {
        None
    } {
        compare_ridley_hdma(room, frame.current, field, frame.cut)?;
    }
    if matches!(passing.admitted.start, Readiness::StandardBackground { .. })
        || (trace.departure_layout.contains(frame.place) && room.standard_bg3().is_some())
    {
        compare_gameplay_tile_layout(room, frame.current, frame.cut)?;
    }
    if trace.shaft_transform.contains(frame.place) && room.standard_bg3().is_some() {
        compare_shaft_affine(room, frame.current, frame.cut)?;
        compare_shaft_bg2_scroll(&room.video, frame.current, frame.cut)?;
    }
    compare_shaft_raster(room, frame.current, expected, actual);
    if passing.admitted.enemy_tiles
        == game::production::played::passage::EnemyTileTransfer::Published
    {
        compare_door_enemy_tiles(room, frame.current, expected, actual)?;
    }
    compare_arrival(room, passing.admitted.start, frame, (expected, actual))
}

fn compare_live_overlay(
    video: &Video,
    frame: &super::Frame<'_>,
    observed: Fields<'_>,
) -> Result<(), super::Outcome> {
    let cut = frame.cut;
    let strip = 0x7000..0x7200;
    let expected = frame
        .current
        .vram
        .get(strip.clone())
        .ok_or_else(|| super::data_failure(Some(cut), "shaft overlay VRAM"))?;
    let field = "room-video.shaft-overlay-strip";
    let actual = video
        .memory
        .vram
        .get(strip)
        .ok_or_else(|| super::Outcome::Difference {
            cut,
            field: field.into(),
        })?;
    let bytes = |words: &[u16]| words.iter().copied().flat_map(u16::to_le_bytes).collect();
    record_pair(cut, field, (bytes(expected), bytes(actual)), observed)
}

fn compare_door_enemy_tiles(
    video: &RoomVideo,
    record: &FrameRecord,
    expected: &mut Vec<Observation>,
    actual: &mut Vec<Observation>,
) -> Result<(), Outcome> {
    let native = record
        .vram
        .get(0x6d00..0x8000)
        .ok_or_else(|| super::data_failure(None, "Ridley doorway object tiles"))?;
    let field = |words: &[u16]| Observation {
        field: "room-video.door-enemy-tiles".into(),
        bytes: words.iter().copied().flat_map(u16::to_le_bytes).collect(),
    };
    expected.push(field(native));
    let played = match video.video.memory.vram.get(0x6d00..0x8000) {
        Some(played) => played,
        None => &[],
    };
    actual.push(field(played));
    Ok(())
}

fn compare_ridley_hdma(
    video: &RoomVideo,
    record: &FrameRecord,
    scope: &str,
    cut: u64,
) -> Result<(), Outcome> {
    if video.idle_hdma().is_some()
        && crate::replay::landing_site::io_bytes(video.video.dma()[4]) != record.ppu.dma[4]
    {
        return Err(Outcome::Difference {
            cut,
            field: scope.into(),
        });
    }
    Ok(())
}

fn compare_gameplay_tile_layout(
    room: &RoomVideo,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let project = |registers: &game::state::video::Registers| {
        let [bg1, bg2, bg3, bg4] = registers.tilemaps;
        let [tiles12, tiles34] = registers.tile_bases;
        [
            registers.objects.0,
            bg1.0,
            bg2.0,
            bg3.0,
            bg4.0,
            tiles12.0,
            tiles34.0,
        ]
    };
    let [bg1, bg2, bg3, bg4] = record.ppu.bg_sc;
    let expected = [
        record.ppu.obsel,
        bg1,
        bg2,
        bg3,
        bg4,
        record.ppu.bg12nba,
        record.ppu.bg34nba,
    ];
    let wram = record
        .wram
        .get(..0x5f)
        .ok_or_else(|| super::data_failure(Some(cut), "gameplay tile mirrors"))?;
    let mirrors = [0x52, 0x58, 0x59, 0x5a, 0x5c, 0x5d, 0x5e].map(|offset| match wram.get(offset) {
        Some(&value) => value,
        None => 0,
    });
    for (actual, expected, field) in [
        (
            project(&room.video.committed),
            expected,
            "room-video.gameplay-tile-layout",
        ),
        (
            project(&room.video.batch.registers),
            mirrors,
            "room-video.gameplay-tile-mirrors",
        ),
    ] {
        if actual != expected {
            return Err(Outcome::Difference {
                cut,
                field: field.into(),
            });
        }
    }
    Ok(())
}

fn compare_shaft_affine(room: &RoomVideo, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    let [aa, ab, ba, bb, x, y] = record.ppu.m7;
    let live = room.video.committed.mode7;
    if live.matrix != [aa, ab, ba, bb] || live.centre != [x, y] {
        return Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-affine".into(),
        });
    }
    let mirrors =
        crate::source::REG_M7.map(|mirror| mirror.read(&record.wram).ok().map(u16::cast_signed));
    let pending = room.video.batch.registers.mode7;
    let matches = pending
        .matrix
        .into_iter()
        .chain(pending.centre)
        .zip(mirrors)
        .all(|(actual, expected)| expected == Some(actual));
    if mirrors.contains(&None) {
        return Err(super::data_failure(Some(cut), "shaft affine mirrors"));
    }
    if !matches {
        return Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-affine-mirrors".into(),
        });
    }
    Ok(())
}

pub(crate) fn compare_shaft_bg2_scroll(
    video: &Video,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let pending = video.batch.registers.scroll[1];
    if [pending.x, pending.y] != prepared_back_scroll(record)? {
        return Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-bg2-scroll-mirrors".into(),
        });
    }
    let live = video.committed.scroll[1];
    if [live.x, live.y] != record.ppu.bg_scroll[1] {
        return Err(Outcome::Difference {
            cut,
            field: "room-video.shaft-bg2-scroll".into(),
        });
    }
    Ok(())
}

pub(crate) fn prepared_back_scroll(record: &FrameRecord) -> Result<[u16; 2], Outcome> {
    let [x, y] = [0xb5, 0xb7].map(|offset| {
        super::word(
            &record.wram,
            crate::source::WramWord {
                name: "shaft BG2 scroll",
                offset,
            },
        )
    });
    Ok([x?, y?])
}

fn compare_arrival(
    video: &RoomVideo,
    readiness: Readiness,
    frame: &super::Frame<'_>,
    (expected, actual): Fields<'_>,
) -> Result<(), Outcome> {
    let super::Frame {
        previous, current, ..
    } = *frame;
    compare_idle_hdma(video, current, expected, actual);
    if readiness == Readiness::RoomEffects {
        let field = |bytes: &[u8]| Observation {
            field: "room-video.enemy-staging".into(),
            bytes: bytes.to_vec(),
        };
        let native = current
            .wram
            .get(ENEMY_STAGING_WRAM)
            .ok_or_else(|| super::data_failure(None, "enemy tile staging buffer"))?;
        expected.push(field(native));
        actual.push(field(video.staged_enemy_tiles().unwrap_or_default()));
    }
    let strip = if readiness == Readiness::BeamGraphics {
        Some((
            "room-video.beam-tiles",
            "room-video.beam-tile-dma",
            0x6300..0x6380,
        ))
    } else if readiness == Readiness::EnemyActors {
        Some((
            "room-video.arrival-overlay",
            "room-video.arrival-overlay-dma",
            0x7000..0x7200,
        ))
    } else {
        None
    };
    if let Some((tiles, descriptor, range)) = strip {
        let field = |words: &[u16]| Observation {
            field: tiles.into(),
            bytes: words.iter().copied().flat_map(u16::to_le_bytes).collect(),
        };
        let native = current
            .vram
            .get(range.clone())
            .ok_or_else(|| super::data_failure(None, "startup beam tile area"))?;
        expected.push(field(native));
        let played = match video.video.memory.vram.get(range) {
            Some(played) => played,
            None => &[],
        };
        actual.push(field(played));
        let dma = |channel: [u8; 11]| Observation {
            field: descriptor.into(),
            bytes: channel[..7].to_vec(),
        };
        expected.push(dma(current.ppu.dma[1]));
        actual.push(dma(crate::replay::landing_site::io_bytes(
            video.video.dma()[1],
        )));
    }
    compare_background(video, current, expected, actual)?;
    if let Some(words) = super::arrival::enemy_tiles_written(previous, current)? {
        compare_enemy_tiles(video, current, words, (expected, actual))?;
    }
    Ok(())
}

fn compare_idle_hdma(
    video: &RoomVideo,
    record: &oracle_record::FrameRecord,
    expected: &mut Vec<super::Observation>,
    actual: &mut Vec<super::Observation>,
) {
    let Some([channel5, channel6]) = video.idle_hdma() else {
        return;
    };
    for (field, physical, native) in [
        ("video.dma[5]", channel5, record.ppu.dma[5]),
        ("video.dma[6]", channel6, record.ppu.dma[6]),
    ] {
        expected.push(super::Observation {
            field: field.into(),
            bytes: native.to_vec(),
        });
        actual.push(super::Observation {
            field: field.into(),
            bytes: crate::replay::landing_site::io_bytes(physical).to_vec(),
        });
    }
}

fn compare_background(
    video: &RoomVideo,
    record: &oracle_record::FrameRecord,
    expected: &mut Vec<super::Observation>,
    actual: &mut Vec<super::Observation>,
) -> Result<(), super::Outcome> {
    if let Some(words) = video.standard_bg3() {
        let native = record
            .vram
            .get(0x4000..0x4800)
            .ok_or_else(|| super::data_failure(None, "standard BG3 tile area"))?;
        let field = |cells: &[u16]| super::Observation {
            field: "room-video.standard-bg3".into(),
            bytes: cells.iter().copied().flat_map(u16::to_le_bytes).collect(),
        };
        expected.push(field(native));
        actual.push(field(words));
    }
    Ok(())
}

fn compare_enemy_tiles(
    video: &RoomVideo,
    current: &oracle_record::FrameRecord,
    words: usize,
    (expected, actual): Fields<'_>,
) -> Result<(), super::Outcome> {
    let native = current
        .vram
        .get(0x6c00..0x6c00_usize.saturating_add(words))
        .ok_or_else(|| super::data_failure(None, "startup enemy tile area"))?;
    let field = |cells: &[u16]| super::Observation {
        field: "room-video.enemy-tiles".into(),
        bytes: cells.iter().copied().flat_map(u16::to_le_bytes).collect(),
    };
    expected.push(field(native));
    actual.push(field(video.uploaded_enemy_tiles().unwrap_or_default()));
    let dma = |channel: [u8; 11]| super::Observation {
        field: "room-video.enemy-tile-dma".into(),
        bytes: channel[..7].to_vec(),
    };
    expected.push(dma(current.ppu.dma[1]));
    actual.push(dma(crate::replay::landing_site::io_bytes(
        video.video.dma()[1],
    )));
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_produces_standard_background_before_hud() {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "any-ceres-arrival";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(0).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=1))
            .unwrap(),
        (1, Stop::End)
    );
    assert!(run.view().unwrap().video.standard_bg3().is_none());
    let prior = rows.record(1).unwrap();
    let controller = seed_controller(&prior).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, controller, 2..=2))
            .unwrap(),
        (1, Stop::End)
    );
    let written = run.view().unwrap().video.standard_bg3().unwrap().to_vec();
    let sampled = rows.record(2).unwrap();
    let matches = written == sampled.vram[0x4000..0x4800];
    assert!(matches, "standard BG3 native words");
    let video = run.view().unwrap().video;
    let transfer = video.standard_objects().unwrap();
    assert_eq!((transfer.accepted, transfer.committed), (5_881, 5_880));
    assert!(transfer.pending.is_some() && transfer.selected.is_some());
    let dma = crate::replay::landing_site::io_bytes(video.video.dma()[1]);
    assert_eq!(dma[..7], sampled.ppu.dma[1][..7]);
    let prefix = 0x6000..0x6000_usize.saturating_add(usize::from(transfer.committed / 2));
    let matches = video.video.memory.vram[prefix.clone()] == sampled.vram[prefix];
    assert!(matches, "interrupted standard object upload");

    let controller = seed_controller(&sampled).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(sampled, controller, 3..=85))
            .unwrap(),
        (83, Stop::End)
    );
    let video = run.view().unwrap().video;
    let transfer = video.standard_objects().unwrap();
    assert_eq!((transfer.accepted, transfer.committed), (11_776, 11_776));
    assert!(transfer.pending.is_none() && transfer.selected.is_none());
    let prefix = 0x6000..0x6000_usize.saturating_add(usize::from(transfer.committed / 2));
    let retained = rows.record(85).unwrap();
    let matches = video.video.memory.vram[prefix.clone()] == retained.vram[prefix];
    assert!(
        matches,
        "ROM-backed object words carried to the next sprite writer"
    );
    let controller = seed_controller(&retained).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(retained, controller, 86..=222))
            .unwrap(),
        (137, Stop::End)
    );
    let matches = run.view().unwrap().video.standard_bg3() == Some(written.as_slice());
    assert!(matches, "standard BG3 retained");
}

fn compare_shaft_sheet(
    room: &RoomVideo,
    frame: &super::Frame<'_>,
    trace: &RoomVideoWitnesses,
) -> Result<(), super::Outcome> {
    let super::Frame {
        current: record,
        cut,
        place,
        ..
    } = *frame;
    let sheet = ..0x4000;
    if trace.shaft_sheet.contains(place) {
        let expected = record
            .vram
            .get(sheet)
            .ok_or_else(|| super::data_failure(Some(cut), "shaft sheet VRAM"))?;
        if room.video.memory.vram.get(sheet) != Some(expected) {
            return Err(super::Outcome::Difference {
                cut,
                field: "room-video.shaft-sheet".into(),
            });
        }
    }
    if trace.bg2_shadow.contains(place) {
        let shadow = crate::source::BG2_TILEMAP_BUFFER
            .read(&record.wram)
            .map_err(|_| super::data_failure(Some(cut), "shaft BG2 shadow extent"))?;
        let expected = shadow
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes);
        if !matches!(room.shaft_bg2_shadow(), Some(words) if words.iter().copied().eq(expected)) {
            return Err(super::Outcome::Difference {
                cut,
                field: "room-video.shaft-bg2-shadow".into(),
            });
        }
    }
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_publishes_the_complete_shaft_sheet() {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "chain-any-0010-DF8D";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(0).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=224))
            .unwrap(),
        (224, Stop::End)
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_slide_latches_back_scroll_on_an_overrun() -> Result<(), super::Outcome> {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources)?;
    let row = "chain-any-0010-DF8D";
    let mut rows = open_rows(&sources, &lock, row)?;
    let seed = rows.record(0)?;
    let controller = seed_controller(&seed)?;
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom)?,
        appearance: appearance::Content::load(&sources.rom)?,
    };
    let witnesses = super::witnesses::indexed()?;
    let mut run = Run::from_record(&seed, &content, &witnesses)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=169))?,
        (169, Stop::End)
    );
    let mut previous = rows.record(169)?;
    let mut controller = seed_controller(&previous)?;
    for cut in 170..=233 {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        let (_, outputs) = run.step_with_outputs(&super::rows::Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        })?;
        compare_shaft_bg2_scroll(&run.view().unwrap().video.video, &current, cut)?;
        if cut == 172 {
            assert_eq!(current.nmi().unwrap().kind, oracle_record::NmiKind::Overrun);
            let expected: [game::state::video::VramTransfer; 0] = [];
            assert_eq!(outputs.serviced_vram, expected);
        }
        controller = controller.read(&current);
        previous = current;
    }
    Ok(())
}

fn compare_shaft_raster(
    video: &RoomVideo,
    record: &oracle_record::FrameRecord,
    expected: &mut Vec<super::Observation>,
    actual: &mut Vec<super::Observation>,
) {
    if !video.shaft_raster_finished() {
        return;
    }
    for (index, (channel, native)) in video.video.dma().iter().zip(&record.ppu.dma).enumerate() {
        if matches!(index, 2 | 3 | 7) {
            let field = format!("video.dma[{index}]");
            expected.push(super::Observation {
                field: field.clone(),
                bytes: native.to_vec(),
            });
            actual.push(super::Observation {
                field,
                bytes: crate::replay::landing_site::io_bytes(*channel).to_vec(),
            });
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_object_upload_reads_through_the_source_wrap() {
    use game::production::played::arrival::Readiness;

    let sources = sources();
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let graphics = &crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .graphics
        .standard;
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let prior = rows.record(1).unwrap();
    let interrupted = rows.record(2).unwrap();
    let finished = rows.record(3).unwrap();

    let Readiness::StandardBackground { accepted } =
        super::arrival::start(&prior, &interrupted).unwrap()
    else {
        panic!("the interrupted record has selected its next object read");
    };
    assert_eq!(
        super::arrival::start(&interrupted, &finished),
        Ok(Readiness::StandardObjectsFinished)
    );
    let mut video = RoomVideo::default();
    video.video.memory.vram.fill(0x1234);
    assert_eq!(video.standard_graphics(graphics, accepted), Some(()));
    let mapped_ram = interrupted.wram.get(..0x1200).unwrap();
    assert_eq!(
        video.finish_standard_objects(&graphics.sprites, mapped_ram),
        Some(())
    );
    let transfer = video.standard_objects().unwrap();
    assert_eq!((transfer.accepted, transfer.committed), (0x4000, 0x4000));
    assert!(transfer.pending.is_none() && transfer.selected.is_none());
    let matches = video.video.memory.vram[0x6000..] == finished.vram[0x6000..];
    assert!(
        matches,
        "complete standard object upload with the mapped source"
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_stages_enemies_and_initializes_idle_hdma() {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};
    use game::production::played::room_video::EnemyStaging;

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let mut boot = open_rows(&sources, &lock, "any-power-on").unwrap();
    assert_eq!(admit_enemy_staging(&boot.record(0).unwrap().wram), None);
    assert_eq!(
        admit_enemy_staging(&boot.record(257).unwrap().wram),
        Some(EnemyStaging::Cleared)
    );

    let row = "any-ceres-arrival";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(0).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=105))
            .unwrap(),
        (105, Stop::End)
    );
    assert!(run.view().unwrap().video.idle_hdma().is_none());
    assert!(run.view().unwrap().video.staged_enemy_tiles().is_none());

    let prior = rows.record(105).unwrap();
    let controller = seed_controller(&prior).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, controller, 106..=106))
            .unwrap(),
        (1, Stop::End)
    );
    assert!(run.view().unwrap().video.idle_hdma().is_some());
    assert!(run.view().unwrap().video.staged_enemy_tiles().is_some());
    let prior = rows.record(106).unwrap();
    let controller = seed_controller(&prior).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, controller, 107..=183))
            .unwrap(),
        (77, Stop::End)
    );
    assert_eq!(
        run.view()
            .unwrap()
            .video
            .uploaded_enemy_tiles()
            .map(<[_]>::len),
        Some(0)
    );
    let prior = rows.record(183).unwrap();
    let controller = seed_controller(&prior).unwrap();
    let mut occupied = run.clone();
    occupied.edit_room(|(_, room, ..)| room.video.memory.vram[0x6c00..0x8000].fill(u16::MAX));
    for candidate in [&mut run, &mut occupied] {
        assert_eq!(
            candidate
                .through(
                    &mut rows,
                    Playback::new(prior.clone(), controller, 184..=188)
                )
                .unwrap(),
            (5, Stop::End)
        );
        assert_eq!(
            candidate
                .view()
                .unwrap()
                .video
                .uploaded_enemy_tiles()
                .map(<[_]>::len),
            Some(0x1400)
        );
    }
}

fn overlay_prefix(raw: &[u8], pieces: u8, cut: u64) -> Result<Vec<u8>, Outcome> {
    let bad = || super::data_failure(Some(cut), "shaft overlay OAM prefix");
    let (low, high) = raw.split_at_checked(512).ok_or_else(bad)?;
    let count = usize::from(pieces);
    let mut prefix = low.get(..count.saturating_mul(4)).ok_or_else(bad)?.to_vec();
    let flags = high.get(..count.div_ceil(4)).ok_or_else(bad)?;
    prefix.extend(flags);
    let used = (pieces % 4).wrapping_mul(2);
    if used != 0
        && let Some(last) = prefix.last_mut()
    {
        *last &= (1_u8 << used).wrapping_sub(1);
    }
    Ok(prefix)
}

fn platform_low(words: &[u16]) -> Vec<u8> {
    words.iter().map(|word| word.to_le_bytes()[0]).collect()
}

fn compare_shaft_picture(
    room: &RoomVideo,
    frame: &super::Frame<'_>,
    trace: &RoomVideoWitnesses,
    (expected, actual): Fields<'_>,
) -> Result<(), super::Outcome> {
    let super::Frame {
        current: record,
        cut,
        place,
        ..
    } = *frame;
    if let Some(&picture) = trace.picture(place) {
        let (lane, slot, pieces, field) = match picture {
            Picture::Prepare => (
                Lane::Prepared,
                0,
                trace.overlay_pieces,
                "room-video.shaft-overlay-prepared",
            ),
            Picture::Publish => (
                Lane::Published,
                0,
                trace.overlay_pieces,
                "room-video.shaft-overlay-published",
            ),
            Picture::FirstEffect { lane, slot } => {
                (lane, slot, 1, "room-video.shaft-effects-first")
            }
            Picture::Overlay { slot } => (
                Lane::Prepared,
                slot,
                trace.overlay_pieces,
                "room-video.shaft-overlay-after-effects",
            ),
        };
        let (oam, native) = match lane {
            Lane::Prepared => (
                &room.video.batch.oam,
                record
                    .wram
                    .get(super::super::ridley_warning_native::SHADOW_OAM)
                    .ok_or_else(|| super::data_failure(Some(cut), "shaft shadow OAM"))?,
            ),
            Lane::Published => (&room.video.memory.oam, record.oam.as_ref()),
        };
        let produced = oam_bytes(oam);
        if matches!(picture, Picture::Prepare | Picture::Publish) {
            record_pair(
                cut,
                field,
                (
                    overlay_prefix(native, pieces, cut)?,
                    overlay_prefix(&produced, pieces, cut)?,
                ),
                (expected, actual),
            )?;
            record_pair(
                cut,
                "room-video.shaft-platform-pending",
                (
                    Vec::from([u8::from(matches!(picture, Picture::Prepare))]),
                    Vec::from([u8::from(room.pending_platform().is_some())]),
                ),
                (expected, actual),
            )?;
        } else {
            let start = usize::from(slot);
            let span = start..start.saturating_add(usize::from(pieces));
            compare_packed_picture(cut, field, span, (native, &produced))?;
        }
    }
    if trace.platform.iter().any(|window| window.contains(place)) {
        let span = 0x060e..0x0612;
        let native = record
            .vram
            .get(span.clone())
            .ok_or_else(|| super::data_failure(Some(cut), "shaft platform VRAM"))?;
        let played = room
            .video
            .memory
            .vram
            .get(span)
            .ok_or_else(|| super::data_failure(Some(cut), "played platform VRAM"))?;
        record_pair(
            cut,
            "room-video.shaft-platform-low",
            (platform_low(native), platform_low(played)),
            (expected, actual),
        )?;
    }
    Ok(())
}

fn compare_packed_picture(
    cut: u64,
    field: &str,
    span: core::ops::Range<usize>,
    (native, produced): (&[u8], &[u8]),
) -> Result<(), Outcome> {
    let observed = packed_oam(native, span.clone())
        .ok_or_else(|| super::data_failure(Some(cut), "shaft native OAM span"))?;
    if packed_oam(produced, span).as_ref() != Some(&observed) {
        return Err(Outcome::Difference {
            cut,
            field: field.into(),
        });
    }
    Ok(())
}

fn record_pair(
    cut: u64,
    field: &str,
    (native, played): (Vec<u8>, Vec<u8>),
    (expected, actual): Fields<'_>,
) -> Result<(), super::Outcome> {
    if native != played {
        return Err(super::Outcome::Difference {
            cut,
            field: field.into(),
        });
    }
    expected.push(super::Observation {
        field: field.into(),
        bytes: native,
    });
    actual.push(super::Observation {
        field: field.into(),
        bytes: played,
    });
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_prepares_then_publishes_the_shaft_picture() {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "chain-any-0010-DF8D";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let seed = rows.record(0).unwrap();
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=238))
            .unwrap(),
        (238, Stop::End)
    );
    let prior = rows.record(238).unwrap();
    let controller = seed_controller(&prior).unwrap();
    let before = run.view().unwrap().video.video.memory.clone();
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, controller, 239..=239))
            .unwrap(),
        (1, Stop::End)
    );
    let held = run.view().unwrap().video.video.memory == before;
    assert!(held, "the interrupted cut holds physical video");

    let mut restored = super::shaft_native::indexed::restore(&run, 239).unwrap();
    let pending = run.view().unwrap().video.video.batch.clone();

    let clocks = |run: &Run| {
        super::shaft_native::clocks(&run.view().unwrap().state.station.actors).collect::<Vec<_>>()
    };
    let before_clocks = clocks(&run);
    let interrupted = rows.record(239).unwrap();
    let native_count = super::super::blackout::word(&interrupted.wram, 0x0590).unwrap();
    assert_eq!(pending.sprites.0 * 4, native_count);
    let owned = 0..usize::from(pending.sprites.0);
    let sprites = super::super::blackout::standing::packed_oam;
    let oam = super::super::blackout::observe::oam_bytes;
    let native = interrupted
        .wram
        .get(super::super::ridley_warning_native::SHADOW_OAM)
        .unwrap();
    assert!(
        sprites(&oam(&pending.oam), owned.clone()) == sprites(native, owned.clone()),
        "complete prepared prefix at hall 239"
    );

    let controller = seed_controller(&interrupted).unwrap();
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(interrupted.clone(), controller, 240..=240)
        )
        .unwrap(),
        (1, Stop::End)
    );
    assert_eq!(
        restored
            .through(&mut rows, Playback::new(interrupted, controller, 240..=240))
            .unwrap(),
        (1, Stop::End)
    );
    let video = &run.view().unwrap().video.video;
    let mut finished = pending;
    finished.finalise_oam().unwrap();
    assert!(
        video.memory.oam == finished.oam,
        "publish the interrupted OAM once"
    );
    assert_eq!(video.batch.sprites.0, 0);
    let native = rows.record(240).unwrap();
    assert!(
        sprites(&oam(&video.memory.oam), owned.clone()) == sprites(&native.oam, owned),
        "complete published prefix at hall 240"
    );

    assert_eq!(clocks(&run), before_clocks);
    let same = run.view().unwrap().video == restored.view().unwrap().video;
    assert!(same, "the restored pending picture publishes identically");

    let completed = rows.record(240).unwrap();
    let controller = seed_controller(&completed).unwrap();
    let passage = rows.record(278).unwrap();
    let reached = run.witness_through(
        &mut rows,
        Playback::new(completed, controller, 241..=440),
        |run, cut, _| compare_published_passage_prefix(run.view().unwrap().video, &passage, cut),
    );
    assert_eq!(reached.unwrap(), (200, Stop::End));
}

#[cfg(test)]
fn compare_published_passage_prefix(
    room: &RoomVideo,
    record: &oracle_record::FrameRecord,
    cut: u64,
) -> Result<(), super::Outcome> {
    if cut == 278 {
        let published = oam_bytes(&room.video.memory.oam);
        if packed_oam(&published, 0..22) != packed_oam(&record.oam, 0..22) {
            return Err(super::Outcome::Difference {
                cut,
                field: "room-video.shaft-passage-prefix".into(),
            });
        }
    }
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn locked_shaft_publishes_timer_then_standing() -> Result<(), super::Outcome> {
    use super::{Run, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources)?;
    let row = "chain-any-0010-DF8D";
    let mut rows = open_rows(&sources, &lock, row)?;
    let seed = rows.record(0)?;
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom)?,
        appearance: appearance::Content::load(&sources.rom)?,
    };
    let witnesses = crate::replay::played::witnesses::indexed()?;
    let mut run = Run::from_record(&seed, &content, &witnesses)?;
    let mut controller = seed_controller(&seed)?;
    let mut previous = seed;
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let first_locked = 444;
    let final_overrun = 518;
    let (assets, places) = crate::replay::cartridge::with_places(&rom)?;
    let vents = &assets.looks.shaft_vents.figures;
    let mut retained = 24;
    for cut in 1..=final_overrun {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        run.step(&super::rows::Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        })?;
        if cut >= first_locked {
            assert_eq!(row, "chain-any-0011-DF45");
            assert_eq!(local, cut - first_locked + 165);
            super::super::blackout::standing::compare_live(
                &run.view().unwrap().video.video,
                &current,
                rom.lorom(),
                local,
                &places.samus_standing_sources,
            )?;
            super::steam::mounted_picture::compare_live_written(
                (&previous, &current),
                &run.view().unwrap().video.video,
                vents,
                &mut retained,
            )?;
        }
        controller = controller.read(&current);
        previous = current;
    }
    assert!(
        matches!(&run.view().unwrap().state.blackout, Some(blackout) if blackout.awaits_blank())
    );
    super::tests::diagnostic(format_args!(
        "LOCKED_SHAFT hall=0..{final_overrun} shaft=165..239 cuts={}",
        final_overrun - first_locked + 1
    ));
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn return_hall_scrolls_live_bg1() {
    assert_bg1("chain-any-0010-DF8D", 169, 224);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn earlier_return_rooms_bg1() {
    assert_bg1("chain-any-0007-E06B", 0, 1078);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn opening_shaft_starts_rightward_bg1_slide() {
    assert_bg1("chain-any-0001-DF45", 302, 367);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn fresh_arrival_produces_retained_bg1() {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "any-ceres-arrival";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(0).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let end = 4702;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=end))
            .unwrap(),
        (end, Stop::End)
    );
    let actual = &run.view().unwrap().video.video.memory.vram[0x5000..0x5800];
    let native = rows.record(end).unwrap();
    let expected = &native.vram[0x5000..0x5800];
    let differs = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
    assert_eq!(differs, 0, "room-video.bg1 at hall endpoint");
}

#[cfg(test)]
fn assert_bg1(row: &str, origin: u64, end: u64) {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(0).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=origin))
            .unwrap(),
        (origin, Stop::End)
    );

    let page = 0x5000..0x5800;
    let mut previous = rows.record(origin).unwrap();
    run.edit_room(|(_, room, ..)| {
        room.video.memory.vram[page.clone()].copy_from_slice(&previous.vram[page.clone()]);
    });
    for cut in origin.saturating_add(1)..=end {
        let current = rows.record(cut).unwrap();
        let controller = seed_controller(&previous).unwrap();
        assert_eq!(
            run.through(&mut rows, Playback::new(previous, controller, cut..=cut))
                .unwrap(),
            (1, Stop::End)
        );
        let expected = &current.vram[page.clone()];
        let actual = &run.view().unwrap().video.video.memory.vram[page.clone()];
        let differs = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
        assert_eq!(differs, 0, "room-video.bg1 at {row} cut {cut}");
        previous = current;
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_display_events_match_native_cuts() {
    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let mut rows = open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let events = [
        (86, Readiness::BeamGraphics),
        (106, Readiness::RoomEffects),
        (184, Readiness::EnemyGraphics),
        (185, Readiness::EnemyGraphics),
        (186, Readiness::EnemyGraphics),
        (187, Readiness::EnemyGraphics),
        (188, Readiness::EnemyGraphics),
        (191, Readiness::EnemyActors),
    ];
    for (cut, event) in events {
        let before = rows.record(cut - 1).unwrap();
        let after = rows.record(cut).unwrap();
        assert_eq!(
            super::arrival::start(&before, &after),
            Ok(event),
            "cut {cut}"
        );
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn ridley_doorway_publishes_the_selected_enemy_sheets() {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "chain-any-0005-E06B";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(0).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=177))
            .unwrap(),
        (177, Stop::End)
    );
    let before = run.view().unwrap().video.video.memory.vram.clone();

    let prior = rows.record(177).unwrap();
    let current = rows.record(178).unwrap();
    assert_eq!(
        super::platform::door_enemy_tiles(&prior, &current),
        game::production::played::passage::EnemyTileTransfer::Published
    );
    let controller = seed_controller(&prior).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(prior, controller, 178..=178))
            .unwrap(),
        (1, Stop::End)
    );
    let published = &run.view().unwrap().video.video;
    let same = published.memory.vram[..0x6d00] == before[..0x6d00];
    assert!(same, "the doorway preserves the preceding VRAM");
    let same = published.memory.vram[0x6d00..] == current.vram[0x6d00..];
    assert!(same, "the doorway publishes both sheets");

    let restored: Box<Video> =
        canonical::from_bytes(&canonical::try_to_bytes(published).unwrap()).unwrap();
    let same = restored.as_ref() == published.as_ref();
    assert!(same, "the physical video checkpoint preserves both sheets");
    run.edit_room(|(_, room, ..)| room.video = restored);
    let controller = seed_controller(&current).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(current, controller, 179..=181))
            .unwrap(),
        (3, Stop::End)
    );
    let native = rows.record(181).unwrap();
    let same = run.view().unwrap().video.video.memory.vram[0x6d00..] == native.vram[0x6d00..];
    assert!(same, "the sheets carry through actor placement");
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_object_upload_restores_the_live_video() {
    use super::{Run, Stop, appearance, movement, ordinary, seed_controller};

    let sources = sources();
    let lock = read_lock(&sources).unwrap();
    let row = "chain-any-0006-E0B5";
    let mut rows = open_rows(&sources, &lock, row).unwrap();
    let seed = rows.record(1270).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let controller = seed_controller(&seed).unwrap();
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1271..=1271))
            .unwrap(),
        (1, Stop::End)
    );
    let previous = rows.record(1271).unwrap();
    let published = &run.view().unwrap().video.video;
    let same = published.memory.vram[0x7e00..0x7f00] == previous.vram[0x7e00..0x7f00];
    assert!(same, "the first warning sheet reaches carried VRAM");
    let mut restored = run.clone();
    restored.edit_room(|(_, room, ..)| {
        room.video = canonical::from_bytes(&canonical::try_to_bytes(published).unwrap()).unwrap();
    });
    let controller = seed_controller(&previous).unwrap();
    for run in [&mut run, &mut restored] {
        assert_eq!(
            run.through(
                &mut rows,
                Playback::new(previous.clone(), controller, 1272..=1277)
            )
            .unwrap(),
            (6, Stop::End)
        );
    }
    let same = restored.view().unwrap().video == run.view().unwrap().video;
    assert!(
        same,
        "the remaining sheets match after restoring physical video"
    );
}
