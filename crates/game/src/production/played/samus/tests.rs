use super::{Between, Contact};
use crate::production::played::tests::{content_with, inputs, rules, state};
use data::assets::art::{Colour, RowColours};
use data::assets::samus::palettes::SamusPalettes;
use samus_movement::Hit;
use types::{Action, PushFrames, Side};

/// A hit on her frame throws her back and pulses her hurt colours, and she plays on through
/// the push's next frame: every pose the push takes her into has its body and its clip.
#[test]
fn a_hit_throws_her_back_in_her_hurt_colours() {
    let palettes = SamusPalettes {
        hurt: RowColours(core::array::from_fn(|place| {
            Colour::new(0x1000 + u16::try_from(place).unwrap()).unwrap()
        })),
        ..SamusPalettes::default()
    };
    let content = content_with(&palettes);
    let hurt = crate::production::pulse_colours(&palettes).hurt;
    let mut state = state(Vec::new());
    let frame_inputs = inputs(types::Buttons::default());
    let hit = Hit {
        side: Side::Left,
        push: PushFrames::new(5).unwrap(),
    };
    let (her, ()) = state
        .her_frame(&frame_inputs, &content, &rules(), &[], |_| {
            Ok(Between {
                played: (),
                hit: Some(Contact {
                    hit,
                    worth: types::WholeEnergy::new(15).unwrap(),
                }),
                energy: types::WholeEnergy::new(84).unwrap(),
            })
        })
        .unwrap();
    assert!(her.outcome.as_ref().unwrap().push_started);
    assert_eq!(her.samus.knockback.time_left, PushFrames::new(4).unwrap());
    assert_eq!(her.samus.knockback.side, Side::Left);
    assert!(her.samus.knockback.push.is_some());
    assert_eq!(her.samus.pose.action, Action::Recoiling);
    assert_eq!(her.figure.pose, her.samus.pose);
    assert_eq!(her.appearance.hurt_count.frames(), 2);
    assert_eq!(her.colours, Some(hurt));

    state
        .samus
        .played(her.samus, &her, samus_movement::JumpButton::Up);
    let (next, ()) = state
        .her_frame(&frame_inputs, &content, &rules(), &[], |_| {
            Ok(Between {
                played: (),
                hit: None,
                energy: types::WholeEnergy::new(99).unwrap(),
            })
        })
        .unwrap();
    assert_eq!(next.samus.knockback.time_left, PushFrames::new(3).unwrap());
    assert_eq!(next.samus.pose.action, Action::Recoiling);
    assert_eq!(next.appearance.hurt_count.frames(), 3);
}
