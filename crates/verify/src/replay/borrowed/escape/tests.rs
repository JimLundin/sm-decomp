use super::Origin;
use crate::replay::{borrowed, index::Index};

#[test]
fn checking_the_admitted_origin_rejects_the_other_valid_standing_contract() {
    let index = Index::parse(include_str!(
        "../../../../../../scenarios/replay/index.toml"
    ))
    .unwrap();
    let find = |id| index.cases.iter().find(|case| case.id.0 == id).unwrap();
    let mut suspended = find("appearance/elevator-standing-suspended").clone();
    let locked = find("appearance/elevator-standing-picture");
    assert!(Origin::SuspendedStanding.check(&suspended, 0).is_ok());
    suspended.borrowed.clone_from(&locked.borrowed);
    assert!(borrowed::valid(&suspended));
    assert!(Origin::SuspendedStanding.check(&suspended, 0).is_err());
}
