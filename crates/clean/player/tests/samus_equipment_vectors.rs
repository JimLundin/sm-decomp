use player::equipment::{Equipment, Spin};
use serde::Deserialize;
use types::suit::Suit;
use types::{Item, Set};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    inputs: VectorItems,
    expected: ExpectedEquipment,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorItems {
    items_switched_on: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedEquipment {
    suit: Suit,
    spin: Spin,
}

#[test]
fn every_equipment_vector_passes() -> Result<(), String> {
    let text = vector_file::read("samus-equipment")?;
    let vectors: Vectors = toml::from_str(&text).map_err(|error| error.to_string())?;
    assert!(!vectors.vector.is_empty());
    for vector in vectors.vector {
        let items: Set<Item> = vector
            .inputs
            .items_switched_on
            .into_iter()
            .map(|item| (item, true))
            .collect();
        let (id, source) = (vector.id, vector.source);
        let equipment = Equipment::from(items);
        assert_eq!(equipment.suit(), vector.expected.suit, "{id} ({source})");
        assert_eq!(equipment.spin(), vector.expected.spin, "{id} ({source})");
        assert_eq!(Suit::of(&items), vector.expected.suit, "{id} ({source})");
    }
    Ok(())
}
