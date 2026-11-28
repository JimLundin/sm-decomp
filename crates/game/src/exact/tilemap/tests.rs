use super::*;
use crate::state::video::TilemapEntry;

#[test]
fn the_overlays_rows_go_up_in_one_upload_from_the_huds_buffer() {
    let mut batch = NmiBatch::default();
    let cells = (0..96).map(TilemapEntry::from_word).collect();
    let write = TileWrite::Overlay(OverlayRows { row: 1, cells });
    TileQueue::new(&mut batch).write(&write);
    let upload = VramTransfer {
        to: VramWord(0x5820),
        step: VramStep::Row,
        source: VramSource::Words {
            from: BusAddress {
                bank: 0x7E,
                offset: 0xC608,
            },
            words: (0..96).collect(),
        },
    };
    assert_eq!(batch.vram, [upload]);
}
