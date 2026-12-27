use super::Origin;
use crate::replay::result::Outcome;
use crate::replay::{borrowed, index::Index};

#[test]
fn checking_the_admitted_origin_rejects_the_other_valid_standing_contract() {
    let index = Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let find = |id| {
        index
            .cases
            .iter()
            .find(|case| case.id.as_str() == id)
            .unwrap()
    };
    let mut suspended = find("appearance/elevator-standing-suspended").clone();
    let locked = find("appearance/elevator-standing-picture");
    assert!(Origin::SuspendedStanding.check(&suspended, 0).is_ok());
    suspended.borrowed.clone_from(&locked.borrowed);
    assert!(borrowed::is_valid(&suspended));
    let expected = Outcome::DataFailure {
        cut: Some(0),
        source: "borrowed operations for the admitted escape origin".into(),
    };
    assert!(
        matches!(Origin::SuspendedStanding.check(&suspended, 0), Err(error) if error == expected)
    );
}
