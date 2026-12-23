use super::{Envelope, Fault, Key, MAGIC, decode};

#[test]
fn invalid_headers_and_corrupt_payloads_have_distinct_errors() {
    let mut envelope = Envelope {
        magic: MAGIC,
        key: Key::current(),
        payload: Vec::from([7, 3]).into(),
    };
    let refused = |candidate: &Envelope| decode(&canonical::try_to_bytes(candidate).unwrap()).err();
    envelope.magic[7] ^= 1;
    assert_eq!(refused(&envelope), Some(Fault::Format));
    envelope.magic = MAGIC;
    envelope.key.rom[0] ^= 1;
    assert_eq!(refused(&envelope), Some(Fault::Rom));
    envelope.key = Key::current();
    envelope.key.schema[0] ^= 1;
    assert_eq!(refused(&envelope), Some(Fault::Schema));
    envelope.key = Key::current();
    envelope.key.importer ^= 1;
    assert_eq!(refused(&envelope), Some(Fault::Importer));
    envelope.key = Key::current();
    assert_eq!(refused(&envelope), Some(Fault::Fingerprint));
}
