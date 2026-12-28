use super::{Lorom, TABLE, Why, import};
use crate::rom::write_test_words;

#[test]
fn rib_sources_must_match_every_published_transfer() {
    let mut image = vec![0; 0x20_0000];
    let entries = [
        20,
        0x9840,
        0x9a40,
        20,
        0xb800,
        0xb900,
        20,
        0xb840,
        0xb940,
        20,
        0xb800,
        0xb900,
        TABLE.offset,
    ];
    write_test_words(&mut image, TABLE, &entries);
    assert_eq!(import(Lorom::new(&image)).err(), None);
    for index in [1, 2, 4, 5, 7, 8] {
        let mut changed = entries;
        changed[index] = 0x8100;
        changed[10] = changed[4];
        changed[11] = changed[5];
        write_test_words(&mut image, TABLE, &changed);
        assert_eq!(import(Lorom::new(&image)).unwrap_err().why, Why::Layout);
    }
}
