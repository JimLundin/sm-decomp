#![cfg(test)]

use super::{
    BACK_LAYER, FRONT_LAYER, SCREEN_COLUMNS, compare_hud_backdrop, compare_shaft_background,
    ready_shaft_background, shaft_background, visible_backdrop,
};
use crate::lock::Lock;
use crate::replay::played::ReplayStop;
use crate::replay::played::background::TiledLayer;
use crate::replay::played::tests::flip_word;
use crate::replay::result::Outcome;
use crate::replay::sprites::TILE_WORDS;
use crate::source;
use data::assets::art::Cell;
use game::production::played::{ShaftBackground, room_video::RoomVideo};
use game::state::video::Video;
use oracle_record::FrameRecord;
use rooms::doors::Door;
use rooms::doors::{ArrivingFrames, Doors, Passage, Phase};
use std::ops::BitXorAssign;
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
    let fetching = fetching_doors();
    let witnesses = rows.witnesses().unwrap();
    let trace = &witnesses.shaft().unwrap().background;
    let initial = ShaftBackground::Pending;
    let ShaftSources { effects, source } = shaft_sources();
    let origin = rows.record(221).unwrap();
    let mut background = BackgroundReplay {
        state: initial,
        video: Video {
            memory: game::state::video::VideoMemory {
                vram: origin.vram.try_into().unwrap(),
                ..game::state::video::VideoMemory::default()
            },
            ..Video::default()
        },
    };
    for cut in 222..=278 {
        let current = rows.record(cut).unwrap();
        let transition = background.advance(shaft_background(&current, &fetching), &effects);
        background.check_layout(trace, &current, cut);
        if transition == BackgroundTransition::TransferredEffects {
            background.check_effect_words(&source, cut);
        }
        if (225..=227).contains(&cut) {
            background.check_bg2_held(&current, cut);
        }
        if cut == 227 {
            check_prepared_split(&current);
        }
    }
}

struct ShaftSources {
    effects: Vec<Cell>,
    source: Vec<u8>,
}

fn shaft_sources() -> ShaftSources {
    let path = std::env::var("SM_ROM").unwrap();
    let rom = import::rom::Rom::new(std::fs::read(path).unwrap()).unwrap();
    let effects = crate::replay::cartridge::from_rom(&rom)
        .unwrap()
        .ceres
        .graphics
        .shaft_effects;
    let source = rom
        .lorom()
        .read(import::rom::RomAddress::new(0x8a, 0xb279), 0x840)
        .unwrap()
        .to_vec();
    ShaftSources { effects, source }
}

fn fetching_doors() -> Doors {
    Doors::Passing(Passage {
        phase: Phase::Arriving {
            placed: rooms::doors::ArrivalPlacement::Placed,
            n: ArrivingFrames::HIGHEST,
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
    })
}

fn check_prepared_split(current: &FrameRecord) {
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
    fn check_effect_words(&self, source: &[u8], cut: u64) {
        let words = self
            .video
            .memory
            .vram
            .as_slice()
            .get(0x5be0..0x6000)
            .expect("shaft effect words");
        assert!(
            super::super::room_video::le_bytes(words) == source,
            "ROM effects at {cut}"
        );
    }

    fn check_bg2_held(&self, current: &FrameRecord, cut: u64) {
        assert_eq!(
            self.video.memory.vram.as_slice().get(0x4800..0x5000),
            current.vram.get(0x4800..0x5000),
            "BG2 holds at {cut}"
        );
    }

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
            (ShaftBackground::EffectsTransferred, ShaftBackground::EffectsTransferred) => {
                BackgroundTransition::Other
            }
            (ShaftBackground::EffectsTransferred, _) => BackgroundTransition::TransferredEffects,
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
            assert!(
                self.video.memory.vram.as_slice().get(span.clone()) == record.vram.get(span),
                "shaft effect encoding at {cut}"
            );
        }
        if cut >= trace.tiles_from {
            let span = 0x4800..0x5000;
            assert!(
                self.video.memory.vram.as_slice().get(span.clone()) == record.vram.get(span),
                "shaft backdrop layout at {cut}"
            );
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
    let pattern = visible_backdrop_pattern(&sample)?;
    let ready = ready_shaft_background(trace, state, cut)?;
    compare_shaft_background(ready, &room, &sample, cut)?;

    disturb_unread(&mut room, &mut sample);
    compare_shaft_background(ready, &room, &sample, cut)?;

    blank_pattern(&mut room, pattern);
    assert_eq!(
        compare_shaft_background(ready, &room, &sample, cut),
        difference(cut, "shaft-entry.hud-backdrop"),
    );
    assert_unready_refused(trace, cut);
    Ok(())
}

fn assert_unready_refused(trace: &crate::replay::played::witnesses::shaft::Background, cut: u64) {
    assert_eq!(
        ready_shaft_background(trace, ShaftBackground::EffectsTransferred, cut).err(),
        difference(cut, "shaft-entry.background-readiness").err(),
    );
}

fn mapped_back(
    registers: game::state::video::Registers,
    base: game::state::video::TilemapBase,
) -> game::state::video::Registers {
    let mut tilemaps = registers.tilemaps;
    tilemaps[BACK_LAYER] = base;
    game::state::video::Registers {
        tilemaps,
        ..registers
    }
}

fn other_tile_bank(registers: game::state::video::Registers) -> game::state::video::Registers {
    let mut tile_bases = registers.tile_bases;
    tile_bases[0] = game::state::video::TileBases(tile_bases[0].0 ^ 0x10);
    game::state::video::Registers {
        tile_bases,
        ..registers
    }
}

fn recommit(room: &mut RoomVideo, committed: game::state::video::Registers) {
    let video = std::mem::take(&mut room.video);
    room.restore_video(Box::new(game::state::video::Video {
        committed,
        ..*video
    }));
}

fn disturb_unread(room: &mut RoomVideo, sample: &mut FrameRecord) {
    recommit(
        room,
        other_tile_bank(mapped_back(
            room.video.committed,
            game::state::video::TilemapBase(0),
        )),
    );
    flip_word(&mut room.video.memory.vram, 0x5fff, u16::MAX);
    flip_word(&mut room.video.memory.vram, 0x4bff, u16::MAX);
    let buffer = usize::try_from(source::BG_TILEMAP_BUFFER.offset).unwrap();
    sample
        .wram
        .get_mut(buffer)
        .expect("the tilemap buffer is in WRAM")
        .bitxor_assign(u8::MAX);
}

fn blank_pattern(room: &mut RoomVideo, pattern: usize) {
    room.video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(pattern..pattern.strict_add(TILE_WORDS))
        .expect("sampled backdrop pattern")
        .fill(0);
}

fn difference(cut: u64, field: &str) -> Result<(), Outcome> {
    Err(Outcome::Difference {
        cut,
        field: field.into(),
    })
}

fn check_wrong_layers(room: &RoomVideo, sample: &FrameRecord) {
    let mut wrong_map = room.clone();
    recommit(
        &mut wrong_map,
        mapped_back(room.video.committed, game::state::video::TilemapBase(0)),
    );
    let mut wrong_bank = room.clone();
    recommit(&mut wrong_bank, other_tile_bank(room.video.committed));
    for wrong in [&wrong_map, &wrong_bank] {
        assert_eq!(
            compare_hud_backdrop(wrong, sample, 228),
            Err(Outcome::Difference {
                cut: 228,
                field: "shaft-entry.hud-backdrop".into()
            })
        );
    }
}

fn visible_backdrop_pattern(sample: &FrameRecord) -> Result<usize, Outcome> {
    let display = crate::ppu::registers(&sample.ppu);
    let backdrop = TiledLayer::at(&display, BACK_LAYER, display.scroll[BACK_LAYER])?;
    let foreground = TiledLayer::at(&display, FRONT_LAYER, display.scroll[FRONT_LAYER])?;
    let point = (1..=31)
        .flat_map(|y| (0..SCREEN_COLUMNS).map(move |x| [x, y]))
        .find(|&point| {
            visible_backdrop(
                backdrop.pixel(point, &sample.vram, &sample.cgram).unwrap(),
                foreground
                    .pixel(point, &sample.vram, &sample.cgram)
                    .unwrap(),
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
    Ok(backdrop.tile_address(cell.tile))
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
    check_wrong_layers(room, &sample);
    let mut equivalent = room.clone();
    let backdrop = TiledLayer::from_screen(&room.video.committed, BACK_LAYER)?;
    equivalent
        .video
        .memory
        .vram
        .as_mut_slice()
        .copy_within(backdrop.map(), 0x6800);
    recommit(
        &mut equivalent,
        mapped_back(room.video.committed, game::state::video::TilemapBase(0x69)),
    );
    compare_hud_backdrop(&equivalent, &sample, 228)?;
    Ok(())
}
