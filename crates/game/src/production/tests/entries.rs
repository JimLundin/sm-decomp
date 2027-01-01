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
    assert_eq!(restored.progress(), production.progress());
    assert_eq!(restored.advance(reports.as_slice().into()), Ok(expected));
    assert_eq!(restored.progress().unwrap().zebetites.get(), 2);
}

#[test]
fn progress_refuses_unrelated_state_instead_of_discarding_it() {
    let world = State {
        progress: Some(session::progress::Progress::default()),
        movement: Some(super::fixtures::samus()),
        ..State::default()
    };
    assert_eq!(
        Production::admit_world(
            world,
            types::set_of([System::Progress]),
            Content::default(),
            Rules::default()
        ),
        Err(super::super::AdmissionFault::WrongScope)
    );
}

#[test]
fn progress_checkpoint_contains_only_the_selected_payload() {
    let mut run = progress_production();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    let input = reports.as_slice().into();
    let _ = run.advance(input).unwrap();
    let saved = run.save().unwrap();
    assert_eq!(run.composed(), None);
    assert_eq!(
        saved.state,
        canonical::try_to_bytes(run.progress().unwrap()).unwrap()
    );
    let mut fresh = Production::restore(&saved, Content::default(), Rules::default()).unwrap();
    let mut local = run.restore_from(&saved).unwrap();
    let _ = run.advance(input).unwrap();
    for receiver in [&mut fresh, &mut local] {
        assert_eq!(receiver.save().unwrap(), saved);
        let _ = receiver.advance(input).unwrap();
        assert_eq!(receiver, &run);
    }
}

fn repeated_location(progress: &session::progress::Progress) -> canonical::CheckpointBytes {
    use enum_map::EnumMap;
    use session::progress::{DoorId, Inventory, LocationId, MapStatus, Remembered, ZebetiteCount};
    use types::{Area, BossKind, Event, Set, StationId};

    #[derive(serde::Serialize)]
    struct ProgressWithRepeatedLocation<'a> {
        inventory: &'a Inventory,
        events: &'a Set<Event>,
        zebetites: ZebetiteCount,
        defeated: &'a EnumMap<Area, Set<BossKind>>,
        emptied: Vec<LocationId>,
        opened: &'a Remembered<DoorId>,
        maps: &'a EnumMap<Area, MapStatus>,
        stations: &'a EnumMap<Area, std::collections::BTreeSet<StationId>>,
        items_placed: core::num::Wrapping<u16>,
    }

    canonical::try_to_bytes(&ProgressWithRepeatedLocation {
        inventory: &progress.inventory,
        events: &progress.events,
        zebetites: progress.zebetites,
        defeated: &progress.defeated,
        emptied: Vec::from([LocationId(7), LocationId(7)]),
        opened: &progress.opened,
        maps: &progress.maps,
        stations: &progress.stations,
        items_placed: progress.items_placed,
    })
    .unwrap()
}

#[test]
fn a_repeated_location_refuses_restore_without_changing_live_progress() {
    use session::progress::{Progress, Report};

    let mut run = progress_production();
    let reports = [Report::ZebetiteDestroyed];
    let _ = run.advance(reports.as_slice().into()).unwrap();
    let before = run.save().unwrap();
    let progress = run.progress().unwrap();
    let candidate = super::super::SavedProduction {
        state: repeated_location(progress),
        ..before.clone()
    };
    assert_eq!(
        run.restore_from(&candidate),
        Err(super::AdmissionFault::Checkpoint(
            canonical::DecodeError::NonCanonical {
                type_name: std::any::type_name::<Box<Progress>>(),
            }
        ))
    );
    assert_eq!(run.save().unwrap(), before);
    let _ = run.advance(reports.as_slice().into()).unwrap();
    assert_eq!(run.progress().unwrap().zebetites.get(), 2);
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

#[test]
fn progress_view_reflects_stored_state_even_when_audio_alone_runs() {
    use super::fixtures;
    for progress in [None, Some(session::progress::Progress::default())] {
        let content = fixtures::audio_system_content(fixtures::audio_content());
        let run = Production::admit_world(
            State {
                audio: Some(Box::new(fixtures::transport())),
                progress: progress.clone(),
                ..State::default()
            },
            types::set_of([System::Audio]),
            content.clone(),
            Rules::default(),
        )
        .unwrap();
        let saved = run.save().unwrap();
        let fresh = Production::restore(&saved, content, Rules::default()).unwrap();
        let local = run.restore_from(&saved).unwrap();
        for receiver in [&run, &fresh, &local] {
            assert_eq!(receiver.progress(), progress.as_ref());
        }
    }
}

#[test]
fn progress_turn_ownership_survives_commit_and_both_restore_paths() {
    use super::fixtures;
    let mut receiver =
        fixtures::admit_audio(fixtures::transport(), fixtures::audio_content()).unwrap();
    let audio = receiver.clone();
    let run = progress_production();
    let saved = run.save().unwrap();
    receiver.commit(run);
    let fresh = Production::restore(&saved, Content::default(), Rules::default()).unwrap();
    let local = receiver.restore_from(&saved).unwrap();
    for turn in [&receiver, &fresh, &local] {
        assert_eq!(turn.clone().admitted.composed_mut(), None);
        assert_eq!(turn.save().unwrap(), saved);
    }
    receiver.commit(audio.clone());
    assert_eq!(
        receiver.admitted.composed_mut().as_deref(),
        Some(audio.composed().unwrap())
    );
    assert_eq!(receiver, audio);
}

#[test]
fn progress_refuses_whole_world_checkpoints_on_both_restore_paths() {
    let run = progress_production();
    let old = State {
        progress: run.progress().cloned(),
        ..State::default()
    };
    let saved = super::super::SavedProduction {
        state: crate::exact::checkpoint::save_world(&old).unwrap(),
        ..run.save().unwrap()
    };
    let local = run.restore_from(&saved);
    let fresh = Production::restore(&saved, Content::default(), Rules::default());
    assert_eq!(local, fresh);
    assert_eq!(local.ok(), None);
}
