use super::{FIELD, FLASH_CGRAM, Reached};
use oracle_record::{CpuRegisters, Cut, FrameRecord, Pad, PpuRegisters};
use render::{Colour, Palette, ROW_COLOURS};
use std::iter::{once, repeat_n};

#[test]
fn colour_selection_follows_displayed_pixels_and_object_rows() {
    const SIZE_8_AND_16: u8 = 0;
    const ROW_SEVEN: u8 = 0b0000_1110;
    const ROW_SIX: u8 = 0b0000_1100;
    const HIDDEN: [u8; 4] = [0, 240, 0, 0];
    const AT_LEFT_EDGE: [u8; 4] = [255, 0, 0, ROW_SEVEN];
    const COVERED: [u8; 4] = [0, 0, 0, ROW_SIX];
    const HIGH_X_FIRST: u8 = 1;
    const OAM_SPRITES: usize = 128;
    const OAM_HIGH_BYTES: usize = 32;
    const SHOWN_BLUE: usize = 242;
    const TILE_WORDS: usize = super::super::super::sprites::TILE_WORDS;
    let vram = once(0b0100_0000_1000_0000).chain(repeat_n(0, TILE_WORDS - 1));
    let cgram = repeat_n(0, FLASH_CGRAM)
        .chain([9, 11, 0x8007])
        .chain(repeat_n(0, ROW_COLOURS - 3));
    let oam = [AT_LEFT_EDGE, COVERED]
        .into_iter()
        .chain(repeat_n(HIDDEN, OAM_SPRITES - 2))
        .flatten()
        .chain(once(HIGH_X_FIRST))
        .chain(repeat_n(0, OAM_HIGH_BYTES - 1));
    let mut native = FrameRecord {
        index: 0,
        video_frame: 0,
        pad: Pad::default(),
        cut: Cut::VblankWithoutNmi,
        joypad_reads: 0,
        wait_entry: None,
        scan: oracle_record::ScanHeight::Standard,
        cpu: CpuRegisters::default(),
        wram: Vec::new().into_boxed_slice(),
        vram: vram.collect(),
        cgram: cgram.collect(),
        oam: oam.collect(),
        sram: Vec::new().into_boxed_slice(),
        ppu: PpuRegisters {
            obsel: SIZE_8_AND_16,
            ..PpuRegisters::default()
        },
        apu_log: Vec::new(),
        hits: Vec::new(),
    };
    let expected_colour = Colour::new(7).unwrap();
    let palette = Palette(std::array::from_fn(|slot| {
        if slot == SHOWN_BLUE {
            expected_colour
        } else {
            Colour::BLACK
        }
    }));
    let reached = Reached::read(&native).unwrap();
    let recorded = reached.recorded(&native, FIELD).unwrap();
    assert_eq!(recorded.bytes, [4, 0, 7, 0]);
    assert_eq!(reached.produced(&palette, FIELD), recorded);

    native.oam[512] = 0;
    native.oam[0] = 0;
    let observed = Reached::read(&native).unwrap();
    assert_eq!(
        observed.recorded(&native, FIELD).unwrap().bytes,
        [6, 0, 11, 0, 7, 0]
    );
}
