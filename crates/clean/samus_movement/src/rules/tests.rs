use super::Rules;
use types::{Parts, fixed};

/// The reference rules agree with each other. `Landing`: no bounce is slower than the bounce
/// speed itself, so its speed never wraps below zero. `WallJump`, `BlocksStopFlush`: the
/// near-wall test's reach is within the longest horizontal move, so the move limit never cuts
/// the test short.
#[test]
fn the_reference_rules_agree() {
    let r = Rules::default();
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
