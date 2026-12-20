use super::{MapCells, map_cell_word, map_cells, map_squares, map_word_cell, queue_overlay};
use crate::state::video::{NmiBatch, VramSource, VramStep, VramTransfer, VramWord};
use data::assets::art::Cell;
use data::dma::HUD_TILEMAP_BUFFER;

#[test]
fn prepared_cells_preserve_words_without_flips() {
    for word in 0..=u16::MAX {
        let expected = if word < 0x4000 { Some(word) } else { None };
        assert_eq!(map_word_cell(word).map(map_cell_word), expected);
    }
}

#[test]
fn explored_cells_round_trip_through_squares() {
    let mut explored = MapCells::default();
    explored.0[0] = 1;
    explored.0[3] = 1 << 63 | 1 << 5;
    assert_eq!(map_cells(&map_squares(&explored)), Some(explored));
}

#[test]
fn the_overlays_rows_go_up_in_one_upload_from_the_huds_buffer() {
    let mut batch = NmiBatch::default();
    let cells: Vec<_> = (0..96).map(Cell::from_tilemap_word).collect();
    queue_overlay(&mut batch, 1, &cells);
    let upload = VramTransfer {
        to: VramWord(0x5820),
        step: VramStep::Row,
        source: VramSource::Words {
            from: HUD_TILEMAP_BUFFER,
            words: (0..96).collect(),
        },
    };
    assert_eq!(batch.vram, [upload]);
}
