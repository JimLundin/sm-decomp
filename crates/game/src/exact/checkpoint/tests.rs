use std::fmt::Debug;
use std::num::Wrapping;

use serde::Serialize;
use serde::de::DeserializeOwned;

fn round_trips<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let bytes = canonical::to_bytes(value);
    assert_eq!(canonical::from_bytes::<T>(&bytes).as_ref(), Ok(value));
}

fn view() -> types::Pair<types::Px> {
    types::Pair {
        x: Wrapping(0x80),
        y: Wrapping(0x48),
    }
}

#[test]
fn held_clean_states_round_trip() {
    round_trips(&sound::Offer {
        cue: sound::CueId::Beam,
        allowance: sound::QueueAllowance::Three,
        permission: sound::OfferPermission::Enabled,
    });
    round_trips(&flow::modes::Mode::Station);

    let mut clock = session::play_time::Clock::restore(session::play_time::PlayTime {
        hours: session::play_time::PlayHours::ZERO,
        minutes: session::play_time::PlayMinutes::MAX,
        seconds: session::play_time::PlaySeconds::MAX,
        frames: session::play_time::PlayFrames::MAX,
    });
    clock.advance(session::play_time::QualifiedOpportunity);
    round_trips(&clock);

    round_trips(&save_files::SaveCut::CeresEscape {
        area: types::Area::Ceres,
        station: types::StationId(1),
    });
    round_trips(&save_files::WriteStage::ChecksWritten);
    round_trips(&save_files::ChoiceStage::ChoiceLoaded);

    round_trips(&scenes::arrival::Start {
        place: view(),
        view: view(),
        station: types::StationId(0),
        own: render::RowColours([render::Colour::new(0x0123).unwrap(); 16]),
    });

    round_trips(&scenes::intro::RoomTurnAwaited::restore(
        scenes::intro::state::RoomTurnCheckpoint {
            hide: scenes::intro::state::FightHide::Asked,
        },
    ));
    round_trips(&scenes::intro::FightReply::ReadyToReturn);
    round_trips(&scenes::intro::DiscoveryReply::ReadyForPageThree);
    round_trips(&scenes::intro::Language::Japanese);

    round_trips(&scenes::playback::Handoff::Release);
    round_trips(&scenes::playback::SceneStart::Discovery);
    round_trips(&(
        scenes::playback::WholeX(178),
        scenes::playback::CrossfadeCount(3),
    ));

    for phase in [
        rooms::doors::Phase::Arriving {
            placed: rooms::doors::ArrivalPlacement::Placed,
            n: rooms::doors::WorkFrames::new(1).unwrap(),
        },
        rooms::doors::Phase::Landing(rooms::doors::WorkFrames::new(1).unwrap()),
        rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14)),
    ] {
        round_trips(&rooms::doors::Doors::Passing(rooms::doors::Passage {
            phase,
            door: rooms::doors::Door {
                doorway: types::DoorwayId(2),
                items_dark: rooms::doors::ItemVisibility::Dark,
            },
            arrival: Some(rooms::doors::Arrival {
                way: types::Heading::Left,
                view: view(),
                speed: None,
                spawn: None,
                escape_route: rooms::doors::EscapeRoute::Elsewhere,
            }),
            slide_frames: 4,
            contents: if phase == rooms::doors::Phase::CONTENTS_WORK {
                rooms::doors::ContentsProgress::RoomSet
            } else {
                rooms::doors::ContentsProgress::Population
            },
            pending_music: if phase == rooms::doors::Phase::CONTENTS_WORK {
                vec![sound::MusicRequest {
                    change: sound::MusicChange::Silence,
                    delay: sound::MusicDelay::Usual,
                }]
            } else {
                Vec::new()
            },
        }));
    }
    round_trips(&rooms::doors::Doors::Play);
}

#[test]
fn work_frames_past_the_last_frame_are_refused() {
    let past_the_slide =
        canonical::to_bytes(&u8::try_from(rooms::doors::LAST_BEFORE_THE_SLIDE + 1).unwrap());
    assert!(
        canonical::from_bytes::<rooms::doors::WorkFrames<{ rooms::doors::LAST_BEFORE_THE_SLIDE }>>(
            &past_the_slide
        )
        .is_err()
    );
}

#[test]
fn departure_choices_keep_their_boolean_checkpoint_encoding() {
    use super::StoredSubtitles;
    use rooms::landing_load::MapAvailability;
    use scenes::zebes::content::SubtitleChoice;

    for (legacy, subtitles, map) in [
        (
            false,
            SubtitleChoice::EnglishOnly,
            MapAvailability::Unmapped,
        ),
        (true, SubtitleChoice::WithJapanese, MapAvailability::Mapped),
    ] {
        let bytes = canonical::to_bytes(&legacy);
        let subtitles = StoredSubtitles(subtitles);
        assert_eq!(canonical::to_bytes(&subtitles), bytes);
        assert_eq!(
            canonical::from_bytes::<StoredSubtitles>(&bytes),
            Ok(subtitles)
        );
        assert_eq!(canonical::to_bytes(&map), bytes);
        assert_eq!(canonical::from_bytes::<MapAvailability>(&bytes), Ok(map));
    }
}

#[test]
fn live_escape_refuses_the_observed_phase_tags_before_reading_their_payload() {
    use crate::production::AdmissionFault;
    use canonical::DecodeError;

    for tag in [0, 1] {
        assert_eq!(
            super::restore_live_escape(&[tag]),
            Err(AdmissionFault::Checkpoint(DecodeError::UnexpectedEnd))
        );
    }
    for tag in [2, 3, 4] {
        assert_eq!(
            super::restore_live_escape(&[tag]),
            Err(AdmissionFault::Checkpoint(DecodeError::UnknownVariant {
                type_name: "State",
                tag,
            }))
        );
    }
}

#[test]
fn departure_entry_door_keeps_the_prior_checkpoint_tags() {
    use flow::modes::DepartureState;
    use types::DoorwayId;

    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct Saved(#[serde(with = "super::departure")] DepartureState);

    let door = DoorwayId(0x1234);
    for (state, bytes) in [
        (
            DepartureState::dispatched(Some(door)),
            &[0, 0, 0, 0, 0x34, 0x12][..],
        ),
        (DepartureState::dispatched(None), &[0, 0, 0, 1][..]),
    ] {
        assert_eq!(canonical::to_bytes(&Saved(state)), bytes);
        assert_eq!(canonical::from_bytes::<Saved>(bytes), Ok(Saved(state)));
    }
}
