use super::*;
use types::Flip;

#[test]
fn every_attribute_word_round_trips() {
    for word in 0..=u16::MAX {
        assert_eq!(SpriteAttributes::from_word(word).word(), word);
    }
    let flipped = SpriteAttributes::from_word(0xC1FF);
    assert!(flipped.flip_x && flipped.flip_y);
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
    let [piece] = figure.pieces() else {
        panic!("one entry is one piece");
    };
    assert_eq!((piece.offset.x(), piece.offset.y()), (-3, -2));
    assert_eq!(piece.size, sprite::SpriteSize::Large);
    assert_eq!(
        (
            piece.picture.get(),
            piece.colour_row.get(),
            piece.priority.get()
        ),
        (0x121, 6, 1)
    );
    assert_eq!(piece.flip, Flip::Across);
}
