use super::{Counted, Encoder, Format};

fn counted_beyond_u32(format: Format) -> Encoder {
    Encoder {
        out: std::iter::repeat_n(0, format.length_width()).collect(),
        format,
        counts: Vec::from([Counted {
            at: 0,
            count: 0x1_0000_0000,
        }]),
    }
}

#[test]
fn counted_identity_length_keeps_bits_above_u32() {
    let mut encoder = counted_beyond_u32(Format::Identity);
    assert_eq!(encoder.end_counted().ok(), Some(()));
    assert_eq!(encoder.out, [0, 0, 0, 0, 1, 0, 0, 0]);
}

#[test]
fn counted_checkpoint_refuses_a_length_above_u32() {
    let mut encoder = counted_beyond_u32(Format::Checkpoint);
    assert_eq!(encoder.end_counted().ok(), None);
}
