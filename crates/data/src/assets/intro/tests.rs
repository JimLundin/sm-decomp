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

#[test]
fn shared_kind_and_look_encode_every_cell_word() {
    use crate::level::{Block, cell};

    for word in 0..=u16::MAX {
        let block = Block::new(word, 0);
        assert_eq!(
            cell::word(cell::cell_kind(block.kind), cell::look(block.tile).unwrap()),
            word
        );
    }
}
