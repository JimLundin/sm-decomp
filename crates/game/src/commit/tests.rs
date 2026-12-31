use data::assets::samus::{TileStrip, TileUpload, TilesId};

use crate::state::video::{
    Brightness, CgramWord, ColourWrite, FixedColour, NmiBatch, Oam, Registers, SamusTileUploads,
    Scroll, VRAM_WORDS, Video, VideoMemory, Vram, VramStep, VramTransfer, VramWord,
};

fn transfer(to: u16, step: VramStep, words: Vec<u16>) -> VramTransfer {
    VramTransfer {
        to: VramWord(to),
        step,
        words,
    }
}

#[test]
fn the_queue_writes_in_order_and_empties() {
    let initial_words: [u16; 3] = [1, 2, 3];
    let overwriting_words: [u16; 1] = [9];
    let mut video = Video::seeded(
        VideoMemory::default(),
        Registers::default(),
        NmiBatch {
            vram: Vec::from([
                transfer(0x10, VramStep::Row, Vec::from(initial_words)),
                transfer(0x11, VramStep::Row, Vec::from(overwriting_words)),
            ]),
            ..NmiBatch::default()
        },
    );
    let _ = video.process_vram_writes();
    assert_eq!(
        video.memory.vram.as_slice().get(0x10..0x13),
        Some([1, 9, 3].as_slice())
    );
    assert_eq!(video.batch.vram, []);
}

#[test]
fn an_empty_queue_keeps_the_picture() {
    let words = std::iter::repeat_n(0, 3)
        .chain([0x1234])
        .chain(std::iter::repeat_n(0, VRAM_WORDS - 4))
        .collect::<Vec<u16>>();
    let mut video = Video {
        memory: VideoMemory {
            vram: Vram::try_from(words).unwrap(),
            ..VideoMemory::default()
        },
        ..Video::default()
    };
    let before = video.clone();
    assert_eq!(video.process_vram_writes(), []);
    assert_eq!(video, before);
}

const fn first_high_entry(index: usize) -> u8 {
    if index == 0 { 0x80 } else { 0 }
}

const fn pending_colour(index: usize) -> CgramWord {
    CgramWord(if index == 7 { 0x100 } else { 0 })
}

const fn mirrored_colour(index: usize) -> CgramWord {
    CgramWord(if index == 5 { 0x8000 } else { 0 })
}

#[test]
fn sprite_and_palette_publication_take_the_pending_picture() {
    let mut video = Video {
        batch: NmiBatch {
            oam: Oam {
                high: core::array::from_fn(first_high_entry),
                ..Oam::default()
            },
            cgram: core::array::from_fn(pending_colour),
            ..NmiBatch::default()
        },
        ..Video::default()
    };
    video.upload_oam();
    video.upload_cgram();
    assert_eq!(video.memory.oam, video.batch.oam);
    assert_eq!(video.memory.cgram, video.batch.cgram);
}

#[test]
fn a_column_upload_steps_a_row_of_the_tilemap_and_wraps() {
    let memory = VideoMemory::default();
    let last = u16::try_from(VRAM_WORDS - 1).unwrap();
    let mut video = Video::seeded(
        memory,
        Registers::default(),
        NmiBatch {
            vram: Vec::from([transfer(last, VramStep::Column, Vec::from([7, 8]))]),
            ..NmiBatch::default()
        },
    );
    let _ = video.process_vram_writes();
    assert_eq!(video.memory.vram.as_slice().last(), Some(&7));
    assert_eq!(video.memory.vram.as_slice().get(31), Some(&8));
}

fn samus_strip(pixel: u8) -> TileStrip {
    use data::assets::art::{Tile, TileSheet};

    let row = [pixel, pixel, pixel, pixel, pixel, pixel, pixel, pixel];
    TileStrip::new(TileSheet(Vec::from([Tile([
        row, row, row, row, row, row, row, row,
    ])])))
    .unwrap()
}

fn samus_tiles(second: Option<u8>) -> [TileUpload; 1] {
    [TileUpload {
        first: samus_strip(1),
        second: second.map(samus_strip),
    }]
}

fn video_with_uploads(uploads: SamusTileUploads) -> Video {
    Video::seeded(
        VideoMemory::default(),
        Registers::default(),
        NmiBatch {
            samus_tiles: uploads,
            ..NmiBatch::default()
        },
    )
}

struct ExpectedStrip {
    destination: VramWord,
    words: [u16; 8],
}

const EXPECTED_STRIPS: [ExpectedStrip; 4] = [
    ExpectedStrip {
        destination: VramWord(0x6000),
        words: [0xff; 8],
    },
    ExpectedStrip {
        destination: VramWord(0x6100),
        words: [0xff00; 8],
    },
    ExpectedStrip {
        destination: VramWord(0x6080),
        words: [0xff; 8],
    },
    ExpectedStrip {
        destination: VramWord(0x6180),
        words: [0xff00; 8],
    },
];

#[test]
fn samus_halves_publish_both_parts() {
    let queued = SamusTileUploads {
        top: Some(TilesId(0)),
        bottom: Some(TilesId(0)),
    };
    let mut video = video_with_uploads(queued);
    video.transfer_samus_tiles(&samus_tiles(Some(2))).unwrap();
    for expected in &EXPECTED_STRIPS {
        let span = expected
            .destination
            .checked_span(expected.words.len())
            .unwrap();
        let actual = video.memory.vram.as_slice().get(span).unwrap();
        assert_eq!(
            actual, &expected.words,
            "strip at {:?}",
            expected.destination
        );
    }
    assert_eq!(video.batch.samus_tiles, queued);
}

#[test]
fn an_absent_second_strip_and_an_empty_queue_transfer_nothing_more() {
    let mut video = Video::default();
    let before = video.clone();
    video.transfer_samus_tiles(&samus_tiles(None)).unwrap();
    assert_eq!(video, before);
    let mut queued = video_with_uploads(SamusTileUploads {
        top: Some(TilesId(0)),
        bottom: None,
    });
    queued.transfer_samus_tiles(&samus_tiles(None)).unwrap();
    assert_eq!(
        queued.memory.vram.as_slice().get(0x6000..0x6008),
        Some([0xff; 8].as_slice())
    );
    assert_eq!(queued.memory.vram.as_slice().get(0x6100), Some(&0));
}

#[test]
fn a_missing_samus_upload_refuses_the_whole_batch() {
    let mut video = video_with_uploads(SamusTileUploads {
        top: Some(TilesId(0)),
        bottom: Some(TilesId(1)),
    });
    let before = video.clone();
    assert_eq!(
        video.transfer_samus_tiles(&samus_tiles(None)),
        Err(TilesId(1))
    );
    assert_eq!(video, before);
}

#[test]
fn the_palette_buffer_and_mirrors_commit() {
    let mut video = Video {
        batch: NmiBatch {
            cgram: core::array::from_fn(mirrored_colour),
            registers: Registers {
                brightness: Brightness(15),
                ..Registers::default()
            },
            ..NmiBatch::default()
        },
        ..Video::default()
    };
    video.upload_oam();
    video.upload_cgram();
    video.commit_registers();
    assert_eq!(video.memory.cgram[5], CgramWord(0x8000));
    assert_eq!(video.committed.brightness, Brightness(15));
}

#[test]
fn the_scroll_keeps_ten_bits_and_coldata_sets_what_it_selects() {
    let mut video = Video {
        batch: NmiBatch {
            registers: Registers {
                scroll: [
                    Scroll {
                        x: 0x0400,
                        y: 0x1200,
                    },
                    Scroll::default(),
                    Scroll::default(),
                    Scroll::default(),
                ],
                ..Registers::default()
            },
            fixed_colour: [ColourWrite(0x26), ColourWrite(0x42), ColourWrite(0x00)],
            ..NmiBatch::default()
        },
        ..Video::default()
    };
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

    let mut encoded = Video::seeded(
        VideoMemory::default(),
        Registers::default(),
        NmiBatch {
            vram: Vec::from([transfer(0x10, VramStep::Row, Vec::from([1, 2, 3]))]),
            ..NmiBatch::default()
        },
    );
    let mut discarded = encoded.clone();
    let before = discarded.memory.vram.clone();
    let expected = encoded.service_vram_writes(RoomDisplay::Encode);
    let actual = discarded.service_vram_writes(RoomDisplay::Discard);
    assert_eq!(actual, expected);
    assert_eq!(discarded.batch.vram, []);
    assert_eq!(discarded.memory.vram, before);
    assert_ne!(encoded.memory.vram, before);
}

#[test]
fn arrival_hides_the_physical_tail_only_at_publication() {
    use crate::exact::encode::display::RoomDisplay::{Discard, Encode};
    use crate::exact::sprites::{HIDDEN_Y, Unencodable};
    use crate::production::sprite_budget::Refusal;
    use render::budget::{Rules, TableSize};
    use rooms::doors::PassagePublication::{Held, Publishes};

    let mut video = Video::default();
    video.batch.begin_sprite_table(Rules {
        slots: TableSize::new(16).unwrap(),
    });
    video.batch.oam.low.fill(crate::state::video::OamEntry {
        y: 7,
        ..crate::state::video::OamEntry::default()
    });
    let before = video.clone();
    video.publish_oam(Held, Encode).unwrap();
    video.publish_oam(Publishes, Discard).unwrap();
    assert_eq!(video, before);
    video.publish_oam(Publishes, Encode).unwrap();
    let rows = video.memory.oam.low.map(|entry| entry.y);
    assert_eq!(rows.get(..16), Some([7; 16].as_slice()));
    assert_eq!(rows.get(16..), Some([HIDDEN_Y; 112].as_slice()));

    video.batch.begin_sprite_table(Rules {
        slots: TableSize::new(256).unwrap(),
    });
    let prior = video.clone();
    assert_eq!(
        video.publish_oam(Publishes, Encode),
        Err(Refusal::Unencodable(Unencodable::OutsideTheTable))
    );
    assert_eq!(video, prior);
}
