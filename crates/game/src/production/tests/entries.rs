use super::super::{
    Bus, Content, FrameInput, Production, ProductionFault, Rules, State, System, Unsupported,
};

fn progress_production() -> Production {
    Production::admit_world(
        State {
            progress: Some(session::progress::Progress::default()),
            ..State::default()
        },
        types::set_of([System::Progress]),
        Content::default(),
        Rules::default(),
    )
    .unwrap()
}

#[test]
fn progress_carries_ordered_world_reports_through_a_checkpoint() {
    let mut production = progress_production();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(FrameInput::default()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Progress)
        ))
    );
    assert_eq!(production.save().unwrap(), saved);
    let expected = Bus {
        progress: Some(session::progress::Asked::Nothing),
        ..Bus::default()
    };
    assert_eq!(
        production.advance(reports.as_slice().into()),
        Ok(expected.clone())
    );
    let checkpoint = production.save().unwrap();
    let mut restored = Production::restore(
        &checkpoint,
        crate::production::Content::default(),
        crate::production::Rules::default(),
    )
    .unwrap();
    assert_eq!(restored.world(), production.world());
    assert_eq!(restored.advance(reports.as_slice().into()), Ok(expected));
    assert_eq!(
        restored.world().progress.as_ref().unwrap().zebetites.get(),
        2
    );
}
