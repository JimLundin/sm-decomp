use super::Indexed;

#[derive(serde::Deserialize)]
struct Row {
    slots: Indexed<u16>,
}

#[test]
fn sparse_indices_are_bytes_and_each_has_one_value() {
    let row = toml::from_str::<Row>("slots = [[255, 9], [0, 4]]").unwrap();
    assert_eq!(row.slots.0.get(&0), Some(&4));
    assert_eq!(row.slots.0.get(&255), Some(&9));
    assert!(
        toml::from_str::<Row>("slots = []")
            .unwrap()
            .slots
            .0
            .is_empty()
    );
    for bad in ["[[1, 1], [1, 2]]", "[[256, 9]]", "[[-1, 3]]", "[[1]]"] {
        assert_ne!(
            toml::from_str::<Row>(&format!("slots = {bad}")).err(),
            None,
            "invalid sparse indices"
        );
    }
}
