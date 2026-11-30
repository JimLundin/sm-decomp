use super::*;

#[test]
fn a_model_palette_refuses_a_colour_word_wider_than_15_bits() {
    let at = RomAddress::new(0, 0x8000);
    let mut bytes = [0; ROW_COLOURS * 2];
    bytes[1] = 0x80;
    assert_eq!(palette(Lorom::new(&bytes), at), Err(ColourError::Bits(at)));
}
