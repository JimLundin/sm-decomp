use super::super::*;
use crate::state::owned::OwnedState;
use core::num::Wrapping;

#[test]
fn camera_and_appearance_complete_state_pins_hold() {
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::CameraPin>(),
        Ok(())
    );
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::AppearancePin>(),
        Ok(())
    );
}

#[test]
fn progress_carries_ordered_world_reports_without_a_partial_save() {
    let mut production = Production::admit(
        ProductionSeed::Progress(Box::default()),
        ProductionContent::Progress,
        ProductionRules::Progress(run_progress::Rules::default()),
    )
    .unwrap();
    for reports in [
        &[run_progress::Report::ZebetiteDestroyed][..],
        &[run_progress::Report::ZebetiteDestroyed][..],
    ] {
        assert_eq!(
            production.advance(AdvanceInput::Progress(reports)),
            Ok(ProductionOutputs::Progress)
        );
    }
    let OwnedState::Progress(state) = production.state() else {
        panic!("progress scope")
    };
    assert_eq!(state.zebetites, Wrapping(2));
    assert_eq!(
        production.save(),
        Err(SaveFault::Unsupported(Scope::Progress))
    );
}
