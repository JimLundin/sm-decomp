use super::{Counted, Encoder, Format};

#[test]
fn counted_identity_length_keeps_bits_above_u32() {
    let mut encoder = Encoder {
        out: Vec::new(),
        format: Format::Identity,
    };
    let counted = Counted {
        count: 0x1_0000_0000,
        ..Counted::start(&mut encoder, None).unwrap()
    };
    assert_eq!(counted.end().ok(), Some(()));
    assert_eq!(encoder.out, [0, 0, 0, 0, 1, 0, 0, 0]);
}

#[test]
fn counted_checkpoint_refuses_a_length_above_u32() {
    let mut encoder = Encoder {
        out: Vec::new(),
        format: Format::Checkpoint,
    };
    let counted = Counted {
        count: 0x1_0000_0000,
        ..Counted::start(&mut encoder, None).unwrap()
    };
    assert_eq!(counted.end().ok(), None);
}
