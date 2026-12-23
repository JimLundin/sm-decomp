use super::{MapCells, map_cell_word, map_cells, map_squares, map_word_cell, queue_overlay};
use crate::state::video::{NmiBatch, VramStep, VramTransfer, VramWord};
use data::assets::art::Cell;

#[test]
fn prepared_cells_preserve_words_without_flips() {
    for word in 0..=u16::MAX {
        let expected = if word < 0x4000 { Some(word) } else { None };
        assert_eq!(map_word_cell(word).map(map_cell_word), expected);
    }
}

#[test]
fn explored_cells_round_trip_through_squares() {
    let explored = MapCells(core::array::from_fn(|row| match row {
        0 => 1,
        3 => 1 << 63 | 1 << 5,
        _ => 0,
    }));
    assert_eq!(map_cells(&map_squares(&explored)), Some(explored));
}

#[test]
fn hud_rows_publish_together_in_order() {
    let mut batch = NmiBatch::default();
    let cells: Vec<Cell> = (0..96).map(Cell::from_tilemap_word).collect();
    queue_overlay(&mut batch, 1, &cells);
    let upload = VramTransfer {
        to: VramWord(0x5820),
        step: VramStep::Row,
        words: (0..96).collect(),
    };
    assert_eq!(batch.vram, [upload]);
}
