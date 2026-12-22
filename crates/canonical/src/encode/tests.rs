use super::{Counted, Encoder, Format};

#[test]
fn counted_identity_length_keeps_bits_above_u32() {
    let mut bytes = Vec::new();
    let mut encoder = Encoder {
        out: &mut bytes,
        format: Format::Identity,
    };
    let mut counted = Counted::start(&mut encoder, None).unwrap();
    counted.count = 0x1_0000_0000;
    assert!(counted.end().is_ok());
    assert_eq!(bytes, [0, 0, 0, 0, 1, 0, 0, 0]);
}

#[test]
fn counted_checkpoint_refuses_a_length_above_u32() {
    let mut bytes = Vec::new();
    let mut encoder = Encoder {
        out: &mut bytes,
        format: Format::Checkpoint,
    };
    let mut counted = Counted::start(&mut encoder, None).unwrap();
    counted.count = 0x1_0000_0000;
    assert!(counted.end().is_err());
}
