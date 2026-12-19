use super::{
    MapCells, map_cell_word, map_cells, map_squares, map_word_cell, queue_overlay, queue_ribs,
};
use crate::state::video::{NmiBatch, Video, VramSource, VramStep, VramTransfer, VramWord};
use data::assets::art::Cell;
use data::assets::ridley_ribs::{STRIP_WORDS, Strip};
use data::dma::Graphics;
use data::dma::{BusAddress, HUD_TILEMAP_BUFFER};

#[test]
fn restored_ribs_queue_publishes_two_complete_rows() {
    let [upper, lower] = [0x1234, 0x5678].map(|word| [word; STRIP_WORDS]);
    let strips = [upper, lower].map(|words| Strip {
        source: BusAddress::default(),
        words,
    });
    let mut video = Video::default();
    queue_ribs(&mut video.batch, &strips);
    let mut restored: Video =
        canonical::from_bytes(&canonical::try_to_bytes(&video).unwrap()).unwrap();
    for start in [0x7220, 0x7320] {
        assert_eq!(
            &restored.memory.vram[start..start + STRIP_WORDS],
            &[0; STRIP_WORDS]
        );
    }
    let serviced = restored.process_vram_writes(&Graphics::default());
    assert_eq!(
        serviced.iter().map(|write| write.to.0).collect::<Vec<_>>(),
        [0x7220, 0x7320]
    );
    assert_eq!(&restored.memory.vram[0x7220..0x7240], &upper);
    assert_eq!(&restored.memory.vram[0x7320..0x7340], &lower);
    assert_eq!(restored.batch.vram.len(), 0);
}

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
