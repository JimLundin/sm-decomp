use super::*;

#[test]
fn every_attribute_word_round_trips() {
    for word in 0..=u16::MAX {
        assert_eq!(SpriteAttributes::from_word(word).word(), word);
    }
    let flipped = SpriteAttributes::from_word(0xC1FF);
    assert!(flipped.flip_x && flipped.flip_y);
    assert_eq!(flipped.tile, 0x1FF);
}
