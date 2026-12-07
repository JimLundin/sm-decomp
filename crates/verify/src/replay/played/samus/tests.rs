#[test]
fn push_exit_in_air_requires_the_preceding_rise_and_no_floor_stop() {
    use super::{Action, Phase, Push, phase_after_push};

    let mut before = super::movement::seed(&vec![0; 0x10000]).unwrap();
    before.pose.action = Action::Recoiling;
    before.knockback.push = Some(Push::Down);
    before.vertical.phase = Phase::Rising;
    let mut after = before;
    after.knockback.push = None;
    after.vertical.phase = Phase::GroundFalling;

    assert_eq!(phase_after_push(&before, &after, false), Phase::Falling);
    assert_eq!(
        phase_after_push(&before, &after, true),
        Phase::GroundFalling
    );
    before.vertical.phase = Phase::Ground;
    assert_eq!(
        phase_after_push(&before, &after, false),
        Phase::GroundFalling
    );
}

#[test]
fn grounded_leap_keeps_its_footing_until_the_first_leap_move() {
    use super::{Action, Phase, Push, phase_after_push};

    let mut before = super::movement::seed(&vec![0; 0x10000]).unwrap();
    before.pose.action = Action::Recoiling;
    before.knockback.push = Some(Push::Down);
    let mut after = before;
    after.pose.action = Action::Leaping;
    after.vertical.phase = Phase::Moonfall;

    assert_eq!(phase_after_push(&before, &after, false), Phase::Ground);
    before.vertical.phase = Phase::Rising;
    assert_eq!(phase_after_push(&before, &after, false), Phase::Moonfall);
    assert_eq!(phase_after_push(&before, &after, true), Phase::Ground);
    before.pose.action = Action::Leaping;
    assert_eq!(phase_after_push(&before, &after, false), Phase::Moonfall);
}

#[test]
fn her_way_is_compared_only_while_she_carries_on() {
    use player::movement::{Carry, Dashing, Run};
    use types::{Side, ZERO};
    let run = |way, carry| {
        super::run(&Run {
            speed: ZERO,
            way,
            carry,
            dash: ZERO,
            dashing: Dashing::Off,
        })
    };
    assert_eq!(
        run(Side::Left, Carry::FollowsPad),
        run(Side::Right, Carry::FollowsPad)
    );
    assert_ne!(
        run(Side::Left, Carry::CarriesOn),
        run(Side::Right, Carry::CarriesOn)
    );
}
