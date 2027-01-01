use super::{DuplicateKey, Row, Table};
use serde::Deserialize;
use serde::de::value::{Error, MapDeserializer, SeqDeserializer};

struct Value(u8);

#[test]
fn empty_without_defaults() -> Result<(), DuplicateKey> {
    type Empty = Table<crate::DoorwayId, Value>;
    for table in [Empty::default(), Empty::new(Vec::new())?] {
        assert!(table.is_empty());
        assert_eq!(table.len(), 0);
        assert!(table.iter().next().is_none());
        assert!(table.get(crate::DoorwayId(4)).is_none());
    }
    Ok(())
}

#[test]
fn single_unconstrained_value() -> Result<(), DuplicateKey> {
    let table = Table::new(vec![Row {
        key: 7,
        value: Value(3),
    }])?;
    assert_eq!(table.len(), 1);
    assert_eq!(table.get(7).map(|value| value.0), Some(3));
    Ok(())
}

fn row(key: u8, value: u8) -> Row<u8, u8> {
    Row { key, value }
}

fn load(rows: &[Row<u8, u8>]) -> Result<Table<u8, u8>, Error> {
    let records = rows
        .iter()
        .map(|row| MapDeserializer::new([("key", row.key), ("value", row.value)].into_iter()));
    Table::deserialize(SeqDeserializer::new(records))
}

#[test]
fn sparse_rows_have_one_canonical_order() -> Result<(), Box<dyn std::error::Error>> {
    let input = vec![row(90, 3), row(2, 7), row(40, 1)];
    let sorted = vec![row(2, 7), row(40, 1), row(90, 3)];
    let loaded = load(&input)?;
    let table = Table::new(input)?;
    assert_eq!(loaded, table);
    assert!(table.iter().eq(&sorted));
    assert_eq!(table, Table::new(sorted)?);
    assert!(!table.is_empty());
    assert_eq!(table.len(), 3);
    assert_eq!(table.get(2), Some(&7));
    assert_eq!(table.get(40), Some(&1));
    assert_eq!(table.get(41), None);
    assert_eq!(table.get(90), Some(&3));
    Ok(())
}

#[test]
fn repeats_fail_on_construction_and_load() {
    for value in [1, 2] {
        for rows in [
            vec![row(5, 1), row(5, value)],
            vec![row(5, 1), row(3, 9), row(5, value)],
            vec![row(5, 1), row(5, value), row(5, 1)],
        ] {
            assert!(load(&rows).is_err());
            assert_eq!(Table::new(rows), Err(DuplicateKey));
        }
    }
}
