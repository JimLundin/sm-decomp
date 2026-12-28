use super::{Envelope, Fault, IMPORTER_REVISION, Key, MAGIC, decode};

fn envelope(magic: [u8; 8], key: Key) -> Envelope {
    Envelope {
        magic,
        key,
        payload: Vec::from([7, 3]).into(),
    }
}

fn refused(candidate: &Envelope) -> Option<Fault> {
    decode(&canonical::try_to_bytes(candidate).unwrap()).err()
}

#[test]
fn invalid_headers_and_corrupt_payloads_have_distinct_errors() {
    assert_eq!(
        refused(&envelope([0; 8], Key::current())),
        Some(Fault::Format)
    );
    let foreign_rom = Key {
        rom: [0; 32],
        ..Key::current()
    };
    assert_eq!(refused(&envelope(MAGIC, foreign_rom)), Some(Fault::Rom));
    let foreign_schema = Key {
        schema: [0; 32],
        ..Key::current()
    };
    assert_eq!(
        refused(&envelope(MAGIC, foreign_schema)),
        Some(Fault::Schema)
    );
    let foreign_importer = Key {
        importer: IMPORTER_REVISION ^ 1,
        ..Key::current()
    };
    assert_eq!(
        refused(&envelope(MAGIC, foreign_importer)),
        Some(Fault::Importer)
    );
    assert_eq!(
        refused(&envelope(MAGIC, Key::current())),
        Some(Fault::Fingerprint)
    );
}
