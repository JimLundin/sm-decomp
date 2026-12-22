use super::Colour;

#[test]
fn the_three_channels_fill_exactly_the_admitted_colours() {
    assert_eq!(Colour::new(0), Some(Colour::BLACK));
    for bits in 0..=32767 {
        let colour = Colour::new(bits).unwrap();
        assert_eq!(Colour::from_channels(colour.channels()).bits(), bits);
    }
    assert!(Colour::new(32768).is_none());
    assert_eq!(Colour::from_channels([u16::MAX; 3]).bits(), 32767);
}
