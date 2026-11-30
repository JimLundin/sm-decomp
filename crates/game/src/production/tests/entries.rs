use super::super::*;
use crate::state::owned::OwnedState;

#[test]
fn progress_carries_ordered_world_reports_through_a_checkpoint() {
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
            Ok(ProductionOutputs::Progress(run_progress::Asked::Nothing))
        );
    }
    let OwnedState::Progress(state) = production.state() else {
        panic!("progress scope")
    };
    assert_eq!(state.zebetites.get(), 2);
    let saved = production.save().unwrap();
    let restored = Production::restore(
        &saved,
        ProductionContent::Progress,
        ProductionRules::Progress(run_progress::Rules::default()),
    )
    .unwrap();
    assert_eq!(restored.state(), production.state());
}
