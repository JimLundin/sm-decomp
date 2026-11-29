use super::zero_or_one;

#[test]
fn zero_and_one_in_every_spelling() {
    for text in [
        "0", "1", "0x0", "0b1", "1u8", "0_u16", "1.0", "0.0f32", "00",
    ] {
        assert!(zero_or_one(text), "{text}");
    }
    for text in ["2", "15_i16", "0x7FFF", "0b10", "0.5", "1e5", "10"] {
        assert!(!zero_or_one(text), "{text}");
    }
}
