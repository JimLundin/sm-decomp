use super::{Envelope, Fault, Key, MAGIC, decode};

#[test]
fn invalid_headers_and_corrupt_payloads_have_distinct_errors() {
    let mut invalid_format = Envelope {
        magic: MAGIC,
        key: Key::current(),
        payload: Vec::from([7, 3]).into(),
    };
    let refused = |candidate: &Envelope| decode(&canonical::try_to_bytes(candidate).unwrap()).err();
    invalid_format.magic[7] ^= 1;
    assert_eq!(refused(&invalid_format), Some(Fault::Format));

    let mut foreign_rom = Envelope {
        magic: MAGIC,
        ..invalid_format
    };
    foreign_rom.key.rom[0] ^= 1;
    assert_eq!(refused(&foreign_rom), Some(Fault::Rom));

    let mut foreign_schema = Envelope {
        key: Key::current(),
        ..foreign_rom
    };
    foreign_schema.key.schema[0] ^= 1;
    assert_eq!(refused(&foreign_schema), Some(Fault::Schema));

    let mut foreign_importer = Envelope {
        key: Key::current(),
        ..foreign_schema
    };
    foreign_importer.key.importer ^= 1;
    assert_eq!(refused(&foreign_importer), Some(Fault::Importer));

    let corrupt_payload = Envelope {
        key: Key::current(),
        ..foreign_importer
    };
    assert_eq!(refused(&corrupt_payload), Some(Fault::Fingerprint));
}
