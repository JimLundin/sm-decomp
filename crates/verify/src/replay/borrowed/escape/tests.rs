use super::Origin;
use crate::replay::result::Outcome;
use crate::replay::{
    borrowed,
    index::{Case, Index},
};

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
    let standing = find("appearance/elevator-standing-suspended");
    let locked = find("appearance/elevator-standing-picture");
    assert_eq!(
        Origin::SuspendedStanding
            .check(standing, &index.operations, 0)
            .err(),
        None,
        "Origin::SuspendedStanding.check(&suspended, 0) must be accepted"
    );
    let suspended = Case {
        borrowed: locked.borrowed.clone(),
        ..standing.clone()
    };
    assert_eq!(
        Origin::candidates(&suspended)
            .into_iter()
            .filter(|&origin| borrowed::is_valid_for(&suspended, &index.operations, Some(origin)))
            .collect::<Vec<Origin>>(),
        [Origin::Standing]
    );
    let expected = Outcome::DataFailure {
        cut: Some(0),
        source: "borrowed operations for the admitted escape origin".into(),
    };
    assert_eq!(
        Origin::SuspendedStanding
            .check(&suspended, &index.operations, 0)
            .err(),
        Some(expected)
    );
}
