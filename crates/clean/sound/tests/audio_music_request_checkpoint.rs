#![cfg(test)]

use std::borrow::Cow;
use std::collections::VecDeque;

use sound::{
    ActiveMusicChange, DemoPlayback, MusicAdmission, MusicBank, MusicBankError, MusicBankRow,
    MusicChange, MusicCheckpointError, MusicEffectHold, MusicHeard, MusicOfferError,
    MusicOfferResult, MusicPasses, MusicPassesLeft, MusicPlace, MusicQueueSize, MusicRequest,
    MusicRequestCheckpoint, MusicRequestState, MusicSelection, MusicSet, MusicTrack,
    MusicTrackSelection, SetLoadError, WaitingMusicChange,
};

fn waiting(count: usize) -> VecDeque<WaitingMusicChange<MusicSelection>> {
    let silence = WaitingMusicChange {
        change: MusicSelection::Silence,
        delay: MusicPasses::MINIMUM,
    };
    std::iter::repeat_n(silence, count).collect()
}

fn title_bank() -> MusicBank {
    MusicBank::new(Vec::from([MusicSet::TITLE]), Vec::new()).unwrap()
}

fn refuses(checkpoint: MusicRequestCheckpoint, reason: MusicCheckpointError) {
    let encoded = toml::to_string(&checkpoint).expect("serialize the unchecked input");
    let decoded = toml::from_str(&encoded).expect("decode the checkpoint");
    let bank = title_bank();
    assert_eq!(bank.restore(checkpoint), Err(reason));
    assert_eq!(bank.restore(decoded), Err(reason));
}

#[test]
fn construction_and_loading_check_the_total_and_the_active_change() {
    let counting = ActiveMusicChange::Counting {
        change: MusicSelection::Silence,
        remaining: MusicPassesLeft::new(1).unwrap(),
    };
    for checkpoint in [
        MusicRequestCheckpoint {
            waiting: waiting(9),
            ..MusicRequestState::POWER_ON.checkpoint()
        },
        MusicRequestCheckpoint {
            waiting: waiting(8),
            active: Some(counting.clone()),
            ..MusicRequestState::POWER_ON.checkpoint()
        },
        MusicRequestCheckpoint {
            active: Some(counting),
            left_behind: MusicQueueSize::FULL,
            ..MusicRequestState::POWER_ON.checkpoint()
        },
    ] {
        refuses(checkpoint, MusicCheckpointError::Capacity);
    }

    refuses(
        MusicRequestCheckpoint {
            waiting: waiting(8),
            ..MusicRequestState::POWER_ON.checkpoint()
        },
        MusicCheckpointError::FullBeforeService,
    );
    assert_eq!(MusicQueueSize::new(9), None);
    assert_eq!(MusicPassesLeft::new(0), None);
    assert_eq!(MusicPassesLeft::new(32_769), None);
}

#[test]
fn loading_requires_the_current_set() {
    let checkpoint = MusicRequestCheckpoint {
        active: Some(ActiveMusicChange::LoadingSet),
        set: Some(MusicSet::TITLE),
        ..MusicRequestState::POWER_ON.into()
    };
    let bank = title_bank();
    let encoded = toml::to_string(&checkpoint).expect("serialize the loading checkpoint");
    let state = bank.restore(checkpoint).expect("the set is current");
    assert_eq!(
        bank.restore(toml::from_str(&encoded).unwrap()).unwrap(),
        state
    );

    let duplicate = encoded.replace(
        "active = \"LoadingSet\"",
        "active = { LoadingSet = \"ceres\" }",
    );
    assert_ne!(duplicate, encoded);
    assert_eq!(
        toml::from_str::<MusicRequestCheckpoint>(&duplicate)
            .ok()
            .map(|saved| saved.active),
        None
    );

    let without_set = MusicRequestCheckpoint {
        set: None,
        ..state.checkpoint()
    };
    refuses(without_set, MusicCheckpointError::LoadingWithoutSet);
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
        assert_eq!(
            toml::from_str::<MusicRequestCheckpoint>(&format!("active = {active}\n{empty}"))
                .ok()
                .map(|saved| saved.active),
            None,
            "{active}",
        );
    }
    let excess_queue = empty.replace("left_behind = 0", "left_behind = 9");
    assert_ne!(excess_queue, empty);
    assert_eq!(
        toml::from_str::<MusicRequestCheckpoint>(&excess_queue)
            .ok()
            .map(|saved| saved.left_behind),
        None
    );
}

#[test]
fn a_full_load_restores_and_completes_the_same_service_once() {
    let bank = title_bank();
    let state = bank
        .restore(MusicRequestCheckpoint {
            active: Some(ActiveMusicChange::LoadingSet),
            set: Some(MusicSet::TITLE),
            waiting: waiting(7),
            hold: MusicEffectHold::new(2).unwrap(),
            ..MusicRequestState::POWER_ON.checkpoint()
        })
        .expect("a full queue with one loading set");
    let saved = toml::to_string(&state).expect("serialize the full load");
    let mut music = bank
        .restore(toml::from_str(&saved).unwrap())
        .expect("restore the full load");
    assert_eq!(music, state);
    assert_eq!(music.set_loading(), Some(&MusicSet::TITLE));
    assert_eq!(music.service(), None);
    assert_eq!(music, state);
    assert_eq!(music.complete_set_load(), Ok(()));
    assert_eq!(music.set_loading(), None);
    assert_eq!(music.checkpoint().hold, MusicEffectHold::FULL);
    assert_eq!(music.checkpoint().waiting, waiting(7));
    let completed = music.checkpoint();
    assert_eq!(music.complete_set_load(), Err(SetLoadError::NotLoading));
    assert_eq!(music.checkpoint(), completed);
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
        MusicBank::from_arrays([], [row.clone()]),
        Err(MusicBankError::UnknownSet)
    );
    let shared = MusicTrack::new(Cow::Borrowed("chime"));
    let bank = MusicBank::from_arrays(
        [MusicSet::TITLE],
        [row, MusicBankRow::Shared(shared.clone())],
    )
    .unwrap();
    check_shared_choices(&bank, unknown, &track, &shared);
    check_place_choices(&bank, &track, first, last);
}

fn check_shared_choices(
    bank: &MusicBank,
    unknown: MusicTrack,
    track: &MusicTrack,
    shared: &MusicTrack,
) {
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
        MusicSelection::Track(shared_choice.clone())
    );
    assert_eq!(bank.track_label(None, &shared_choice), Some(shared));
}

fn check_place_choices(bank: &MusicBank, track: &MusicTrack, first: MusicPlace, last: MusicPlace) {
    let named = bank
        .prepare(MusicRequest::usual(MusicChange::Track(track.clone())))
        .unwrap();
    assert_eq!(
        named.selection(),
        MusicSelection::Track(MusicTrackSelection::Place(first))
    );
    assert_eq!(
        bank.track_label(Some(&MusicSet::TITLE), &MusicTrackSelection::Place(first)),
        Some(track)
    );
    let choice = MusicTrackSelection::Place(last);
    let direct = bank
        .prepare(MusicRequest::usual(MusicChange::SelectedTrack(
            choice.clone(),
        )))
        .unwrap();
    assert_eq!(direct.selection(), MusicSelection::Track(choice.clone()));
    assert_eq!(bank.track_label(Some(&MusicSet::TITLE), &choice), None);
}

struct RejectedRows {
    rows: [MusicBankRow; 2],
    error: MusicBankError,
}

fn repeated_declarations() -> [RejectedRows; 5] {
    let place = MusicPlace::new(1).unwrap();
    let shared = MusicBankRow::Shared(MusicTrack::OPENING_THEME);
    let local = |set, track| MusicBankRow::Local { set, place, track };
    [
        RejectedRows {
            rows: [shared.clone(), shared.clone()],
            error: MusicBankError::DuplicateTrackName,
        },
        RejectedRows {
            rows: [local(MusicSet::TITLE, None), local(MusicSet::TITLE, None)],
            error: MusicBankError::DuplicatePlace,
        },
        RejectedRows {
            rows: [
                local(MusicSet::TITLE, Some(MusicTrack::TITLE_THEME)),
                local(MusicSet::TITLE, Some(MusicTrack::TITLE_THEME)),
            ],
            error: MusicBankError::DuplicatePlace,
        },
        RejectedRows {
            rows: [
                local(MusicSet::TITLE, Some(MusicTrack::TITLE_THEME)),
                local(MusicSet::CERES, Some(MusicTrack::TITLE_THEME)),
            ],
            error: MusicBankError::DuplicateTrackName,
        },
        RejectedRows {
            rows: [
                shared,
                local(MusicSet::TITLE, Some(MusicTrack::OPENING_THEME)),
            ],
            error: MusicBankError::ConflictingTrackName,
        },
    ]
}

#[test]
fn the_bank_rejects_repeated_declarations() {
    let sets = [MusicSet::TITLE, MusicSet::CERES];
    let place = MusicPlace::new(1).unwrap();
    let local = |set, track| MusicBankRow::Local { set, place, track };

    assert_eq!(
        MusicBank::new(Vec::from([MusicSet::TITLE, MusicSet::TITLE]), Vec::new()),
        Err(MusicBankError::DuplicateSet),
    );
    for RejectedRows { rows, error } in repeated_declarations() {
        assert_eq!(MusicBank::from_arrays(sets.clone(), rows), Err(error));
    }
    assert_eq!(
        MusicBank::from_arrays(
            sets,
            [local(MusicSet::TITLE, None), local(MusicSet::CERES, None)],
        )
        .err(),
        None
    );
}

fn local_track_bank(name: &MusicTrack) -> MusicBank {
    MusicBank::from_arrays(
        [MusicSet::TITLE],
        [MusicBankRow::Local {
            set: MusicSet::TITLE,
            place: MusicPlace::new(1).unwrap(),
            track: Some(name.clone()),
        }],
    )
    .unwrap()
}

struct SelectionBanks {
    sender: MusicBank,
    receiver: MusicBank,
    misclassified: MusicBank,
}

impl SelectionBanks {
    fn check(&self, checkpoint: MusicRequestCheckpoint, expected: Result<(), MusicOfferError>) {
        let Self {
            sender,
            receiver,
            misclassified,
        } = self;
        let state = sender
            .restore(checkpoint)
            .expect("valid in the sending bank");
        let saved = toml::to_string(&state).expect("save the state");
        let restored: MusicRequestCheckpoint = toml::from_str(&saved).expect("decode names");
        assert_eq!(restored, state.checkpoint());
        assert_eq!(sender.validate_state(&state), Ok(()));
        assert_eq!(receiver.validate_state(&state), expected);
        assert_eq!(misclassified.validate_state(&state), expected);
        let failure = expected.map_err(MusicCheckpointError::Selection);
        assert_eq!(receiver.restore(state.checkpoint()).map(|_| ()), failure);
        assert_eq!(
            misclassified.restore(state.checkpoint()).map(|_| ()),
            failure
        );
        assert_eq!(sender.restore(restored), Ok(state));
    }
}

fn counting(change: MusicSelection) -> ActiveMusicChange<MusicSelection> {
    ActiveMusicChange::Counting {
        change,
        remaining: MusicPasses::MINIMUM.into(),
    }
}

fn queued(change: MusicSelection) -> VecDeque<WaitingMusicChange<MusicSelection>> {
    VecDeque::from([WaitingMusicChange {
        change,
        delay: MusicPasses::MINIMUM,
    }])
}

struct RejectedCheckpoint {
    checkpoint: MusicRequestCheckpoint,
    error: MusicOfferError,
}

fn valid_checkpoint(local: &MusicTrackSelection) -> MusicRequestCheckpoint {
    MusicRequestCheckpoint {
        set: Some(MusicSet::TITLE),
        track: MusicHeard::Track(local.clone()),
        active: Some(counting(MusicSelection::Track(local.clone()))),
        waiting: queued(MusicSelection::Track(local.clone())),
        ..MusicRequestState::POWER_ON.into()
    }
}

fn foreign_current(
    local: &MusicTrackSelection,
    foreign: &MusicTrackSelection,
) -> [RejectedCheckpoint; 2] {
    [
        RejectedCheckpoint {
            checkpoint: MusicRequestCheckpoint {
                set: Some(MusicSet::CERES),
                ..valid_checkpoint(local)
            },
            error: MusicOfferError::UnknownSet,
        },
        RejectedCheckpoint {
            checkpoint: MusicRequestCheckpoint {
                track: MusicHeard::Track(foreign.clone()),
                ..valid_checkpoint(local)
            },
            error: MusicOfferError::UnknownTrack,
        },
    ]
}

fn foreign_changes(
    local: &MusicTrackSelection,
    foreign: &MusicTrackSelection,
) -> [RejectedCheckpoint; 4] {
    [
        RejectedCheckpoint {
            checkpoint: MusicRequestCheckpoint {
                active: Some(counting(MusicSelection::Set(MusicSet::CERES))),
                ..valid_checkpoint(local)
            },
            error: MusicOfferError::UnknownSet,
        },
        RejectedCheckpoint {
            checkpoint: MusicRequestCheckpoint {
                active: Some(counting(MusicSelection::Track(foreign.clone()))),
                ..valid_checkpoint(local)
            },
            error: MusicOfferError::UnknownTrack,
        },
        RejectedCheckpoint {
            checkpoint: MusicRequestCheckpoint {
                waiting: queued(MusicSelection::Set(MusicSet::CERES)),
                ..valid_checkpoint(local)
            },
            error: MusicOfferError::UnknownSet,
        },
        RejectedCheckpoint {
            checkpoint: MusicRequestCheckpoint {
                waiting: queued(MusicSelection::Track(foreign.clone())),
                ..valid_checkpoint(local)
            },
            error: MusicOfferError::UnknownTrack,
        },
    ]
}

#[test]
fn a_bank_checks_current_active_and_waiting_selections_at_admission_and_restore() {
    let name = MusicTrack::new(Cow::Borrowed("foreign"));
    let banks = SelectionBanks {
        sender: MusicBank::from_arrays(
            [MusicSet::TITLE, MusicSet::CERES],
            [MusicBankRow::Shared(name.clone())],
        )
        .unwrap(),
        receiver: title_bank(),
        misclassified: local_track_bank(&name),
    };
    assert_ne!(banks.sender.resolve_shared_track(&name), None);
    assert_eq!(banks.misclassified.resolve_shared_track(&name), None);
    assert_eq!(banks.receiver.resolve_set(&MusicSet::CERES), None);

    let local = MusicTrackSelection::Place(MusicPlace::new(u16::MAX).unwrap());
    let foreign = MusicTrackSelection::Shared(name);
    banks.check(valid_checkpoint(&local), Ok(()));
    for RejectedCheckpoint { checkpoint, error } in foreign_current(&local, &foreign)
        .into_iter()
        .chain(foreign_changes(&local, &foreign))
    {
        banks.check(checkpoint, Err(error));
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
    let bank = MusicBank::from_arrays(
        [MusicSet::TITLE],
        [MusicBankRow::Local {
            set: MusicSet::TITLE,
            place: MusicPlace::new(1).unwrap(),
            track: Some(track),
        }],
    )
    .unwrap();
    let mut music = bank
        .restore(MusicRequestCheckpoint {
            waiting: waiting(7),
            ..MusicRequestState::POWER_ON.checkpoint()
        })
        .unwrap();
    let outcomes = [set, track_offer].map(|request| offered(&bank, &mut music, request));
    assert_eq!(
        outcomes,
        [MusicOfferResult::Dropped, MusicOfferResult::Joined]
    );
    assert_eq!(music.checkpoint().waiting.len(), 0);
    assert_eq!(music.checkpoint().left_behind, MusicQueueSize::FULL);
}

fn offered(
    bank: &MusicBank,
    music: &mut MusicRequestState,
    request: MusicRequest,
) -> MusicOfferResult {
    bank.offer(music, request, DemoPlayback::Inactive).unwrap()
}
