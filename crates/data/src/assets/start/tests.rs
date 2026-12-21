use super::*;
use crate::assets::world::rooms::{CERES_ELEVATOR_ROOM, FALLING_TILE_ROOM};

fn place(area: Area, number: u16, room: Option<RoomId>) -> StartPlace {
    StartPlace {
        key: StartKey { area, number },
        room,
        doorway: None,
        view: (number, 0),
        her: (0x80, 0x48),
    }
}

fn starts() -> Starts {
    Starts {
        places: Vec::from([
            place(Area::Crateria, 0, None),
            place(Area::Crateria, 0x12, None),
            place(Area::Ceres, 0, Some(CERES_ELEVATOR_ROOM)),
            place(Area::Ceres, 1, Some(CERES_ELEVATOR_ROOM)),
        ]),
        named: Vec::from([(
            NamedStart::LandingSite,
            StartKey {
                area: Area::Crateria,
                number: 0x12,
            },
        )]),
    }
}

#[test]
fn a_named_start_is_the_place_its_key_names() {
    let starts = starts();
    assert_eq!(
        starts.named(NamedStart::LandingSite),
        Some(&place(Area::Crateria, 0x12, None))
    );
}

#[test]
fn a_name_mapped_to_no_place_names_none() {
    let mut starts = starts();
    assert_eq!(starts.named(NamedStart::StationStart), None);
    starts.named.push((
        NamedStart::StationStart,
        StartKey {
            area: Area::Ceres,
            number: 2,
        },
    ));
    assert_eq!(starts.named(NamedStart::StationStart), None);
}

#[test]
fn the_station_start_is_the_place_its_name_maps_to() {
    let mut starts = starts();
    assert_eq!(starts.station_start(), None);
    starts.named.push((
        NamedStart::StationStart,
        StartKey {
            area: Area::Ceres,
            number: 0,
        },
    ));
    assert_eq!(
        starts.station_start(),
        Some(&place(Area::Ceres, 0, Some(CERES_ELEVATOR_ROOM)))
    );
}

#[test]
fn the_places_into_a_room_are_every_place_naming_it() {
    let starts = starts();
    let numbers: Vec<_> = starts
        .entering(CERES_ELEVATOR_ROOM)
        .map(|place| place.key.number)
        .collect();
    assert_eq!(numbers, [0, 1]);
    assert_eq!(starts.entering(FALLING_TILE_ROOM).count(), 0);
}
