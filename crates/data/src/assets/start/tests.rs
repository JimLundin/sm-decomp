use super::*;

fn place(area: Area, number: u16, room: u16) -> StartPlace {
    StartPlace {
        key: StartKey { area, number },
        room: RoomKey::from_room_pointer(room),
        doorway: Some(DoorKey::from_door_pointer(0x8000 | number)),
        view: (number, 0),
        her: (0x80, 0x48),
    }
}

fn starts() -> Starts {
    Starts {
        places: Vec::from([
            place(Area::Crateria, 0, 0x91f8),
            place(Area::Crateria, 0x12, 0x91f8),
            place(Area::Ceres, 0, 0xdf45),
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
        Some(&place(Area::Crateria, 0x12, 0x91f8))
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
            number: 1,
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
    assert_eq!(starts.station_start(), Some(&place(Area::Ceres, 0, 0xdf45)));
}

#[test]
fn the_places_into_a_room_are_every_place_naming_it() {
    let starts = starts();
    let numbers: Vec<_> = starts
        .entering(RoomKey::from_room_pointer(0x91f8))
        .map(|place| place.key.number)
        .collect();
    assert_eq!(numbers, [0, 0x12]);
    assert_eq!(
        starts.entering(RoomKey::from_room_pointer(0xdf8d)).count(),
        0
    );
}
