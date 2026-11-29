use super::*;

#[test]
fn each_doorway_has_its_place_as_its_id_and_a_name_of_its_own() {
    for (place, entry) in DOORWAYS.iter().enumerate() {
        assert_eq!(usize::from(entry.id.0), place);
        assert_eq!(name(entry.id), Some(entry.name));
        assert!(
            DOORWAYS
                .iter()
                .take(place)
                .all(|other| other.name != entry.name)
        );
    }
    assert_eq!(name(DoorwayId(13)), None);
}
