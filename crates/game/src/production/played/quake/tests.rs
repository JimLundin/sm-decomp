use super::{QuakePin, stop, update};
use core::num::NonZeroU16;
use world_quake::{QuakeDirection, QuakeKind, QuakePhase, QuakeReach, QuakeSize, Shake, State};

#[test]
fn quake_shape_remains_pinned() {
    assert_eq!(canonical::model::pin_holds::<QuakePin>(), Ok(()));
}

#[test]
fn a_frame_of_plays_update_moves_what_the_shake_reaches_and_a_stop_ends_it() {
    let mut quake = State {
        phase: QuakePhase(7),
        shake: Some(Shake {
            kind: QuakeKind {
                reach: QuakeReach::Back,
                size: QuakeSize::new(3).unwrap(),
                direction: QuakeDirection::Diagonal,
            },
            remaining: NonZeroU16::new(4).unwrap(),
        }),
    };
    // 4 mod 4 is 0: the back layer moves +3 on both axes, the front stays, the actors shake.
    let effects = update(&mut quake).unwrap();
    assert_eq!((effects.back.x, effects.back.y), (3, 3));
    assert_eq!((effects.front.x, effects.front.y), (0, 0));
    assert!(effects.actors_asked);
    assert_eq!(quake.remaining().0, 3);
    assert_eq!(quake.phase, QuakePhase(8));
    stop(&mut quake);
    assert_eq!(quake.shake, None);
    assert_eq!(quake.phase, QuakePhase(8));
}
