#[test]
fn shared_kind_and_look_encode_every_cell_word() {
    use crate::level::{Block, cell};
    use types::room_cell::Mark;

    for word in 0..=u16::MAX {
        let mark = word.to_le_bytes()[0];
        let source = Block::new(word, mark);
        let loaded = super::loaded_cell(source, mark).unwrap();
        assert_eq!(cell::word(loaded.kind, loaded.look), word);
        assert_eq!(loaded.mark, Mark::Number(mark));
        assert_eq!(
            cell::packed_mark(&loaded.mark, crate::level::BlockKind::default()),
            mark
        );
    }
}
