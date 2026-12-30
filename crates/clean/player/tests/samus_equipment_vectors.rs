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
    entries: Vec<String>,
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
    assert_ne!(vectors.vector.len(), 0, "vectors.vector must not be empty");
    for vector in vectors.vector {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let items: Set<Item> = vector.inputs.items_switched_on.into_iter().collect();
        let Vector { id, source, .. } = vector;
        let equipment = Equipment::from(items);
        assert_eq!(equipment.suit(), vector.expected.suit, "{id} ({source})");
        assert_eq!(equipment.spin(), vector.expected.spin, "{id} ({source})");
        assert_eq!(Suit::of(&items), vector.expected.suit, "{id} ({source})");
    }
    Ok(())
}
