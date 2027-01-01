use super::{Row, Table, TableError};
use serde::Deserialize;
use serde::de::value::{Error, MapDeserializer, SeqDeserializer};

struct Value(u8);

#[test]
fn empty_without_defaults() -> Result<(), TableError> {
    type Empty = Table<crate::DoorwayId, Value>;
    let input = Vec::new();
    let expected_empty = input.is_empty();
    for table in [Empty::default(), Empty::new(input)?] {
        assert_eq!(table.is_empty(), expected_empty);
        assert_eq!(table.len(), 0);
        assert_eq!(table.iter().next().map(|row| row.value.0), None);
        assert_eq!(table.get(crate::DoorwayId(4)).map(|value| value.0), None);
    }
    Ok(())
}

#[test]
fn single_unconstrained_value() -> Result<(), TableError> {
    let table = Table::new(Vec::from([Row {
        key: 7,
        value: Value(3),
    }]))?;
    assert_eq!(table.len(), 1);
    assert_eq!(table.get(7).map(|value| value.0), Some(3));
    Ok(())
}

fn row(key: u16, value: u16) -> Row<u16, u16> {
    Row { key, value }
}

fn load(rows: &[Row<u16, u16>]) -> Result<Table<u16, u16>, Error> {
    let records = rows
        .iter()
        .map(|row| MapDeserializer::new([("key", row.key), ("value", row.value)].into_iter()));
    Table::deserialize(SeqDeserializer::new(records))
}

#[test]
fn sparse_rows_have_one_canonical_order() -> Result<(), TableError> {
    let input = Vec::from([row(90, 3), row(2, 7), row(40, 1)]);
    let sorted = Vec::from([row(2, 7), row(40, 1), row(90, 3)]);
    assert_eq!(load(&input).unwrap_err().to_string(), "unordered keys");
    let loaded = load(&sorted).unwrap();
    let table = Table::new(input)?;
    assert_eq!(loaded, table);
    assert_eq!(
        table.iter().collect::<Vec<_>>(),
        sorted.iter().collect::<Vec<_>>()
    );
    assert_eq!(table.is_empty(), sorted.is_empty());
    assert_eq!(table, Table::new(sorted)?);
    assert_eq!(table.len(), 3);
    assert_eq!(table.get(2), Some(&7));
    assert_eq!(table.get(40), Some(&1));
    assert_eq!(table.get(41), None);
    assert_eq!(table.get(90), Some(&3));
    Ok(())
}

#[test]
fn load_accepts_strictly_increasing_keys() -> Result<(), TableError> {
    for rows in [
        Vec::new(),
        Vec::from([row(256, 1)]),
        Vec::from([row(255, 1), row(256, 2)]),
    ] {
        assert_eq!(load(&rows).unwrap(), Table::new(rows)?);
    }
    Ok(())
}

#[test]
fn load_rejects_inversions() {
    for rows in [
        Vec::from([row(256, 1), row(255, 2)]),
        Vec::from([row(1, 1), row(2, 2), row(4, 3), row(3, 4)]),
    ] {
        assert_eq!(load(&rows).unwrap_err().to_string(), "unordered keys");
    }
}

#[test]
fn repeats_fail_on_construction_and_load() {
    for value in [1, 2] {
        for rows in [
            Vec::from([row(5, 1), row(5, value)]),
            Vec::from([row(5, 1), row(5, value), row(5, 1)]),
        ] {
            assert_eq!(load(&rows).unwrap_err().to_string(), "duplicate key");
            assert_eq!(Table::new(rows), Err(TableError::DuplicateKey));
        }
        let separated = Vec::from([row(5, 1), row(9, 9), row(5, value)]);
        assert_eq!(load(&separated).unwrap_err().to_string(), "unordered keys");
        assert_eq!(Table::new(separated), Err(TableError::DuplicateKey));
    }
}
