use super::*;

#[test]
fn content_file_round_trips() {
    let rows = [4_u16, 9];
    let bytes = encode(&rows).unwrap();
    assert_eq!(decode(&bytes), Ok(rows));
}

#[test]
fn content_file_refuses_a_stale_revision() {
    let old = Key { importer: 0, ..KEY };
    let payload = canonical::to_bytes(&4_u16);
    let bytes = canonical::to_bytes(&(old, ContentFingerprint::of_bytes(&payload), payload));
    assert_eq!(decode::<u16>(&bytes), Err(Fault::Key));
}

#[test]
fn content_file_refuses_altered_payload() {
    let mut bytes = encode(&4_u16).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    assert_eq!(decode::<u16>(&bytes), Err(Fault::Fingerprint));
}
