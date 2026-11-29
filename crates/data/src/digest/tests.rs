use super::*;

/// Every stored fingerprint depends on this exact function, so a change to it must
/// fail here.
#[test]
fn the_digest_is_the_one_the_fingerprints_were_taken_with() {
    let mut digest = Digest::default();
    assert_eq!(digest.finish(), 0xcbf2_9ce4_8422_2325);
    digest.write(b"sm-decomp digest");
    assert_eq!(digest.finish(), 0x619b_8bdf_b4a8_3537);
    digest.write_u64(7);
    assert_eq!(digest.finish(), 0xf546_e3f9_213e_d8ea);
}
