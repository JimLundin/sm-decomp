use super::SpriteColourRow;

#[test]
fn wrapping_colour_rows_keep_the_low_three_bits_of_every_word() {
    for value in u16::MIN..=u16::MAX {
        assert_eq!(
            u16::from(SpriteColourRow::from_wrapped(value).get()),
            value % 8
        );
    }
    assert_eq!(SpriteColourRow::new(8), None);
}
