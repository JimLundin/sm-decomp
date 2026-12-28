use super::{DoorMark, DoorPlace, RoomMarkFlag};

#[test]
fn door_marks_can_key_shared_content() {
    let mark = DoorMark {
        door: DoorPlace(128),
        flag: RoomMarkFlag::Set,
    };
    let marks = std::collections::HashSet::from([mark]);
    assert_eq!(marks.get(&mark), Some(&mark));
    assert_ne!(mark.door, DoorPlace(0));
}
