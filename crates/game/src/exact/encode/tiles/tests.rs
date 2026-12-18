use super::{map_cell_word, map_word_cell, queue_ribs};
use crate::state::video::Video;
use data::assets::ridley_ribs::{STRIP_WORDS, Strip};
use data::dma::BusAddress;
use data::dma::Graphics;

#[test]
fn restored_ribs_queue_publishes_two_complete_rows() {
    let [upper, lower] = [0x1234, 0x5678].map(|word| [word; STRIP_WORDS]);
    let strips = [upper, lower].map(|words| Strip {
        source: BusAddress::default(),
        words,
    });
    let mut video = Video::default();
    queue_ribs(&mut video.batch, &strips);
    let mut restored: Video = canonical::from_bytes(&canonical::to_bytes(&video)).unwrap();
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
        let expected = (word < 0x4000).then_some(word);
        assert_eq!(map_word_cell(word).map(map_cell_word), expected);
    }
}
