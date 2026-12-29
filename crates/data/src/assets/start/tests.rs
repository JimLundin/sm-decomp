use super::{
    Area, InvalidContent, NamedStart, NamedStartRow, RoomId, StartKey, StartPlace, Starts,
};
use crate::assets::world::rooms::{CERES_ELEVATOR_ROOM, FALLING_TILE_ROOM};

fn place(area: Area, number: u16, room: Option<RoomId>) -> StartPlace {
    StartPlace {
        key: StartKey { area, number },
        room,
        doorway: None,
        view: types::Pair { x: number, y: 0 },
        her: types::Pair { x: 0x80, y: 0x48 },
    }
}

fn places() -> Vec<StartPlace> {
    Vec::from([
        place(Area::Crateria, 0, None),
        place(Area::Crateria, 0x12, None),
        place(Area::Ceres, 0, Some(CERES_ELEVATOR_ROOM)),
        place(Area::Ceres, 1, Some(CERES_ELEVATOR_ROOM)),
    ])
}

const LANDING: NamedStartRow = NamedStartRow {
    name: NamedStart::LandingSite,
    key: StartKey {
        area: Area::Crateria,
        number: 0x12,
    },
};

const STATION: NamedStartRow = NamedStartRow {
    name: NamedStart::StationStart,
    key: StartKey {
        area: Area::Ceres,
        number: 0,
    },
};

#[test]
fn a_named_start_is_the_place_its_key_names() {
    let starts = Starts::new(places(), Vec::from([LANDING, STATION])).unwrap();
    assert_eq!(starts.validate(), Ok(()));
    assert_eq!(
        starts.named(NamedStart::LandingSite),
        Some(&place(Area::Crateria, 0x12, None))
    );
    assert_eq!(
        starts.station_start(),
        Some(&place(Area::Ceres, 0, Some(CERES_ELEVATOR_ROOM)))
    );
    assert_eq!(starts.named(NamedStart::Elsewhere), None);
}

#[test]
fn invalid_start_places_and_names_are_refused() {
    let missing = Starts::new(places(), Vec::from([LANDING])).unwrap();
    assert_eq!(missing.station_start(), None);
    assert_eq!(
        missing.validate(),
        Err(InvalidContent::NamedStart(NamedStart::StationStart))
    );
    assert_eq!(
        Starts::new(places(), vec![LANDING, STATION, STATION]),
        Err(InvalidContent::NamedStart(NamedStart::StationStart))
    );
    assert_eq!(
        Starts::new(
            places(),
            vec![NamedStartRow {
                name: NamedStart::StationStart,
                key: StartKey {
                    area: Area::Ceres,
                    number: 2
                }
            }],
        ),
        Err(InvalidContent::NamedStart(NamedStart::StationStart))
    );
    let mut duplicate = places();
    let first = duplicate.first().copied().expect("a first start place");
    duplicate.push(first);
    assert_eq!(
        Starts::new(duplicate, vec![LANDING, STATION]),
        Err(InvalidContent::Start(first.key))
    );
}

#[test]
fn start_rows_round_trip_in_their_original_order() {
    #[derive(serde::Serialize)]
    struct NamedRow {
        name: NamedStart,
        key: StartKey,
    }

    #[derive(serde::Serialize)]
    struct StartRows {
        places: Vec<StartPlace>,
        named: Vec<NamedRow>,
    }

    let named = Vec::from([STATION, LANDING]);
    let rows = StartRows {
        places: places(),
        named: named
            .iter()
            .map(|&NamedStartRow { name, key }| NamedRow { name, key })
            .collect(),
    };
    let starts = Starts::new(rows.places.clone(), named).unwrap();
    let wire = canonical::try_to_bytes(&rows).unwrap();
    assert_eq!(canonical::try_to_bytes(&starts).unwrap(), wire);
    assert_eq!(canonical::from_bytes::<Starts>(&wire), Ok(starts));
}

#[test]
fn the_places_into_a_room_are_every_place_naming_it() {
    let starts = Starts::new(places(), Vec::from([LANDING, STATION])).unwrap();
    let numbers: Vec<u16> = starts
        .entering(CERES_ELEVATOR_ROOM)
        .into_iter()
        .map(|place| place.key.number)
        .collect();
    assert_eq!(numbers, [0, 1]);
    assert_eq!(starts.entering(FALLING_TILE_ROOM).len(), 0);
}
