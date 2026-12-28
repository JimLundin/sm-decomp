use super::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry, sprite};
use types::Flip;

#[test]
fn every_attribute_word_round_trips() {
    for word in 0..=u16::MAX {
        assert_eq!(SpriteAttributes::from_word(word).word(), word);
    }
    let flipped = SpriteAttributes::from_word(0xC1FF);
    assert_eq!(flipped.flip, Flip::Both);
    assert_eq!(flipped.tile, 0x1FF);
}

#[test]
fn a_spritemap_entry_is_a_figure_piece() {
    let entry = SpritemapEntry {
        x: -3,
        y: 0xFE,
        size: SpriteSize::Large,
        attributes: SpriteAttributes::from_word(0x5D21),
    };
    let figure = Spritemap {
        entries: Vec::from([entry]),
    }
    .figure()
    .unwrap();
    let [piece] = figure
        .pieces()
        .as_array::<1>()
        .expect("one entry is one piece");
    assert_eq!((piece.offset.x(), piece.offset.y()), (-3, -2));
    assert_eq!(piece.look.size, sprite::SpriteSize::Large);
    assert_eq!(
        (
            piece.look.picture.get(),
            piece.look.colour_row.get(),
            piece.look.priority.get()
        ),
        (0x121, 6, 1)
    );
    assert_eq!(piece.look.flip, Flip::Across);
}
