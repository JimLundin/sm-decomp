use super::{FIELD, FLASH_CGRAM, Reached};
use oracle_record::{CpuRegisters, Cut, FrameRecord, Pad, PpuRegisters};
use render::{Colour, Palette, ROW_COLOURS};
use std::iter::{once, repeat_n};

const HIDDEN: [u8; 4] = [0, 240, 0, 0];
const OAM_SPRITES: usize = 128;
const OAM_HIGH_BYTES: usize = 32;

fn sprite_table(first: [u8; 4], second: [u8; 4], high_first: u8) -> Box<[u8]> {
    [first, second]
        .into_iter()
        .chain(repeat_n(HIDDEN, OAM_SPRITES - 2))
        .flatten()
        .chain(once(high_first))
        .chain(repeat_n(0, OAM_HIGH_BYTES - 1))
        .collect()
}

const ROW_SEVEN: u8 = 0b0000_1110;
const ROW_SIX: u8 = 0b0000_1100;
const COVERED: [u8; 4] = [0, 0, 0, ROW_SIX];
const SHOWN_BLUE: usize = 242;

fn flash_frame(first: [u8; 4], high_first: u8) -> FrameRecord {
    const SIZE_8_AND_16: u8 = 0;
    const TILE_WORDS: usize = super::super::super::sprites::TILE_WORDS;
    let vram = once(0b0100_0000_1000_0000).chain(repeat_n(0, TILE_WORDS - 1));
    let cgram = repeat_n(0, FLASH_CGRAM)
        .chain([9, 11, 0x8007])
        .chain(repeat_n(0, ROW_COLOURS - 3));
    FrameRecord {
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
        oam: sprite_table(first, COVERED, high_first),
        sram: Vec::new().into_boxed_slice(),
        ppu: PpuRegisters {
            obsel: SIZE_8_AND_16,
            ..PpuRegisters::default()
        },
        apu_log: Vec::new(),
        hits: Vec::new(),
    }
}

fn shown_blue(colour: Colour) -> Palette {
    Palette(std::array::from_fn(|slot| {
        if slot == SHOWN_BLUE {
            colour
        } else {
            Colour::BLACK
        }
    }))
}

#[test]
fn colour_selection_follows_displayed_pixels_and_object_rows() {
    const AT_LEFT_EDGE: [u8; 4] = [255, 0, 0, ROW_SEVEN];
    const HIGH_X_FIRST: u8 = 1;
    let native = flash_frame(AT_LEFT_EDGE, HIGH_X_FIRST);
    let palette = shown_blue(Colour::new(7).unwrap());
    let reached = Reached::read(&native).unwrap();
    let recorded = reached.recorded(&native, FIELD).unwrap();
    assert_eq!(recorded.bytes, [4, 0, 7, 0]);
    assert_eq!(reached.produced(&palette, FIELD), recorded);

    let at_origin = FrameRecord {
        oam: sprite_table([0, 0, 0, ROW_SEVEN], COVERED, 0),
        ..native
    };
    let observed = Reached::read(&at_origin).unwrap();
    assert_eq!(
        observed.recorded(&at_origin, FIELD).unwrap().bytes,
        [6, 0, 11, 0, 7, 0]
    );
}
