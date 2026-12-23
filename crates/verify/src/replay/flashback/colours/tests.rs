use super::{FIELD, FLASH_CGRAM, Reached};
use oracle_record::{CpuRegisters, Cut, FrameRecord, Pad, PpuRegisters};
use render::{Colour, PALETTE_SLOTS, Palette};

#[test]
fn colour_selection_follows_displayed_pixels_and_object_rows() {
    const SIZE_8_AND_16: u8 = 0;
    const ROW_SEVEN: u8 = 0b0000_1110;
    const ROW_SIX: u8 = 0b0000_1100;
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
        vram: vec![0; super::super::super::sprites::TILE_WORDS].into_boxed_slice(),
        cgram: vec![0; PALETTE_SLOTS].into_boxed_slice(),
        oam: vec![0; 544].into_boxed_slice(),
        sram: Vec::new().into_boxed_slice(),
        ppu: PpuRegisters {
            obsel: SIZE_8_AND_16,
            ..PpuRegisters::default()
        },
        apu_log: Vec::new(),
        hits: Vec::new(),
    };
    let (chunks, _) = native.oam[..512].as_chunks_mut::<4>();
    for entry in chunks {
        entry[1] = 240;
    }
    native.vram[0] = 0b0100_0000_1000_0000;
    native.oam[..4].copy_from_slice(&[255, 0, 0, ROW_SEVEN]);
    native.oam[512] = 1;
    native.oam[4..8].copy_from_slice(&[0, 0, 0, ROW_SIX]);

    let mut palette = Palette([Colour::BLACK; PALETTE_SLOTS]);
    palette.0[FLASH_CGRAM + 2] = Colour::new(7).unwrap();
    native.cgram[FLASH_CGRAM] = 9;
    native.cgram[FLASH_CGRAM + 1] = 11;
    native.cgram[FLASH_CGRAM + 2] = 0x8007;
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
