use super::*;
use crate::state::video::{ColumnUpload, RowUpload};

fn entry(word: u16) -> Cell {
    data::assets::art::Cell::from_tilemap_word(word)
}

fn column(first: u16, wrapped: u16) -> ColumnUpload {
    let mut upload = ColumnUpload {
        first: TilemapPart {
            to: VramWord(0x5010),
            bytes: first,
        },
        wrapped: TilemapPart {
            to: VramWord(0x5000),
            bytes: wrapped,
        },
        requests: UploadRequests(1),
        ..ColumnUpload::default()
    };
    for (index, (left, right)) in upload.left.iter_mut().zip(&mut upload.right).enumerate() {
        let tile_index = u16::try_from(index).unwrap_or_default();
        *left = entry(0x100_u16.wrapping_add(tile_index));
        *right = entry(0x200_u16.wrapping_add(tile_index));
    }
    upload
}

fn row(first: u16, wrapped: u16) -> RowUpload {
    let mut upload = RowUpload {
        first: TilemapPart {
            to: VramWord(0x5042),
            bytes: first,
        },
        wrapped: TilemapPart {
            to: VramWord(0x5400),
            bytes: wrapped,
        },
        requests: UploadRequests(1),
        ..RowUpload::default()
    };
    for (index, (top, bottom)) in upload.top.iter_mut().zip(&mut upload.bottom).enumerate() {
        let tile_index = u16::try_from(index).unwrap_or_default();
        *top = entry(0x300_u16.wrapping_add(tile_index));
        *bottom = entry(0x400_u16.wrapping_add(tile_index));
    }
    upload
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
    let mut video = Video::default();
    video.batch.level.bg1.column = column(8, 56);
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5010, 1), [0x100]);
    assert_eq!(vram(&video, 0x5030, 1), [0x101]);
    assert_eq!(vram(&video, 0x5011, 1), [0x200]);
    assert_eq!(vram(&video, 0x5071, 1), [0x203]);
    assert_eq!(vram(&video, 0x5000, 1), [0x104]);
    assert_eq!(vram(&video, 0x5001, 1), [0x204]);
    assert_eq!(vram(&video, 0x5000 + 27 * 32, 1), [0x104 + 27]);
    assert_eq!(video.batch.level.bg1.column.requests, UploadRequests(0));
}

#[test]
fn a_zero_length_wrap_leaves_the_start_untouched() {
    let mut video = Video::default();
    video.batch.level.bg1.column = column(64, 0);
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5000, 1), [0]);
}

#[test]
fn a_row_goes_along_the_tilemap_and_its_bottom_half_is_20h_on() {
    let mut video = Video::default();
    video.batch.level.bg1.row = row(8, 60);
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5042, 4), [0x300, 0x301, 0x302, 0x303]);
    assert_eq!(vram(&video, 0x5062, 4), [0x400, 0x401, 0x402, 0x403]);
    assert_eq!(vram(&video, 0x5400, 2), [0x304, 0x305]);
    assert_eq!(vram(&video, 0x5420, 2), [0x404, 0x405]);
    assert_eq!(video.batch.level.bg1.row.requests, UploadRequests(0));
}

#[test]
fn later_bg2_lines_win_when_both_layers_target_the_same_cells() {
    let mut video = Video::default();
    video.batch.level.bg1.column = column(64, 0);
    video.batch.level.bg2.column = column(60, 4);
    video.batch.level.bg2.column.left[0] = entry(0x153);
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5010, 1), [0x153]);
    assert_eq!(vram(&video, 0x5000, 1), [0x11e]);
    assert_eq!(video.batch.level.bg1.column.requests, UploadRequests(0));
    assert_eq!(video.batch.level.bg2.column.requests, UploadRequests(0));
}

#[test]
fn only_the_low_byte_gates_and_the_high_byte_stays() {
    let mut video = Video::default();
    video.batch.level.bg1.column = column(64, 0);
    video.batch.level.bg1.column.requests = UploadRequests(0x0300);
    commit_exposures(&mut video);
    assert_eq!(vram(&video, 0x5010, 1), [0]);
    video.batch.level.bg1.column.requests = UploadRequests(0x0305);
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

fn exposed(target: ExposureTarget, axis: LineAxis, first_block: BlockCell) -> LevelUploads {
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
        BlockCell { x: 17, y: 0 },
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
    assert_eq!(column.left[..3], [entry(0), entry(2), entry(4)]);
    assert_eq!(column.right[..2], [entry(1), entry(3)]);
    assert_eq!(column.requests, UploadRequests(1));
    assert_eq!(uploads.bg1.row, RowUpload::default());
    assert_eq!(uploads.bg2, LayerUploads::default());
}

#[test]
fn a_column_below_the_screens_top_wraps_its_last_blocks_to_the_top() {
    let column = exposed(
        ExposureTarget::Front,
        LineAxis::Column,
        BlockCell { x: 4, y: 3 },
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
        BlockCell { x: 5, y: 16 },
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
    assert_eq!(row.top[..3], [entry(0), entry(1), entry(4)]);
    assert_eq!(row.bottom[..2], [entry(2), entry(3)]);
    assert_eq!(row.requests, UploadRequests(1));
}

#[test]
fn a_row_on_the_second_screen_wraps_to_the_first() {
    let row = exposed(
        ExposureTarget::Front,
        LineAxis::Row,
        BlockCell { x: 0x13, y: 2 },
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
        BlockCell { x: 17, y: 1 },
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
        BlockCell { x: 0, y: 0 },
    );
    let placed = PlacedLine {
        axis: LineAxis::Row,
        first_block: BlockCell { x: 1, y: 0 },
    };
    expose(&mut uploads, ExposureTarget::Front, placed, [look(0x100)]);
    assert_eq!(uploads.bg1.row.requests, UploadRequests(2));
    assert_eq!(
        uploads.bg1.row.top[..3],
        [entry(0x100), entry(0x101), entry(4)]
    );
}
