use super::{
    Area, InvalidContent, NamedStart, Names, PlaceRow, StartKey, StartPlace, Starts, Table,
};
use crate::assets::world::rooms::{CERES_ELEVATOR_ROOM, FALLING_TILE_ROOM};

const LANDING: StartKey = StartKey {
    area: Area::Crateria,
    number: 18,
};
const STATION: StartKey = StartKey {
    area: Area::Ceres,
    number: 0,
};
const NAMES: Names = Names {
    station: STATION,
    landing: LANDING,
    elsewhere: None,
};

fn place(key: StartKey) -> PlaceRow {
    PlaceRow {
        key,
        value: StartPlace {
            room: if key.area == Area::Ceres {
                Some(CERES_ELEVATOR_ROOM)
            } else {
                None
            },
            doorway: None,
            view: types::Pair {
                x: key.number,
                y: 0,
            },
            samus: types::Pair { x: 128, y: 72 },
        },
    }
}

#[test]
fn a_named_start_is_the_place_its_key_names() {
    let other = StartKey {
        number: 1,
        ..STATION
    };
    let places = Table::new(Vec::from([other, STATION, LANDING].map(place))).unwrap();
    let starts = Starts::new(places, NAMES).unwrap();
    assert_eq!(
        starts.named(NamedStart::LandingSite),
        Some(&place(LANDING).value)
    );
    assert_eq!(starts.station_start(), Some(&place(STATION).value));
    assert_eq!(starts.named(NamedStart::Elsewhere), None);
    let numbers: Vec<u16> = starts
        .entering(CERES_ELEVATOR_ROOM)
        .map(|row| row.key.number)
        .collect();
    assert_eq!(numbers, [0, 1]);
    assert_eq!(starts.entering(FALLING_TILE_ROOM).count(), 0);
    let wire = canonical::try_to_bytes(&starts).unwrap();
    assert_eq!(canonical::from_bytes::<Starts>(&wire), Ok(starts));
}

#[test]
fn names_must_resolve_and_encoded_places_must_be_strictly_ordered() {
    for (key, missing) in [
        (STATION, NamedStart::LandingSite),
        (LANDING, NamedStart::StationStart),
    ] {
        let places = Table::new(Vec::from([place(key)])).unwrap();
        assert_eq!(
            Starts::new(places, NAMES),
            Err(InvalidContent::NamedStart(missing))
        );
    }
    let layouts: [&[StartKey]; 4] = [
        &[STATION],
        &[LANDING],
        &[STATION, LANDING],
        &[LANDING, STATION, STATION],
    ];
    for rows in layouts {
        let places: Vec<_> = rows.iter().copied().map(place).collect();
        let bytes = canonical::try_to_bytes(&UncheckedStarts {
            places,
            names: NAMES,
        })
        .unwrap();
        assert_eq!(
            canonical::from_bytes::<Starts>(&bytes),
            Err(canonical::DecodeError::Refused)
        );
    }
}

#[derive(serde::Serialize)]
struct UncheckedStarts {
    places: Vec<PlaceRow>,
    names: Names,
}
