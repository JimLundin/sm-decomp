use data::assets::samus::{TileStrip, TileUpload, TilesId};
use data::dma::{Graphics, GraphicsRef};

use crate::state::video::{
    BBusRegister, Brightness, CgramWord, ColourWrite, DmaChannel, DmaControl, FixedColour,
    Registers, RomWords, SamusTileUploads, Scroll, VRAM_WORDS, Video, VramSource, VramStep,
    VramTransfer, VramWord,
};

fn words(words: Vec<u16>) -> VramSource {
    VramSource::Words {
        from: data::dma::ENEMY_TILE_BUFFER,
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
    assert_eq!(
        video.dma()[1],
        DmaChannel {
            control: DmaControl::TO_TWO_REGISTERS,
            destination: BBusRegister::VramData,
            source: data::dma::ENEMY_TILE_BUFFER.advanced(2).offset,
            source_bank: 0x7E,
            count: 0,
            ..DmaChannel::default()
        }
    );
}

#[test]
fn an_empty_queue_leaves_channel_1_as_it_was() {
    let mut video = Video::default();
    video.dma_mut()[1].source = 0x1234;
    let before = video.dma()[1];
    video.process_vram_writes(&Graphics::default());
    assert_eq!(video.dma()[1], before);
}

#[test]
fn oam_and_cgram_leave_channels_0_and_1_past_their_buffers() {
    let mut video = Video::default();
    video.dma_mut()[1].table = 0x1234;
    video.upload_oam_and_cgram();
    assert_eq!(
        video.dma()[0],
        DmaChannel {
            control: DmaControl::TO_ONE_REGISTER,
            destination: BBusRegister::OamData,
            source: 0x0590,
            source_bank: 0x00,
            ..DmaChannel::default()
        }
    );
    assert_eq!(
        video.dma()[1],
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
        (video.dma()[1].source_bank, video.dma()[1].source),
        (at(0x8006).bank, 0x8006)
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
    assert_eq!(video.memory.vram[0x30..0x32], [0, 0]);
    assert_eq!(video.batch.vram, []);
}

fn samus_strip(pixel: u8) -> TileStrip {
    use data::assets::art::{Tile, TileSheet};

    TileStrip::new(TileSheet(vec![Tile([[pixel; 8]; 8])])).unwrap()
}

fn samus_tiles(second: Option<u8>) -> crate::content::SamusUploads {
    crate::content::SamusUploads {
        art: [TileUpload {
            first: samus_strip(1),
            second: second.map(samus_strip),
        }]
        .into(),
        observed_source: [at(0x8000)].into(),
    }
}

#[test]
fn samus_halves_upload_both_parts_through_dma_1() {
    let mut video = Video::default();
    video.dma_mut()[1].table = 0x1234;
    video.dma_mut()[1].source_bank = 0x56;
    video.dma_mut()[1].source = 0xabcd;
    video.batch.samus_tiles = SamusTileUploads {
        top: Some(TilesId(0)),
        bottom: Some(TilesId(0)),
    };
    video.transfer_samus_tiles(&samus_tiles(Some(2))).unwrap();
    assert_eq!(video.memory.vram[0x6000..0x6008], [0xff; 8]);
    assert_eq!(video.memory.vram[0x6100..0x6108], [0xff00; 8]);
    assert_eq!(video.memory.vram[0x6080..0x6088], [0xff; 8]);
    assert_eq!(video.memory.vram[0x6180..0x6188], [0xff00; 8]);
    assert_eq!(
        video.dma()[1],
        DmaChannel {
            control: DmaControl::TO_TWO_REGISTERS,
            destination: BBusRegister::VramData,
            count: 0,
            source_bank: 0x9e,
            source: 0x8040,
            table: 0x1234,
            ..DmaChannel::default()
        }
    );
    assert!(video.batch.samus_tiles.top.is_some());
}

#[test]
fn an_absent_second_strip_and_an_empty_queue_transfer_nothing_more() {
    let mut video = Video::default();
    video.transfer_samus_tiles(&samus_tiles(None)).unwrap();
    assert_eq!(video.dma()[1], DmaChannel::default());
    video.batch.samus_tiles.top = Some(TilesId(0));
    video.dma_mut()[1].count = 256;
    video.transfer_samus_tiles(&samus_tiles(None)).unwrap();
    assert_eq!(video.memory.vram[0x6000..0x6008], [0xff; 8]);
    assert_eq!(video.memory.vram[0x6100], 0);
    assert_eq!(video.dma()[1].count, 0);
    assert_eq!(video.dma()[1].source_bank, 0x9e);
    assert_eq!(video.dma()[1].source, 0x8020);
}

#[test]
fn a_missing_samus_upload_refuses_the_whole_batch() {
    let mut video = Video::default();
    video.batch.samus_tiles = SamusTileUploads {
        top: Some(TilesId(0)),
        bottom: Some(TilesId(1)),
    };
    let before = video.clone();
    let mut missing_source = samus_tiles(None);
    missing_source.art = vec![missing_source.art[0].clone(); 2].into();
    for incomplete in [samus_tiles(None), missing_source] {
        assert_eq!(video.transfer_samus_tiles(&incomplete), Err(TilesId(1)));
        assert_eq!(video, before);
    }
}

#[test]
fn the_palette_buffer_and_mirrors_commit() {
    let mut video = Video::default();
    video.batch.cgram[5] = CgramWord(0x8000);
    video.batch.registers = Registers {
        brightness: Brightness(15),
        ..Registers::default()
    };
    video.upload_oam_and_cgram();
    video.commit_registers();
    assert_eq!(video.memory.cgram[5], CgramWord(0x8000));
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

#[test]
fn discarded_vram_writes_still_service_the_same_transfers() {
    use crate::exact::encode::display::RoomDisplay;

    let mut encoded = Video::default();
    encoded.batch.vram = vec![transfer(0x10, VramStep::Row, words(vec![1, 2, 3]))];
    let mut discarded = encoded.clone();
    let before = discarded.memory.vram.clone();
    let graphics = Graphics::default();
    let expected = encoded.service_vram_writes(&graphics, RoomDisplay::Encode);
    let actual = discarded.service_vram_writes(&graphics, RoomDisplay::Discard);
    assert_eq!(actual, expected);
    assert_eq!(discarded.batch.vram, []);
    assert_eq!(discarded.dma(), encoded.dma());
    assert_eq!(discarded.memory.vram, before);
    assert_ne!(encoded.memory.vram, before);
}
