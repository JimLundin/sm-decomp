use super::{ActorClockPin, participation};

#[test]
fn shaft_actor_clock_shape_stays_pinned() {
    assert_eq!(canonical::model::pin_holds::<ActorClockPin>(), Ok(()));
}
use boss_ceres_ridley::{
    FirstPuffWait, MountedVent, Puff, PuffFigure, Rules, ShaftView, Vent, VentFacing, VentPhase,
};
use core::num::{NonZeroU8, Wrapping};
use enemy_interactions::actor::Participation;
use types::Pair;

#[test]
fn each_legal_phase_change_receipts_exactly_one_eligible_vent_turn() {
    let origin = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
    let outside = Pair {
        x: Wrapping(300),
        y: Wrapping(0),
    };
    let view = ShaftView {
        matrix: [256, 0, 0, 256],
        pivot: origin,
    };
    let mut phases = Vec::new();
    for wait in (1..=32).map(|n| FirstPuffWait::new(n).unwrap()) {
        phases.extend([VentPhase::Placed(wait), VentPhase::AwaitingFirstPuff(wait)]);
    }
    for figure in (1..=7).map(|n| PuffFigure::new(n).unwrap()) {
        for hold in 1..=3 {
            phases.push(VentPhase::Puffing(Puff::new(figure, hold).unwrap()));
        }
    }
    phases.extend((1..=255).map(|n| VentPhase::Resting(NonZeroU8::new(n).unwrap())));
    for rest in (1..=255).map(|n| NonZeroU8::new(n).unwrap()) {
        let rules = Rules {
            steam_rest: rest,
            ..Rules::default()
        };
        for phase in &phases {
            let mut vent = MountedVent::new(Vent {
                facing: VentFacing::Left,
                position: origin,
                phase: *phase,
            });
            assert_eq!(vent.run(outside, view, None, &rules), None);
            assert_eq!(
                participation(*phase, vent.vent.phase),
                Participation::Skipped
            );
            assert_eq!(vent.run(origin, view, None, &rules), None);
            assert_eq!(participation(*phase, vent.vent.phase), Participation::Ran);
        }
    }
}
