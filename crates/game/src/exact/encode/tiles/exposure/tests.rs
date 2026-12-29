use super::{
    BlockLook, Cell, ExposureTarget, LayerUploads, LevelUploads, LineAxis, PlacedLine, TilemapPart,
    Video, VramWord, commit_exposures, expose,
};
use crate::state::video::{
    COLUMN_WORDS, ColumnUpload, NmiBatch, Registers, RowUpload, UploadRequests, VideoMemory,
};

fn entry(word: u16) -> Cell {
    data::assets::art::Cell::from_tilemap_word(word)
}

fn entries<const N: usize>(first: u16) -> [Cell; N] {
    let mut words = first..;
    core::array::from_fn(|_| entry(words.next().unwrap()))
}

struct SegmentByteCounts {
    first: u16,
    wrapped: u16,
}

fn column(counts: SegmentByteCounts) -> ColumnUpload {
    column_with(counts, entries(0x100))
}

fn column_with(
    SegmentByteCounts { first, wrapped }: SegmentByteCounts,
    left: [Cell; COLUMN_WORDS],
) -> ColumnUpload {
    ColumnUpload {
        first: TilemapPart {
            to: VramWord(0x5010),
            bytes: first,
        },
        wrapped: TilemapPart {
            to: VramWord(0x5000),
            bytes: wrapped,
        },
        requests: UploadRequests(1),
        left,
        right: entries(0x200),
    }
}

fn row(SegmentByteCounts { first, wrapped }: SegmentByteCounts) -> RowUpload {
    RowUpload {
        first: TilemapPart {
            to: VramWord(0x5042),
            bytes: first,
        },
        wrapped: TilemapPart {
            to: VramWord(0x5400),
            bytes: wrapped,
        },
        requests: UploadRequests(1),
        top: entries(0x300),
        bottom: entries(0x400),
    }
}

enum Bg1Upload {
    Column(SegmentByteCounts),
    Row(SegmentByteCounts),
}

fn seeded_bg1(upload: Bg1Upload) -> Video {
    let memory = VideoMemory::default();
    let committed = Registers::default();
    let batch = NmiBatch::default();
    let LevelUploads {
        bg1: default_bg1,
        bg2,
    } = batch.level;
    let bg1 = match upload {
        Bg1Upload::Column(bytes) => LayerUploads {
            column: column(bytes),
            ..default_bg1
        },
        Bg1Upload::Row(bytes) => LayerUploads {
            row: row(bytes),
            ..default_bg1
        },
    };
    Video::seeded(
        memory,
        committed,
        NmiBatch {
            level: LevelUploads { bg1, bg2 },
            ..batch
        },
    )
}

fn vram(video: &Video, from: u16, count: usize) -> Vec<u16> {
    video
        .memory
        .vram
        .as_slice()
        .iter()
        .skip(usize::from(from))
        .take(count)
        .copied()
        .collect()
}

#[test]
fn a_column_goes_down_the_tilemap_in_both_halves_and_wraps() {
    let mut video = seeded_bg1(Bg1Upload::Column(SegmentByteCounts {
        first: 8,
        wrapped: 56,
    }));
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5010, 1), [0x100]);
    assert_eq!(vram(&video, 0x5030, 1), [0x101]);
    assert_eq!(vram(&video, 0x5011, 1), [0x200]);
    assert_eq!(vram(&video, 0x5071, 1), [0x203]);
    assert_eq!(vram(&video, 0x5000, 1), [0x104]);
    assert_eq!(vram(&video, 0x5001, 1), [0x204]);
    assert_eq!(vram(&video, 0x5000 + 27 * 32, 2), [0x11f, 0x21f]);
    assert_eq!(video.batch.level.bg1.column.requests, UploadRequests(0));
}

#[test]
fn a_zero_length_wrap_leaves_the_start_untouched() {
    let mut video = seeded_bg1(Bg1Upload::Column(SegmentByteCounts {
        first: 64,
        wrapped: 0,
    }));
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5000, 1), [0]);
}

#[test]
fn a_row_goes_along_the_tilemap_and_its_bottom_half_is_20h_on() {
    let mut video = seeded_bg1(Bg1Upload::Row(SegmentByteCounts {
        first: 8,
        wrapped: 60,
    }));
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5042, 4), [0x300, 0x301, 0x302, 0x303]);
    assert_eq!(vram(&video, 0x5062, 4), [0x400, 0x401, 0x402, 0x403]);
    assert_eq!(vram(&video, 0x5400, 2), [0x304, 0x305]);
    assert_eq!(vram(&video, 0x5420, 2), [0x404, 0x405]);
    assert_eq!(vram(&video, 0x541d, 1), [0x321]);
    assert_eq!(vram(&video, 0x543d, 1), [0x421]);
    assert_eq!(video.batch.level.bg1.row.requests, UploadRequests(0));
}

fn overlapping_left(index: usize) -> Cell {
    entry(match index {
        0 => 0x153,
        _ => 0x100_u16.wrapping_add(u16::try_from(index).unwrap()),
    })
}

#[test]
fn later_bg2_lines_win_when_both_layers_target_the_same_cells() {
    let mut video = Video::seeded(
        VideoMemory::default(),
        Registers::default(),
        NmiBatch {
            level: LevelUploads {
                bg1: LayerUploads {
                    column: column(SegmentByteCounts {
                        first: 64,
                        wrapped: 0,
                    }),
                    ..LayerUploads::default()
                },
                bg2: LayerUploads {
                    column: column_with(
                        SegmentByteCounts {
                            first: 60,
                            wrapped: 4,
                        },
                        core::array::from_fn(overlapping_left),
                    ),
                    ..LayerUploads::default()
                },
            },
            ..NmiBatch::default()
        },
    );
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5010, 1), [0x153]);
    assert_eq!(vram(&video, 0x5000, 1), [0x11e]);
    assert_eq!(video.batch.level.bg1.column.requests, UploadRequests(0));
    assert_eq!(video.batch.level.bg2.column.requests, UploadRequests(0));
}

fn bg1_requests(requests: UploadRequests) -> Video {
    let starting_column = column(SegmentByteCounts {
        first: 64,
        wrapped: 0,
    });
    Video {
        batch: NmiBatch {
            level: LevelUploads {
                bg1: LayerUploads {
                    column: ColumnUpload {
                        requests,
                        ..starting_column
                    },
                    ..LayerUploads::default()
                },
                ..LevelUploads::default()
            },
            ..NmiBatch::default()
        },
        ..Video::default()
    }
}

#[test]
fn only_the_low_byte_gates_and_the_high_byte_stays() {
    let mut gated = bg1_requests(UploadRequests(0x0300));
    commit_exposures(&mut gated);
    assert_eq!(vram(&gated, 0x5010, 1), [0]);
    let mut video = bg1_requests(UploadRequests(0x0305));
    commit_exposures(&mut video);
    assert_eq!(
        video.batch.level.bg1.column.requests,
        UploadRequests(0x0300)
    );
    assert_eq!(vram(&video, 0x5010, 1), [0x100]);
}

fn look(first: u16) -> BlockLook {
    let cell = |offset: u16| entry(first.wrapping_add(offset));
    BlockLook {
        top_left: cell(0),
        top_right: cell(1),
        bottom_left: cell(2),
        bottom_right: cell(3),
    }
}

fn exposed(target: ExposureTarget, axis: LineAxis, first_block: types::Cell) -> LevelUploads {
    let mut uploads = LevelUploads::default();
    let placed = PlacedLine { axis, first_block };
    let looks = (0..axis.blocks()).map(|step| look(step.wrapping_mul(4)));
    expose(&mut uploads, target, placed, looks);
    uploads
}

#[test]
fn a_column_on_the_second_screen_goes_down_it_whole() {
    let uploads = exposed(
        ExposureTarget::Front,
        LineAxis::Column,
        types::Cell { x: 17, y: 0 },
    );
    let column = uploads.bg1.column;
    assert_eq!(
        (column.first, column.wrapped),
        (
            TilemapPart {
                to: VramWord(0x5402),
                bytes: 0x40
            },
            TilemapPart {
                to: VramWord(0x5402),
                bytes: 0
            }
        )
    );
    assert_eq!(
        column.left.first_chunk(),
        Some(&[entry(0), entry(2), entry(4)])
    );
    assert_eq!(column.right.first_chunk(), Some(&[entry(1), entry(3)]));
    assert_eq!(column.requests, UploadRequests(1));
    assert_eq!(uploads.bg1.row, RowUpload::default());
    assert_eq!(uploads.bg2, LayerUploads::default());
}

#[test]
fn a_column_below_the_screens_top_wraps_its_last_blocks_to_the_top() {
    let column = exposed(
        ExposureTarget::Front,
        LineAxis::Column,
        types::Cell { x: 4, y: 3 },
    )
    .bg1
    .column;
    assert_eq!(
        (column.first, column.wrapped),
        (
            TilemapPart {
                to: VramWord(0x50C8),
                bytes: 0x34
            },
            TilemapPart {
                to: VramWord(0x5008),
                bytes: 0x0C
            }
        )
    );
}

#[test]
fn a_row_runs_to_its_screens_end_and_wraps_to_the_other_screens_start() {
    let row = exposed(
        ExposureTarget::Front,
        LineAxis::Row,
        types::Cell { x: 5, y: 16 },
    )
    .bg1
    .row;
    assert_eq!(
        (row.first, row.wrapped),
        (
            TilemapPart {
                to: VramWord(0x500A),
                bytes: 44
            },
            TilemapPart {
                to: VramWord(0x5400),
                bytes: 24
            }
        )
    );
    assert_eq!(row.top.first_chunk(), Some(&[entry(0), entry(1), entry(4)]));
    assert_eq!(row.bottom.first_chunk(), Some(&[entry(2), entry(3)]));
    assert_eq!(row.requests, UploadRequests(1));
}

#[test]
fn a_row_on_the_second_screen_wraps_to_the_first() {
    let row = exposed(
        ExposureTarget::Front,
        LineAxis::Row,
        types::Cell { x: 0x13, y: 2 },
    )
    .bg1
    .row;
    assert_eq!(row.first.to, VramWord(0x5400 + 2 * 0x40 + 3 * 2));
    assert_eq!(row.wrapped.to, VramWord(0x5000 + 2 * 0x40));
}

#[test]
fn bg2s_lines_land_the_tilemap_gap_before_bg1s() {
    let uploads = exposed(
        ExposureTarget::Back {
            gap: VramWord(0x0800),
        },
        LineAxis::Column,
        types::Cell { x: 17, y: 1 },
    );
    assert_eq!(uploads.bg2.column.first.to, VramWord(0x4C00 + 0x40 + 2));
    assert_eq!(uploads.bg2.column.requests, UploadRequests(1));
    assert_eq!(uploads.bg1, LayerUploads::default());
}

#[test]
fn a_second_line_before_the_nmi_counts_another_request() {
    let mut uploads = exposed(
        ExposureTarget::Front,
        LineAxis::Row,
        types::Cell { x: 0, y: 0 },
    );
    let placed = PlacedLine {
        axis: LineAxis::Row,
        first_block: types::Cell { x: 1, y: 0 },
    };
    expose(&mut uploads, ExposureTarget::Front, placed, [look(0x100)]);
    assert_eq!(uploads.bg1.row.requests, UploadRequests(2));
    assert_eq!(
        uploads.bg1.row.top.first_chunk(),
        Some(&[entry(0x100), entry(0x101), entry(4)])
    );
}
