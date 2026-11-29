use super::kind;
use world_quake::{QuakeDirection, QuakeReach};

#[test]
fn a_kind_code_names_its_reach_size_and_direction_and_none_past_the_36() {
    // The doors' small and strong shakes, and the door of Ridley's room's.
    for (code, reach, size) in [
        (0x14, QuakeReach::Whole, 1),
        (0x1A, QuakeReach::Whole, 3),
        (0x1D, QuakeReach::Back, 1),
        (0x23, QuakeReach::Back, 3),
    ] {
        let decoded = kind(code).unwrap();
        assert_eq!(decoded.reach, reach);
        assert_eq!(decoded.size.pixels(), size);
        assert_eq!(decoded.direction, QuakeDirection::Diagonal);
    }
    assert_eq!(kind(0).unwrap().reach, QuakeReach::Front);
    assert_eq!(kind(0).unwrap().direction, QuakeDirection::Sideways);
    assert_eq!(kind(0x0A).unwrap().reach, QuakeReach::Scenery);
    assert_eq!(kind(0x0A).unwrap().direction, QuakeDirection::UpAndDown);
    assert!(kind(0x24).is_err());
}
