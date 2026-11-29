use super::*;

#[test]
fn each_room_has_its_place_as_its_id_and_a_name_of_its_own() {
    for (place, entry) in ROOMS.iter().enumerate() {
        assert_eq!(usize::from(entry.id.0), place);
        assert_eq!(name(entry.id), Some(entry.name));
        assert!(
            ROOMS
                .iter()
                .take(place)
                .all(|other| other.name != entry.name)
        );
    }
    assert_eq!(name(RoomId(10)), None);
}
