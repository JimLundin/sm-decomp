use super::{cell_mark, mark_bts, room_block, room_word};

#[test]
fn every_cell_word_and_mark_byte_comes_back_unchanged() {
    for word in 0..=u16::MAX {
        assert_eq!(room_block(word).and_then(room_word), Some(word));
    }
    for bts in 0..=u8::MAX {
        assert_eq!(mark_bts(cell_mark(bts)), Some(bts));
    }
}
