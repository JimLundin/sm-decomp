use super::{HerContact, MovingPlayer};
use crate::production::played::tests::{content_with, inputs, rules, state};
use data::assets::art::{Colour, RowColours};
use data::assets::samus::palettes::SamusPalettes;
use player::movement::Hit;
use player::pose::Action;
use types::{PushFrames, Side};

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
    let contact = play::PopulationHit {
        hit,
        worth: types::WholeEnergy::new(15).unwrap(),
    };
    let energy = types::WholeEnergy::new(84).unwrap();
    let mut sounds = state.effect_sender(&content).unwrap().batch();
    let her = MovingPlayer {
        state: &state,
        inputs: &frame_inputs,
        content: &content,
        rules: &rules(),
    }
    .her_frame(
        &[],
        &mut sounds,
        HerContact {
            hit: Some(contact),
            energy,
        },
    )
    .unwrap()
    .report;
    assert_eq!(
        her.outcome.as_ref().unwrap().push_started,
        player::movement::PushStart::Started
    );
    assert_eq!(her.samus.knockback.time_left, PushFrames::new(4).unwrap());
    assert_eq!(her.samus.knockback.side, Side::Left);
    assert_ne!(
        her.samus.knockback.push, None,
        "her.samus.knockback.push must not be None"
    );
    assert_eq!(her.samus.pose.action, Action::Recoiling);
    assert_eq!(her.figure.pose, her.samus.pose);
    assert_eq!(her.appearance.hurt_count.frames(), 2);
    assert_eq!(her.colours, Some(hurt));

    state
        .samus
        .played(her.samus, &her, player::movement::JumpButton::Up);
    let initial_energy = types::WholeEnergy::new(99).unwrap();
    let next = MovingPlayer {
        state: &state,
        inputs: &frame_inputs,
        content: &content,
        rules: &rules(),
    }
    .her_frame(
        &[],
        &mut sounds,
        HerContact {
            hit: None,
            energy: initial_energy,
        },
    )
    .unwrap()
    .report;
    assert_eq!(next.samus.knockback.time_left, PushFrames::new(3).unwrap());
    assert_eq!(next.samus.pose.action, Action::Recoiling);
    assert_eq!(next.appearance.hurt_count.frames(), 3);
}
