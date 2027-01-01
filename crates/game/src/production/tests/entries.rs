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

#[test]
fn progress_preserves_unselected_state_and_matches_both_restore_paths() {
    let rules = Rules::default();
    let world = State {
        progress: Some(session::progress::Progress::default()),
        movement: Some(super::fixtures::samus()),
        ..State::default()
    };
    let mut run = Production::admit_world(
        world.clone(),
        types::set_of([System::Progress]),
        Content::default(),
        rules.clone(),
    )
    .unwrap();
    let before = run.save().unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    let input = reports.as_slice().into();
    let _ = run.advance(input).unwrap();
    let expected = run.save().unwrap();
    assert_eq!(run.state().movement, world.movement);
    let mut fresh = Production::restore(&before, Content::default(), rules).unwrap();
    let mut local = run.restore_from(&before).unwrap();
    for receiver in [&mut fresh, &mut local] {
        assert_eq!(receiver.save().unwrap(), before);
        let _ = receiver.advance(input).unwrap();
        assert_eq!(receiver.save().unwrap(), expected);
    }
}

#[test]
fn missing_audio_after_progress_rolls_back_the_whole_turn() {
    use super::fixtures;
    let mut run = Production::admit_world(
        State {
            progress: Some(session::progress::Progress::default()),
            audio: Some(Box::new(fixtures::transport())),
            ..State::default()
        },
        types::set_of([System::Progress, System::Audio]),
        fixtures::audio_system_content(fixtures::audio_content()),
        Rules::default(),
    )
    .unwrap();
    let before = run.save().unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    assert_eq!(
        run.advance(reports.as_slice().into()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Audio)
        ))
    );
    assert_eq!(run.save().unwrap(), before);
}
