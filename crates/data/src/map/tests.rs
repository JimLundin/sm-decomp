use super::{
    Area, AreaMap, AreaMapFault, AreaMaps, MAP_BIT_BYTES, MAP_PICTURE_COLUMNS, MAP_ROWS,
    MAPPED_AREAS, MapCells, PAGE_BYTES, PAGE_COLUMNS, ROW_BYTES,
};

fn scrambled_byte(index: usize) -> u8 {
    u8::try_from(index).unwrap().wrapping_mul(37)
}

const fn sparse_byte(byte: usize) -> u8 {
    match byte {
        0x7F => 0x01,
        0x81 => 0x80,
        _ => 0,
    }
}

const fn sparse_row(row: usize) -> u64 {
    match row {
        0 => 1 << 40,
        31 => 1 << 31,
        _ => 0,
    }
}

#[test]
fn a_cell_set_round_trips_the_bitmap() {
    let bitmap: [u8; MAP_BIT_BYTES] = core::array::from_fn(scrambled_byte);
    let cells = MapCells::from_bitmap(&bitmap);
    assert_eq!(cells.to_bitmap(), bitmap);
    let sparse = core::array::from_fn(sparse_byte);
    let expected = MapCells(core::array::from_fn(sparse_row));
    assert_eq!(MapCells::from_bitmap(&sparse), expected);
}

#[test]
fn every_bitmap_bit_addresses_its_map_cell() {
    for byte in 0..MAP_BIT_BYTES {
        for bit in 0..u8::BITS {
            let bitmap = bitmap_with(byte, 0x80 >> bit);
            let row = byte % PAGE_BYTES / ROW_BYTES;
            let column = (byte / PAGE_BYTES)
                .wrapping_mul(usize::from(PAGE_COLUMNS))
                .wrapping_add((byte % ROW_BYTES).wrapping_mul(8));
            let expected = cells_with(row, (1 << column) << bit);
            assert_eq!(MapCells::from_bitmap(&bitmap), expected);
            assert_eq!(expected.to_bitmap(), bitmap);
        }
    }
}

fn bitmap_with(place: usize, value: u8) -> [u8; MAP_BIT_BYTES] {
    let bytes = (0..MAP_BIT_BYTES)
        .map(|index| if index == place { value } else { 0 })
        .collect::<Vec<u8>>();
    bytes.try_into().expect("one byte per bitmap place")
}

fn cells_with(place: usize, value: u64) -> MapCells {
    let rows = (0..32)
        .map(|index| if index == place { value } else { 0 })
        .collect::<Vec<u64>>();
    MapCells(rows.try_into().expect("one word per map row"))
}

fn area_rows() -> Vec<AreaMap> {
    let size = usize::from(MAP_PICTURE_COLUMNS).wrapping_mul(usize::from(MAP_ROWS));
    MAPPED_AREAS
        .into_iter()
        .rev()
        .enumerate()
        .map(|(position, area)| AreaMap {
            area,
            pictures: Vec::from_iter(std::iter::repeat_n(types::Look::default(), size)),
            station: MapCells(std::array::repeat(u64::try_from(position).unwrap())),
        })
        .collect()
}

#[test]
fn area_map_lookup_keeps_every_area_and_the_original_wire_order() {
    let rows = area_rows();
    let maps = AreaMaps::try_from(rows.clone()).unwrap();
    for row in &rows {
        assert_eq!(maps.get(types::Area::try_from(row.area).unwrap()), row);
    }
    let wire = canonical::try_to_bytes(&rows).unwrap();
    assert_eq!(canonical::try_to_bytes(&maps).unwrap(), wire);
    assert_eq!(canonical::from_bytes::<AreaMaps>(&wire), Ok(maps));
}

#[test]
fn area_maps_refuse_a_missing_duplicate_or_invalid_map() {
    let mut rows = area_rows();
    let map = rows.pop().unwrap();
    assert_eq!(
        AreaMaps::try_from(rows.clone()),
        Err(AreaMapFault::Missing(map.area))
    );

    rows.push(map.clone());
    rows.push(map.clone());
    assert_eq!(
        AreaMaps::try_from(rows.clone()),
        Err(AreaMapFault::Duplicate(map.area))
    );

    let _ = rows.pop().unwrap();
    let last = rows.last_mut().unwrap();
    let _ = last.pictures.pop();
    assert_eq!(
        AreaMaps::try_from(rows.clone()),
        Err(AreaMapFault::PictureCount(map.area))
    );
    let unmapped = rows.pop().unwrap();
    rows.push(AreaMap {
        area: Area::Debug,
        ..unmapped
    });
    assert_eq!(
        AreaMaps::try_from(rows),
        Err(AreaMapFault::Unmapped(Area::Debug))
    );
}
