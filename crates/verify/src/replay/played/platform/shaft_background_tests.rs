#![cfg(test)]

use super::*;
use crate::lock::Lock;
use crate::replay::played::ReplayStop;
use crate::replay::sprites::TILE_WORDS;
use data::assets::art::Cell;
use game::state::video::Video;
use rooms::doors::Door;
use std::path::Path;
use types::DoorwayId;

#[test]
#[ignore = "requires the pinned record cache and player ROM"]
fn shaft_background_carries_across_native_fetch_cuts() {
    let cache = std::env::var("SM_CACHE").unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lock =
        Lock::parse(&std::fs::read_to_string(root.join("scenarios/locks/lsnes.toml")).unwrap())
            .unwrap();
    let mut rows =
        super::super::rows::Rows::open(&lock, &root, Path::new(&cache), "chain-any-0010-DF8D")
            .unwrap();
    let fetching = Doors::Passing(Passage {
        phase: Phase::Arriving {
            placed: rooms::doors::ArrivalPlacement::Placed,
            n: WorkFrames::HIGHEST,
        },
        door: Door {
            doorway: DoorwayId(0),
            items_dark: rooms::doors::ItemVisibility::Visible,
        },
        arrival: None,
        slide_frames: 0,
        contents: rooms::doors::ContentsProgress::BeforeSet,
        pending_draws: 0,
        pending_music: Vec::new(),
    });
    let witnesses = rows.witnesses().unwrap();
    let trace = &witnesses.shaft().unwrap().background;
    let initial = ShaftBackground::default();
    let path = std::env::var("SM_ROM").unwrap();
    let rom = import::rom::Rom::new(std::fs::read(path).unwrap()).unwrap();
    let effects = &crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .graphics
        .shaft_effects;
    let source = rom
        .lorom()
        .read(import::rom::RomAddress::new(0x8a, 0xb279), 0x840)
        .unwrap();
    let mut background = BackgroundReplay {
        state: initial,
        video: Video::default(),
    };
    let origin = rows.record(221).unwrap();
    background.video.memory.vram = origin.vram.to_vec().try_into().unwrap();
    for cut in 222..=278 {
        let current = rows.record(cut).unwrap();
        let transition = background.advance(shaft_background(&current, &fetching), effects);
        background.check_layout(trace, &current, cut);
        if transition == BackgroundTransition::TransferredEffects {
            let words = background
                .video
                .memory
                .vram
                .as_slice()
                .get(0x5be0..0x6000)
                .expect("shaft effect words");
            assert!(
                super::super::room_video::rom_words_match(source, words),
                "ROM effects at {cut}"
            );
        }
        if (225..=227).contains(&cut) {
            assert_eq!(
                background.video.memory.vram.as_slice().get(0x4800..0x5000),
                current.vram.get(0x4800..0x5000),
                "BG2 holds at {cut}"
            );
        }
        if cut == 227 {
            let prepared = source::BG_TILEMAP_BUFFER.read(&current.wram).unwrap();
            let (chunks, _) = prepared.as_chunks::<2>();
            let words: Vec<u16> = chunks.iter().copied().map(u16::from_le_bytes).collect();
            let split = words
                .iter()
                .position(|&word| word == 0x0338)
                .expect("prepared boundary is missing");
            assert_eq!(split, 477);
            assert_eq!(
                words.iter().take(split).position(|&word| word != 0x184e),
                None,
                "prepared prefix relative word"
            );
            assert_eq!(
                words.iter().skip(split).position(|&word| word != 0x0338),
                None,
                "prepared suffix relative word"
            );
        }
    }
}

struct BackgroundReplay {
    state: ShaftBackground,
    video: Video,
}

#[derive(PartialEq, Eq)]
enum BackgroundTransition {
    TransferredEffects,
    Other,
}

impl BackgroundReplay {
    fn advance(&mut self, work: ShaftBackground, effects: &[Cell]) -> BackgroundTransition {
        let before = self.state;
        self.state.advance(work);
        if self.state != before {
            self.state
                .install_background(
                    &mut self.video,
                    effects,
                    game::production::played::RoomDisplay::Encode,
                )
                .unwrap();
        }
        match (self.state, before) {
            (ShaftBackground::EffectsTransferred, previous)
                if previous != ShaftBackground::EffectsTransferred =>
            {
                BackgroundTransition::TransferredEffects
            }
            _ => BackgroundTransition::Other,
        }
    }

    fn check_layout(
        &self,
        trace: &super::super::witnesses::shaft::Background,
        record: &FrameRecord,
        cut: u64,
    ) {
        if cut >= trace.effects_from && !trace.interrupted_shadow.contains(&cut) {
            let shadow = source::BG_TILEMAP_BUFFER.read(&record.wram).unwrap();
            let (chunks, _) = shadow.as_chunks::<2>();
            let words = chunks.iter().copied().map(u16::from_le_bytes);
            let value = self.state.shadow_word().unwrap();
            assert_eq!(
                words.into_iter().position(|word| word != value),
                None,
                "shaft staging at {cut}"
            );
        }
        if cut >= trace.effects_from {
            let span = 0x5880..0x6000;
            let matches =
                self.video.memory.vram.as_slice().get(span.clone()) == record.vram.get(span);
            assert!(matches, "shaft effect encoding at {cut}");
        }
        if cut >= trace.tiles_from {
            let span = 0x4800..0x5000;
            let matches =
                self.video.memory.vram.as_slice().get(span.clone()) == record.vram.get(span);
            assert!(matches, "shaft backdrop layout at {cut}");
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_backdrop_reads_the_published_upper_picture() -> Result<(), Outcome> {
    use crate::replay::played::{rows::Playback, seed_controller, tests::RoomFixture};

    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("chain-any-0010-DF8D", 0)?;
    let controller = seed_controller(&seed)?;
    let cut = 228;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=cut))?,
        ReplayStop::expected_end(cut)
    );
    let state = run.view()?.state.room_tiles;
    let mut room = run.view()?.video.clone();
    assert_eq!(
        room.standard_objects(),
        None,
        "room.standard_objects() must be None"
    );
    let mut sample = rows.record(cut)?;
    let witnesses = rows.witnesses()?;
    let trace = &witnesses.shaft()?.background;
    let display = crate::ppu::registers(&sample.ppu);
    let backdrop = TiledLayer::at(
        &display,
        BACK_LAYER,
        display
            .scroll
            .get(BACK_LAYER)
            .copied()
            .expect("back scroll"),
    )?;
    let foreground = TiledLayer::at(
        &display,
        FRONT_LAYER,
        display
            .scroll
            .get(FRONT_LAYER)
            .copied()
            .expect("front scroll"),
    )?;
    let native = (sample.vram.as_ref(), sample.cgram.as_ref());
    let point = (1..=31)
        .flat_map(|y| (0..SCREEN_COLUMNS).map(move |x| [x, y]))
        .find(|&point| {
            visible_backdrop(
                backdrop.pixel(point, native).unwrap(),
                foreground.pixel(point, native).unwrap(),
            )
            .is_some()
        })
        .unwrap();
    let sampled = backdrop.square(point).address;
    let cell = Cell::from_tilemap_word(
        sample
            .vram
            .get(sampled)
            .copied()
            .expect("sampled backdrop cell"),
    );
    let pattern = backdrop.tile_address(cell.tile);
    compare_shaft_background(trace, (state, &room), &sample, cut)?;

    room.video.committed.tilemaps[BACK_LAYER] = game::state::video::TilemapBase(0);
    room.video.committed.tile_bases[0].0 ^= 0x10;
    room.video.memory.vram.as_mut_slice()[0x5fff] ^= u16::MAX;
    room.video.memory.vram.as_mut_slice()[0x4bff] ^= u16::MAX;
    sample.wram[usize::try_from(source::BG_TILEMAP_BUFFER.offset).unwrap()] ^= u8::MAX;
    compare_shaft_background(trace, (state, &room), &sample, cut)?;

    room.video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(pattern..pattern.strict_add(TILE_WORDS))
        .expect("sampled backdrop pattern")
        .fill(0);
    assert_eq!(
        compare_shaft_background(trace, (state, &room), &sample, cut),
        Err(Outcome::Difference {
            cut,
            field: "shaft-entry.hud-backdrop".into()
        }),
    );
    assert_eq!(
        compare_shaft_background(
            trace,
            (ShaftBackground::EffectsTransferred, &room),
            &sample,
            cut
        ),
        Err(Outcome::Difference {
            cut,
            field: "shaft-entry.background-readiness".into()
        }),
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn carried_shaft_backdrop_reads_the_published_map_and_bank() -> Result<(), Outcome> {
    use crate::replay::played::{rows::Playback, seed_controller, tests::RoomFixture};

    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, seed) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&seed)?;
    let cut = 4706;
    assert_eq!(
        run.through(&mut rows, Playback::new(seed, controller, 1..=cut))?,
        ReplayStop::expected_end(cut)
    );
    assert_eq!(
        rows.place(cut)?,
        crate::replay::played::rows::RowLocation::new("chain-any-0010-DF8D".to_owned(), 228)
    );
    let room = run.view()?.video;
    assert_ne!(
        room.standard_objects(),
        None,
        "room.standard_objects() must not be None"
    );
    let sample = rows.record(cut)?;
    let mut wrong_map = room.clone();
    wrong_map.video.committed.tilemaps[BACK_LAYER] = game::state::video::TilemapBase(0);
    let mut wrong_bank = room.clone();
    wrong_bank.video.committed.tile_bases[0].0 ^= 0x10;
    for wrong in [&wrong_map, &wrong_bank] {
        assert_eq!(
            compare_shaft_hud_backdrop(wrong, &sample, 228),
            Err(Outcome::Difference {
                cut: 228,
                field: "shaft-entry.hud-backdrop".into()
            })
        );
    }
    let mut equivalent = room.clone();
    let backdrop = TiledLayer::from_screen(&room.video.committed, BACK_LAYER)?;
    equivalent
        .video
        .memory
        .vram
        .as_mut_slice()
        .copy_within(backdrop.map(), 0x6800);
    equivalent.video.committed.tilemaps[BACK_LAYER] = game::state::video::TilemapBase(0x69);
    compare_shaft_hud_backdrop(&equivalent, &sample, 228)?;
    Ok(())
}
