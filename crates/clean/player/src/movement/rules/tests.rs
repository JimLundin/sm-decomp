use super::MovementRules;
use types::{Parts, fixed};

#[test]
fn the_reference_rules_agree() {
    let r = MovementRules::default();
    for bounce in [r.bounces.first, r.bounces.second] {
        assert_eq!(
            bounce.slower.max(r.bounce),
            r.bounce,
            "a bounce rises {:?} slower than the bounce speed {:?}",
            bounce.slower,
            r.bounce
        );
    }
    let limit = fixed(r.move_limit, r.wall_reach.sub());
    assert_eq!(
        r.wall_reach.max(limit),
        limit,
        "the near-wall test's reach {:?} is beyond the move limit {limit:?}",
        r.wall_reach
    );
}

#[test]
fn authored_bounce_rules_require_each_active_count_once() {
    let text = toml::to_string(&MovementRules::default()).unwrap();
    assert_eq!(
        toml::from_str::<MovementRules>(&text).unwrap(),
        MovementRules::default()
    );
    for invalid in [
        text.replace(r#"at = "Once""#, r#"at = "None""#),
        text.replace(r#"at = "Once""#, r#"at = "Twice""#),
        text.replace(r#"at = "Once""#, ""),
    ] {
        assert_ne!(
            toml::from_str::<MovementRules>(&invalid).err(),
            None,
            "invalid bounce counts"
        );
    }
}
