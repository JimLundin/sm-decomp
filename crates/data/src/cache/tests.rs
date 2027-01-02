use super::{ContentDigest, Envelope, Fault, MAGIC, decode};

#[test]
fn a_new_payload_prefix_selects_a_new_cache() {
    let mut digest = [0; 32];
    let old = ContentDigest(digest).file_name();
    digest[0] = 1;
    assert_ne!(ContentDigest(digest).file_name(), old);
    assert_eq!(
        ContentDigest(digest).file_name(),
        "0100000000000000.sm-content"
    );
}

#[test]
fn magic_then_digest_are_checked_before_decoding_content() {
    let refused = |magic| {
        let candidate = Envelope {
            magic,
            payload: Vec::from([7, 3]).into(),
        };
        decode(
            ContentDigest([0; 32]),
            &canonical::try_to_bytes(&candidate).unwrap(),
        )
        .err()
    };
    assert_eq!(refused([0; 8]), Some(Fault::Format));
    assert_eq!(refused(MAGIC), Some(Fault::Fingerprint));
}
