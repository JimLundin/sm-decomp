use super::{DiscoveryRoom, Playback, discovery};

#[test]
fn saved_rooms_keep_the_encounter_and_its_playback() {
    let room = DiscoveryRoom {
        playback: Playback::OFF,
        encounter: discovery::DiscoveryState::dormant(),
        publication: None,
    };
    let saved = canonical::try_to_bytes(&room).unwrap();
    assert_eq!(canonical::from_bytes::<DiscoveryRoom>(&saved), Ok(room));
}
