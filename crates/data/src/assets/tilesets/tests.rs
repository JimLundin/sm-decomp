use super::{
    BRINSTAR, BlockLook, BlockSource, CERES, CERES_ESCAPE, SHARED_BLOCKS, SharedElements, Tileset,
    Tilesets,
};
use crate::assets::art::{Cell, PaletteRow, TileRef};

fn blank_tileset() -> Tileset {
    Tileset {
        sheet: super::TileSheet::default(),
        looks: Vec::new(),
        palettes: super::PaletteSet::default(),
        block_source: BlockSource::Own,
    }
}

fn look(source: u16, block: u16) -> BlockLook {
    let cell = Cell {
        tile: TileRef((source << 12) | block),
        ..Cell::default()
    };
    BlockLook::from_cells(std::array::repeat(cell))
}

fn tilesets() -> Tilesets {
    let own = |block_source| Tileset {
        looks: (0..0x300).map(|block| look(2, block)).collect(),
        block_source,
        ..blank_tileset()
    };
    Tilesets {
        shared: SharedElements {
            looks: (0..SHARED_BLOCKS).map(|block| look(1, block)).collect(),
        },
        sets: types::keyed::Table::new(Vec::from([
            types::keyed::Row {
                key: CERES,
                value: own(BlockSource::Own),
            },
            types::keyed::Row {
                key: BRINSTAR,
                value: own(BlockSource::SharedThenOwn),
            },
        ]))
        .unwrap(),
    }
}

#[test]
fn a_tileset_with_the_shared_elements_draws_them_first_and_its_own_from_100h() {
    let tilesets = tilesets();
    assert_eq!(tilesets.block(BRINSTAR, 0xff), Some(look(1, 0xff)));
    assert_eq!(tilesets.block(BRINSTAR, 0x100), Some(look(2, 0)));
    assert_eq!(tilesets.block(BRINSTAR, 0x3ff), Some(look(2, 0x2ff)));
    assert_eq!(tilesets.block(CERES, 0x10), Some(look(2, 0x10)));
    assert_eq!(tilesets.block(CERES, 0x300), None);
    assert_eq!(tilesets.block(CERES_ESCAPE, 0), None);
}

#[test]
fn tileset_and_cell_encodings_round_trip_named_fields() {
    use crate::assets::art::BackgroundPriority::{Behind, Front};
    use crate::level::AxisFlip::{Normal, Reversed};
    for (priority, flip_x, flip_y, block_source) in [
        (Behind, Reversed, Normal, BlockSource::Own),
        (Front, Normal, Reversed, BlockSource::SharedThenOwn),
    ] {
        let cell = Cell {
            tile: TileRef(42),
            palette: PaletteRow(3),
            priority,
            flip_x,
            flip_y,
        };
        let bytes = canonical::try_to_bytes(&cell).unwrap();
        assert_eq!(canonical::from_bytes(&bytes), Ok(cell));
        let tileset = Tileset {
            block_source,
            ..blank_tileset()
        };
        let encoded_tileset = canonical::try_to_bytes(&tileset).unwrap();
        assert_eq!(canonical::from_bytes(&encoded_tileset), Ok(tileset));
    }
}

#[test]
fn a_sparse_tileset_table_uses_its_keys_and_refuses_repeated_keys_on_load() {
    use types::keyed::{Row, Table};
    let row = || Row {
        key: CERES_ESCAPE,
        value: blank_tileset(),
    };
    let sets = Table::new(Vec::from([row()])).unwrap();
    assert_eq!(sets.get(BRINSTAR), None);
    assert_eq!(sets.get(CERES_ESCAPE), Some(&blank_tileset()));
    let repeated = Vec::from([row(), row()]);
    let bytes = canonical::try_to_bytes(&repeated).unwrap();
    assert_eq!(
        Table::new(repeated),
        Err(types::keyed::TableError::DuplicateKey)
    );
    assert_eq!(
        canonical::from_bytes::<Table<rooms::loader::TilesetId, Tileset>>(&bytes),
        Err(canonical::DecodeError::Refused)
    );
}

#[test]
fn cartridge_tilesets_require_every_original_key_and_no_others() {
    use types::keyed::{Row, Table};
    let extra = rooms::loader::TilesetId(700);
    let rows = |key| Row {
        key,
        value: blank_tileset(),
    };
    let sets = Table::new(
        super::TILESETS
            .into_iter()
            .chain([extra])
            .map(rows)
            .collect(),
    )
    .unwrap();
    assert_eq!(
        Tilesets {
            sets,
            ..Tilesets::default()
        }
        .check_cartridge_keys(),
        Err(extra)
    );
    assert_eq!(tilesets().check_cartridge_keys(), Err(CERES_ESCAPE));
}

#[test]
fn tilesets_sort_source_rows_but_refuse_unordered_encoded_rows() {
    use types::keyed::{Row, Table};
    let sets = tilesets().sets;
    let ordered_rows: Vec<Row<_, _>> = sets.iter().cloned().collect();
    let supplied: Vec<_> = ordered_rows.into_iter().rev().collect();
    let wire = canonical::try_to_bytes(&supplied).unwrap();
    assert_eq!(Table::new(supplied).unwrap(), sets);
    assert_eq!(
        canonical::from_bytes::<Table<rooms::loader::TilesetId, Tileset>>(&wire),
        Err(canonical::DecodeError::Refused)
    );
    let ordered = canonical::try_to_bytes(&sets).unwrap();
    assert_eq!(canonical::from_bytes(&ordered), Ok(sets));
    let (_, short) = ordered.as_slice().split_last().unwrap();
    assert_eq!(
        canonical::from_raw_bytes::<Table<rooms::loader::TilesetId, Tileset>>(short),
        Err(canonical::DecodeError::UnexpectedEnd)
    );
}
