use super::super::*;

#[test]
fn progress_carries_ordered_world_reports_through_a_checkpoint() {
    let mut production = Production::admit_world(
        State {
            progress: Some(session::progress::Progress::default()),
            ..State::default()
        },
        Selection::from_fn(|system| system == System::Progress),
        Content::default(),
        Rules::default(),
    )
    .unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(AdvanceInput::Systems(FrameInput::default())),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Progress)
        ))
    );
    assert_eq!(production.save().unwrap(), saved);
    let expected = ProductionOutputs::Systems(Box::new(Bus {
        progress: Some(session::progress::Asked::Nothing),
        ..Bus::default()
    }));
    assert_eq!(
        production.advance(reports.as_slice().into()),
        Ok(expected.clone())
    );
    let saved = production.save().unwrap();
    let mut restored = Production::restore(
        &saved,
        ProductionContent::Systems(Box::default()),
        ProductionRules::Systems(Box::default()),
    )
    .unwrap();
    assert_eq!(restored.world(), production.world());
    assert_eq!(restored.advance(reports.as_slice().into()), Ok(expected));
    assert_eq!(
        restored
            .world()
            .unwrap()
            .progress
            .as_ref()
            .unwrap()
            .zebetites
            .get(),
        2
    );
}
