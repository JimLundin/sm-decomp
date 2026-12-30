use super::{MovingPlayer, SamusContact};
use crate::production::played::tests::{content_with, inputs, rules, state};
use data::assets::art::{Colour, RowColours};
use data::assets::samus::palettes::SamusPalettes;
use player::movement::Hit;
use player::pose::Action;
use types::{PushFrames, Side};

fn rising_hurt() -> SamusPalettes {
    SamusPalettes {
        hurt: RowColours(core::array::from_fn(rising_colour)),
        ..SamusPalettes::default()
    }
}

fn rising_colour(place: usize) -> Colour {
    Colour::new(0x1000_u16.strict_add(u16::try_from(place).unwrap())).unwrap()
}

fn left_shove() -> play::PopulationHit {
    let hit = Hit {
        side: Side::Left,
        push: PushFrames::new(5).unwrap(),
    };
    play::PopulationHit {
        hit,
        worth: types::WholeEnergy::new(15).unwrap(),
    }
}

fn samus_turn(
    state: &crate::production::played::State,
    content: &crate::production::played::Content,
    sounds: &mut sound::EffectBatch,
    contact: SamusContact,
) -> player::PlayerReport {
    MovingPlayer {
        state,
        inputs: &inputs(types::Buttons::default()),
        content,
        rules: &rules(),
    }
    .samus_frame(&[], sounds, contact)
    .unwrap()
    .report
}

#[test]
fn a_hit_throws_samus_back_in_the_hurt_colours() {
    let palettes = rising_hurt();
    let content = content_with(&palettes);
    let hurt = crate::production::pulse_colours(&palettes).hurt;
    let mut state = state(Vec::new());
    let energy = types::WholeEnergy::new(84).unwrap();
    let mut sounds = state.effect_sender(&content).unwrap().batch();
    let hit = Some(left_shove());
    let samus = samus_turn(&state, &content, &mut sounds, SamusContact { hit, energy });
    assert_eq!(
        samus.outcome.as_ref().unwrap().push_started,
        player::movement::PushStart::Started
    );
    assert_eq!(samus.samus.knockback.time_left, PushFrames::new(4).unwrap());
    assert_eq!(samus.samus.knockback.side, Side::Left);
    assert_ne!(
        samus.samus.knockback.push, None,
        "her.samus.knockback.push must not be None"
    );
    assert_eq!(samus.samus.pose.action, Action::Recoiling);
    assert_eq!(samus.figure.pose, samus.samus.pose);
    assert_eq!(samus.appearance.hurt_count.frames(), 2);
    assert_eq!(samus.colours, Some(hurt));

    state
        .samus
        .played(samus.samus, &samus, player::movement::JumpButton::Up);
    let initial_energy = types::WholeEnergy::new(99).unwrap();
    let calm = SamusContact {
        hit: None,
        energy: initial_energy,
    };
    let next = samus_turn(&state, &content, &mut sounds, calm);
    assert_eq!(next.samus.knockback.time_left, PushFrames::new(3).unwrap());
    assert_eq!(next.samus.pose.action, Action::Recoiling);
    assert_eq!(next.appearance.hurt_count.frames(), 3);
}
