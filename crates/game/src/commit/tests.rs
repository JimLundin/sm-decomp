use data::pose::tiles::{
    FrameTiles, Graphics, GraphicsRef, SamusTiles, TileDefinition, TileDefinitionId,
};

use crate::state::video::{
    BBusRegister, Brightness, BusAddress, Colour, ColourWrite, DmaChannel, DmaControl, FixedColour,
    Registers, RomWords, SamusTileUploads, Scroll, VRAM_WORDS, Video, VramSource, VramStep,
    VramTransfer, VramWord,
};

/// Words from a buffer at $7E:2000.
fn words(words: Vec<u16>) -> VramSource {
    VramSource::Words {
        from: BusAddress {
            bank: 0x7E,
            offset: 0x2000,
        },
        words,
    }
}

fn transfer(to: u16, step: VramStep, source: VramSource) -> VramTransfer {
    VramTransfer {
        to: VramWord(to),
        step,
        source,
    }
}

/// Bank $9E's first eight bytes as graphics: words 0201h, 0403h, 0605h, 0807h.
fn graphics() -> Graphics {
    Graphics::new(vec![(0x9E, vec![1, 2, 3, 4, 5, 6, 7, 8])])
}

const fn at(offset: u16) -> GraphicsRef {
    GraphicsRef { bank: 0x9E, offset }
}

#[test]
fn the_queue_writes_in_order_and_empties() {
    let mut video = Video::default();
    video.batch.vram = vec![
        transfer(0x10, VramStep::Row, words(vec![1, 2, 3])),
        transfer(0x11, VramStep::Row, words(vec![9])),
    ];
    video.process_vram_writes(&Graphics::default());
    assert_eq!(video.memory.vram[0x10..0x13], [1, 9, 3]);
    assert_eq!(video.batch.vram, []);
    // The last upload's registers: two bytes from $7E:2000.
    assert_eq!(
        video.dma[1],
        DmaChannel {
            control: DmaControl::TO_TWO_REGISTERS,
            destination: BBusRegister::VramData,
            source: 0x2002,
            source_bank: 0x7E,
            count: 0,
            ..DmaChannel::default()
        }
    );
}

#[test]
fn an_empty_queue_leaves_channel_1_as_it_was() {
    let mut video = Video::default();
    video.dma[1].source = 0x1234;
    let before = video.dma[1];
    video.process_vram_writes(&Graphics::default());
    assert_eq!(video.dma[1], before);
}

#[test]
fn oam_and_cgram_leave_channels_0_and_1_past_their_buffers() {
    let mut video = Video::default();
    video.dma[1].table = 0x1234;
    video.upload_oam_and_cgram();
    assert_eq!(
        video.dma[0],
        DmaChannel {
            control: DmaControl::TO_ONE_REGISTER,
            destination: BBusRegister::OamData,
            source: 0x0590,
            source_bank: 0x00,
            ..DmaChannel::default()
        }
    );
    assert_eq!(
        video.dma[1],
        DmaChannel {
            control: DmaControl::TO_ONE_REGISTER,
            destination: BBusRegister::ColourData,
            source: 0xC200,
            source_bank: 0x7E,
            table: 0x1234,
            ..DmaChannel::default()
        }
    );
}

#[test]
fn a_rom_upload_leaves_its_bank_and_the_bytes_past_it() {
    let mut video = Video::default();
    video.batch.vram = vec![transfer(
        0x20,
        VramStep::Row,
        VramSource::Content(RomWords {
            from: at(0x8002),
            words: 2,
        }),
    )];
    video.process_vram_writes(&graphics());
    assert_eq!(
        (video.dma[1].source_bank, video.dma[1].source),
        (0x9E, 0x8006)
    );
}

#[test]
fn a_column_upload_steps_a_row_of_the_tilemap_and_wraps() {
    let mut video = Video::default();
    let last = u16::try_from(VRAM_WORDS - 32).unwrap();
    video.batch.vram = vec![transfer(last, VramStep::Column, words(vec![7, 8]))];
    video.process_vram_writes(&Graphics::default());
    assert_eq!(video.memory.vram[VRAM_WORDS - 32], 7);
    assert_eq!(video.memory.vram[0], 8);
}

#[test]
fn content_uploads_write_the_rom_graphics_the_content_holds() {
    let mut video = Video::default();
    let rom = |offset, words| {
        VramSource::Content(RomWords {
            from: at(offset),
            words,
        })
    };
    video.batch.vram = vec![
        transfer(0x20, VramStep::Row, rom(0x8002, 2)),
        transfer(0x30, VramStep::Row, rom(0x8006, 2)),
    ];
    video.process_vram_writes(&graphics());
    assert_eq!(video.memory.vram[0x20..0x22], [0x0403, 0x0605]);
    // Past the bank's loaded bytes: nothing.
    assert_eq!(video.memory.vram[0x30..0x32], [0, 0]);
    assert_eq!(video.batch.vram, []);
}

/// A definition at $9E:8000: part 1 four bytes, part 2 `second` bytes after it.
fn samus_tiles(second: u16) -> SamusTiles {
    SamusTiles::new(
        vec![vec![FrameTiles::default()]],
        vec![TileDefinition {
            source: at(0x8000),
            first: 4,
            second,
        }],
    )
}

#[test]
fn samus_halves_upload_both_parts_through_dma_1() {
    let mut video = Video::default();
    video.dma[1].table = 0x1234;
    video.batch.samus_tiles = SamusTileUploads {
        top: Some(TileDefinitionId(0)),
        bottom: Some(TileDefinitionId(0)),
    };
    video.transfer_samus_tiles(&samus_tiles(4), &graphics());
    assert_eq!(video.memory.vram[0x6000..0x6002], [0x0201, 0x0403]);
    assert_eq!(video.memory.vram[0x6100..0x6102], [0x0605, 0x0807]);
    assert_eq!(video.memory.vram[0x6080..0x6082], [0x0201, 0x0403]);
    assert_eq!(video.memory.vram[0x6180..0x6182], [0x0605, 0x0807]);
    assert_eq!(
        video.dma[1],
        DmaChannel {
            control: DmaControl::TO_TWO_REGISTERS,
            destination: BBusRegister::VramData,
            source: 0x8008,
            source_bank: 0x9E,
            count: 0,
            table: 0x1234,
            ..DmaChannel::default()
        }
    );
    // The queue stays for the main loop to clear.
    assert!(video.batch.samus_tiles.top.is_some());
}

#[test]
fn a_part_2_of_size_0_and_an_empty_queue_transfer_nothing_more() {
    let mut video = Video::default();
    video.transfer_samus_tiles(&samus_tiles(0), &graphics());
    assert_eq!(video.dma[1], DmaChannel::default());
    video.batch.samus_tiles.top = Some(TileDefinitionId(0));
    video.transfer_samus_tiles(&samus_tiles(0), &graphics());
    assert_eq!(video.memory.vram[0x6000..0x6002], [0x0201, 0x0403]);
    assert_eq!(video.memory.vram[0x6100], 0);
    assert_eq!(video.dma[1].source, 0x8004);
}

#[test]
fn the_palette_buffer_and_mirrors_commit() {
    let mut video = Video::default();
    video.batch.cgram[5] = Colour(0x7FFF);
    video.batch.registers = Registers {
        brightness: Brightness(15),
        ..Registers::default()
    };
    video.upload_oam_and_cgram();
    video.commit_registers();
    assert_eq!(video.memory.cgram[5], Colour(0x7FFF));
    assert_eq!(video.committed.brightness, Brightness(15));
}

#[test]
fn the_scroll_keeps_ten_bits_and_coldata_sets_what_it_selects() {
    let mut video = Video::default();
    video.batch.registers.scroll[0] = Scroll {
        x: 0x0400,
        y: 0x1200,
    };
    video.batch.fixed_colour = [ColourWrite(0x26), ColourWrite(0x42), ColourWrite(0x00)];
    video.commit_registers();
    assert_eq!(video.committed.scroll[0], Scroll { x: 0, y: 0x200 });
    assert_eq!(
        video.committed.colour_math.fixed,
        FixedColour {
            red: 6,
            green: 2,
            blue: 0
        }
    );
}
