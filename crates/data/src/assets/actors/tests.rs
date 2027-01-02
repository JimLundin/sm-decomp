use super::{EnemyGraphics, Species, SpeciesId, SpriteSet, room_colours};
use types::keyed::{Row, Table};

#[test]
fn sparse_species_share_one_owner_per_key_and_refuse_conflicting_rows() {
    let sparse = EnemyGraphics {
        species: SpeciesId(u16::MAX),
        row: SpriteSet::FIRST,
    };
    let colours = room_colours(&[sparse, sparse]).unwrap();
    let first = colours.species.first().unwrap();
    assert_eq!(colours.species.get(1), Some(first));
    assert_eq!(colours.owner_sets.sprite(first.owner), Ok(sparse.row));
    let conflict = EnemyGraphics {
        row: SpriteSet::of::<1>(),
        ..sparse
    };
    assert_eq!(
        room_colours(&[sparse, conflict]).map(|result| result.species.len()),
        None
    );
}

#[test]
fn species_load_by_key_and_distinguish_no_palette_from_no_species() {
    let species = |id| Row {
        key: SpeciesId(id),
        value: Species { palette: None },
    };
    let table = Table::new(Vec::from([species(900), species(2)])).unwrap();
    assert_eq!(table.get(SpeciesId(900)), Some(&species(900).value));
    assert_eq!(table.get(SpeciesId(1)), None);
    for rows in [[species(2), species(2)], [species(900), species(2)]] {
        let bytes = canonical::try_to_bytes(&rows.to_vec()).unwrap();
        assert_eq!(
            canonical::from_bytes::<Table<SpeciesId, Species>>(&bytes),
            Err(canonical::DecodeError::Refused)
        );
    }
}
