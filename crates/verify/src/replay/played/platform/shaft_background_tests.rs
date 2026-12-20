use super::*;
use crate::lock::Lock;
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
        pending_music: Vec::new(),
    });
    let witnesses = rows.witnesses().unwrap();
    let trace = &witnesses.shaft().unwrap().background;
    let mut background = game::production::played::ShaftBackground::default();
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
    let mut video = game::state::video::Video::default();
    let origin = rows.record(221).unwrap();
    video.memory.vram = origin.vram.to_vec();
    for cut in 222..=278 {
        let current = rows.record(cut).unwrap();
        let before = background;
        background.advance(shaft_background(&current, &fetching));
        if background != before {
            background
                .install_background(
                    &mut video,
                    effects,
                    game::production::played::RoomDisplay::Encode,
                )
                .unwrap();
        }
        compare_shaft_background(trace, (background, &video), &current, cut).unwrap();
        if before != background
            && background == game::production::played::ShaftBackground::EffectsTransferred
        {
            let words = &video.memory.vram[0x5be0..0x6000];
            assert!(
                super::super::room_video::rom_words_match(source, words),
                "ROM effects at {cut}"
            );
        }
        if (225..=227).contains(&cut) {
            assert_eq!(
                video.memory.vram.get(0x4800..0x5000),
                current.vram.get(0x4800..0x5000),
                "BG2 holds at {cut}"
            );
        }
        if cut == 227 {
            let prepared = source::BG_TILEMAP_BUFFER.read(&current.wram).unwrap();
            let words: Vec<_> = prepared
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            let split = words.iter().position(|&word| word == 0x0338).unwrap();
            assert_eq!(split, 477);
            assert!(words.iter().take(split).all(|&word| word == 0x184e));
            assert!(words.iter().skip(split).all(|&word| word == 0x0338));
        }
    }
}
