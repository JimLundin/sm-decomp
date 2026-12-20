#![cfg(test)]

use std::borrow::Cow;
use std::collections::VecDeque;

use sound::{
    ActiveMusicChange, DemoPlayback, MusicAdmission, MusicBank, MusicBankError, MusicBankRow,
    MusicChange, MusicCheckpointError, MusicEffectHold, MusicHeard, MusicOfferError,
    MusicOfferResult, MusicPasses, MusicPassesLeft, MusicPlace, MusicQueueSize, MusicRequest,
    MusicRequestCheckpoint, MusicRequestState, MusicSelection, MusicSet, MusicTrack,
    MusicTrackSelection, NoMusicSetLoading, WaitingMusicChange,
};

fn waiting(count: usize) -> VecDeque<WaitingMusicChange> {
    let silence = WaitingMusicChange {
        change: MusicSelection::Silence,
        delay: MusicPasses::MINIMUM,
    };
    VecDeque::from(vec![silence; count])
}

fn refuses(checkpoint: MusicRequestCheckpoint, reason: MusicCheckpointError) {
    let encoded = toml::to_string(&checkpoint).expect("serialize the unchecked input");
    assert_eq!(MusicRequestState::try_from(checkpoint), Err(reason));
    let error = toml::from_str::<MusicRequestState>(&encoded).expect_err("reject the input");
    assert!(error.to_string().contains(&reason.to_string()), "{error}");
}

#[test]
fn construction_and_loading_check_the_total_and_the_active_change() {
    let empty = MusicRequestCheckpoint::from(MusicRequestState::POWER_ON);
    let counting = ActiveMusicChange::Counting {
        change: MusicSelection::Silence,
        remaining: MusicPassesLeft::new(1).unwrap(),
    };
    for checkpoint in [
        MusicRequestCheckpoint {
            waiting: waiting(9),
            ..empty.clone()
        },
        MusicRequestCheckpoint {
            waiting: waiting(8),
            active: Some(counting.clone()),
            ..empty.clone()
        },
        MusicRequestCheckpoint {
            active: Some(counting),
            left_behind: MusicQueueSize::FULL,
            ..empty.clone()
        },
    ] {
        refuses(checkpoint, MusicCheckpointError::Capacity);
    }

    refuses(
        MusicRequestCheckpoint {
            waiting: waiting(8),
            ..empty
        },
        MusicCheckpointError::FullWaitingBeforeService,
    );
    assert!(MusicQueueSize::new(9).is_none());
    assert!(MusicPassesLeft::new(0).is_none());
    assert!(MusicPassesLeft::new(32_769).is_none());
}

#[test]
fn loading_requires_the_current_set() {
    let mut checkpoint = MusicRequestCheckpoint {
        active: Some(ActiveMusicChange::LoadingSet),
        set: Some(MusicSet::TITLE),
        ..MusicRequestState::POWER_ON.into()
    };
    let state = MusicRequestState::try_from(checkpoint.clone()).expect("the set is current");
    let encoded = toml::to_string(&checkpoint).expect("serialize the loading checkpoint");
    assert_eq!(
        toml::from_str::<MusicRequestState>(&encoded).unwrap(),
        state
    );

    let duplicate = encoded.replace(
        "active = \"LoadingSet\"",
        "active = { LoadingSet = \"ceres\" }",
    );
    assert_ne!(duplicate, encoded);
    assert!(toml::from_str::<MusicRequestState>(&duplicate).is_err());

    checkpoint.set = None;
    refuses(checkpoint, MusicCheckpointError::LoadingWithoutCurrentSet);
}

#[test]
fn loading_rejects_incomplete_or_inconsistent_progress() {
    let empty = toml::to_string(&MusicRequestState::POWER_ON).unwrap();
    for active in [
        "{ Counting = { remaining = 1 } }",
        "{ Counting = { change = \"Silence\" } }",
        "{ Counting = { change = \"Silence\", remaining = 0 } }",
        "{ Counting = { change = \"Silence\", remaining = 32769 } }",
        "{ Counting = { change = \"Silence\", remaining = 1, loading = true } }",
        "{ LoadingSet = { Track = { Place = 1 } } }",
    ] {
        assert!(
            toml::from_str::<MusicRequestState>(&format!("active = {active}\n{empty}")).is_err(),
            "{active}",
        );
    }
    let too_many_left_behind = empty.replace("left_behind = 0", "left_behind = 9");
    assert_ne!(too_many_left_behind, empty);
    assert!(toml::from_str::<MusicRequestState>(&too_many_left_behind).is_err());
}

#[test]
fn a_full_load_restores_and_completes_the_same_service_once() {
    let mut music = MusicRequestState::try_from(MusicRequestCheckpoint {
        active: Some(ActiveMusicChange::LoadingSet),
        set: Some(MusicSet::TITLE),
        waiting: waiting(7),
        hold: MusicEffectHold::new(2).unwrap(),
        ..MusicRequestState::POWER_ON.checkpoint().clone()
    })
    .expect("a full queue with one loading set");
    let saved = toml::to_string(&music).expect("serialize the full load");
    let state = music.clone();
    music = toml::from_str(&saved).expect("restore the full load");
    assert_eq!(music, state);
    assert_eq!(music.set_loading(), Some(&MusicSet::TITLE));
    assert_eq!(music.service(), None);
    assert_eq!(music, state);
    assert_eq!(music.complete_set_load(), Ok(()));
    assert_eq!(music.set_loading(), None);
    assert_eq!(music.checkpoint().hold, MusicEffectHold::FULL);
    assert_eq!(music.checkpoint().waiting, waiting(7));
    let completed = music.clone();
    assert_eq!(music.complete_set_load(), Err(NoMusicSetLoading));
    assert_eq!(music, completed);
    assert_eq!(music.service(), None);
    assert_eq!(
        music.checkpoint().active,
        Some(ActiveMusicChange::Counting {
            change: MusicSelection::Silence,
            remaining: MusicPasses::MINIMUM.into(),
        }),
    );
}

#[test]
fn the_bank_checks_named_and_shared_choices_and_accepts_an_unlabelled_place() {
    let unknown = MusicTrack::new(Cow::Borrowed("unknown"));
    let track = MusicTrack::OPENING_THEME;
    let first = MusicPlace::new(1).unwrap();
    let last = MusicPlace::new(u16::MAX).unwrap();
    let row = MusicBankRow::Local {
        set: MusicSet::TITLE,
        place: first,
        track: Some(track.clone()),
    };
    assert_eq!(
        MusicBank::new(Vec::new(), vec![row.clone()]),
        Err(MusicBankError::UnknownSet)
    );
    let shared = MusicTrack::new(Cow::Borrowed("chime"));
    let bank = MusicBank::new(
        vec![MusicSet::TITLE],
        vec![row, MusicBankRow::Shared(shared.clone())],
    )
    .unwrap();
    let offer = MusicRequest::usual(MusicChange::SelectedTrack(MusicTrackSelection::Shared(
        unknown,
    )));
    assert_eq!(bank.prepare(offer), Err(MusicOfferError::UnknownTrack));
    let wrong_shared_kind = MusicChange::SelectedTrack(MusicTrackSelection::Shared(track.clone()));
    assert_eq!(
        bank.prepare(MusicRequest::usual(wrong_shared_kind)),
        Err(MusicOfferError::UnknownTrack)
    );

    let shared_choice = MusicTrackSelection::Shared(shared.clone());
    let offered = MusicRequest::usual(MusicChange::SelectedTrack(shared_choice.clone()));
    assert_eq!(
        bank.prepare(offered).unwrap().selection(),
        &MusicSelection::Track(shared_choice.clone())
    );
    assert_eq!(bank.track_label(None, &shared_choice), Some(&shared));

    let named = bank
        .prepare(MusicRequest::usual(MusicChange::Track(track.clone())))
        .unwrap();
    assert_eq!(
        named.selection(),
        &MusicSelection::Track(MusicTrackSelection::Place(first))
    );
    assert_eq!(
        bank.track_label(Some(&MusicSet::TITLE), &MusicTrackSelection::Place(first)),
        Some(&track)
    );
    let choice = MusicTrackSelection::Place(last);
    let direct = bank
        .prepare(MusicRequest::usual(MusicChange::SelectedTrack(
            choice.clone(),
        )))
        .unwrap();
    assert_eq!(direct.selection(), &MusicSelection::Track(choice.clone()));
    assert_eq!(bank.track_label(Some(&MusicSet::TITLE), &choice), None);
}

#[test]
fn a_bank_checks_current_active_and_waiting_selections_at_admission_and_restore() {
    let bank = MusicBank::new(vec![MusicSet::TITLE], Vec::new()).unwrap();
    let local = MusicTrackSelection::Place(MusicPlace::new(u16::MAX).unwrap());
    let foreign = MusicTrackSelection::Shared(MusicTrack::new(Cow::Borrowed("foreign")));
    let counting = |change| {
        Some(ActiveMusicChange::Counting {
            change,
            remaining: MusicPasses::MINIMUM.into(),
        })
    };
    let queued = |change| {
        VecDeque::from([WaitingMusicChange {
            change,
            delay: MusicPasses::MINIMUM,
        }])
    };
    let valid = MusicRequestCheckpoint {
        set: Some(MusicSet::TITLE),
        track: MusicHeard::Track(local.clone()),
        active: counting(MusicSelection::Track(local.clone())),
        waiting: queued(MusicSelection::Track(local)),
        ..MusicRequestState::POWER_ON.into()
    };
    let check = |checkpoint, expected| {
        let state = MusicRequestState::try_from(checkpoint).expect("valid queue structure");
        assert_eq!(bank.validate_state(&state), expected);
        let saved = toml::to_string(&state).expect("save the state");
        let restored = toml::from_str(&saved).expect("restore the queue structure");
        assert_eq!(bank.validate_state(&restored), expected);
    };
    check(valid.clone(), Ok(()));
    for (checkpoint, expected) in [
        (
            MusicRequestCheckpoint {
                set: Some(MusicSet::CERES),
                ..valid.clone()
            },
            MusicOfferError::UnknownSet,
        ),
        (
            MusicRequestCheckpoint {
                track: MusicHeard::Track(foreign.clone()),
                ..valid.clone()
            },
            MusicOfferError::UnknownTrack,
        ),
        (
            MusicRequestCheckpoint {
                active: counting(MusicSelection::Set(MusicSet::CERES)),
                ..valid.clone()
            },
            MusicOfferError::UnknownSet,
        ),
        (
            MusicRequestCheckpoint {
                active: counting(MusicSelection::Track(foreign.clone())),
                ..valid.clone()
            },
            MusicOfferError::UnknownTrack,
        ),
        (
            MusicRequestCheckpoint {
                waiting: queued(MusicSelection::Set(MusicSet::CERES)),
                ..valid.clone()
            },
            MusicOfferError::UnknownSet,
        ),
        (
            MusicRequestCheckpoint {
                waiting: queued(MusicSelection::Track(foreign)),
                ..valid
            },
            MusicOfferError::UnknownTrack,
        ),
    ] {
        check(checkpoint, Err(expected));
    }
}

#[test]
fn a_pair_admits_each_request_at_its_own_queue_position() {
    let track = MusicTrack::OPENING_THEME;
    let [set, track_offer] = MusicRequest::set_then_track(
        MusicSet::TITLE,
        track.clone(),
        MusicPasses::of::<14>(),
        MusicAdmission::KeepAtSeven,
    );
    let bank = MusicBank::new(
        vec![MusicSet::TITLE],
        vec![MusicBankRow::Local {
            set: MusicSet::TITLE,
            place: MusicPlace::new(1).unwrap(),
            track: Some(track),
        }],
    )
    .unwrap();
    let mut music = MusicRequestState::try_from(MusicRequestCheckpoint {
        waiting: waiting(7),
        ..MusicRequestState::POWER_ON.checkpoint().clone()
    })
    .unwrap();
    let outcomes = [set, track_offer]
        .map(|request| music.offer(bank.prepare(request).unwrap(), DemoPlayback::Inactive));
    assert_eq!(
        outcomes,
        [MusicOfferResult::Dropped, MusicOfferResult::Joined]
    );
    assert!(music.checkpoint().waiting.is_empty());
    assert_eq!(music.checkpoint().left_behind, MusicQueueSize::FULL);
}
