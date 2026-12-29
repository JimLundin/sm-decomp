use std::collections::BTreeMap;

use super::Indexed;

#[derive(serde::Deserialize)]
struct Row {
    slots: Indexed<u16>,
}

#[test]
fn sparse_indices_are_bytes_and_each_has_one_value() {
    let row =
        toml::from_str::<Row>("slots = [{ index = 255, value = 9 }, { index = 0, value = 4 }]")
            .unwrap();
    assert_eq!(row.slots.0.get(&0), Some(&4));
    assert_eq!(row.slots.0.get(&255), Some(&9));
    assert_eq!(
        toml::from_str::<Row>("slots = []").unwrap().slots.0,
        BTreeMap::new()
    );
    for bad in [
        "[{ index = 1, value = 1 }, { index = 1, value = 2 }]",
        "[{ index = 256, value = 9 }]",
        "[{ index = -1, value = 3 }]",
        "[{ index = 1 }]",
        "[{ index = 1, value = 1, slot = 1 }]",
    ] {
        assert_ne!(
            toml::from_str::<Row>(&format!("slots = {bad}")).err(),
            None,
            "invalid sparse indices"
        );
    }
}
