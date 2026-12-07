use super::MovementRules;
use types::{Parts, fixed};

#[test]
fn the_reference_rules_agree() {
    let r = MovementRules::default();
    for bounce in r.bounces {
        assert!(
            bounce.slower <= r.bounce,
            "a bounce rises {:?} slower than the bounce speed {:?}",
            bounce.slower,
            r.bounce
        );
    }
    let limit = fixed(r.move_limit, r.wall_reach.sub());
    assert!(
        r.wall_reach <= limit,
        "the near-wall test's reach {:?} is beyond the move limit {limit:?}",
        r.wall_reach
    );
}
