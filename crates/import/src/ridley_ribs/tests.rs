use super::{Lorom, TABLE, Why, import};
use crate::rom::{TestPatch, blank_image};

#[test]
fn rib_sources_must_match_every_published_transfer() {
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
    let image = blank_image(0x20_0000, &[TestPatch::words(TABLE, &entries)]);
    assert_eq!(import(Lorom::new(&image)).err(), None);
    for index in [1, 2, 4, 5, 7, 8] {
        let changed: Vec<u16> = (0..entries.len())
            .map(|slot| changed_entry(&entries, index, slot))
            .collect::<Option<Vec<u16>>>()
            .unwrap();
        let changed_image = blank_image(0x20_0000, &[TestPatch::words(TABLE, &changed)]);
        assert_eq!(
            import(Lorom::new(&changed_image)).unwrap_err().why,
            Why::Layout
        );
    }
}

/// The entry at `slot` once `index` points elsewhere, where slots 10 and 11 repeat slots 4 and 5.
fn changed_entry(entries: &[u16], index: usize, slot: usize) -> Option<u16> {
    let source = match slot {
        10 => 4,
        11 => 5,
        other => other,
    };
    if source == index {
        Some(0x8100)
    } else {
        entries.get(source).copied()
    }
}
