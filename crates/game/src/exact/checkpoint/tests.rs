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
    round_trips(&audio_transport::Offer {
        cue: audio_transport::CueId::Beam,
        allowance: audio_transport::QueueAllowance::Three,
        permission: audio_transport::OfferPermission::Enabled,
    });
    round_trips(&game_mode::ModeKind::Station);

    let mut clock = game_time::Clock::restore(game_time::PlayTime {
        hours: game_time::PlayHours::ZERO,
        minutes: game_time::PlayMinutes::MAX,
        seconds: game_time::PlaySeconds::MAX,
        frames: game_time::PlayFrames::MAX,
    });
    clock.advance(game_time::QualifiedOpportunity);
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
        own: types::RowColours([types::Colour::new(0x0123).unwrap(); 16]),
    });

    round_trips(&scenes::intro::RoomTurnAwaited::restore(
        scenes::intro::state::RoomTurnCheckpoint {
            hide: scenes::intro::state::FightHide::Asked,
        },
    ));
    round_trips(&scenes::intro::FightReply::ReadyToReturn);
    round_trips(&scenes::intro::DiscoveryReply::ReadyForPageThree);
    round_trips(&scenes::intro::TrackReply::NoneWaits);
    round_trips(&scenes::intro::Language::Japanese);

    round_trips(&scenes::playback::Handoff::Release);
    round_trips(&scenes::playback::SceneStart::Discovery);
    round_trips(&(
        scenes::playback::WholeX(178),
        scenes::playback::CrossfadeCount(3),
    ));

    for phase in [
        rooms::doors::Phase::Arriving {
            placed: true,
            fetching: rooms::doors::Fetching::Tiles,
        },
        rooms::doors::Phase::Landing(rooms::doors::WorkFrames::new(1).unwrap()),
        rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14)),
    ] {
        round_trips(&rooms::doors::Doors::Passing(rooms::doors::Passage {
            phase,
            door: rooms::doors::Door {
                doorway: types::DoorwayId(2),
                items_dark: true,
            },
            arrival: Some(rooms::doors::Arrival {
                way: types::Heading::Left,
                view: view(),
                speed: None,
                spawn: None,
            }),
            slide_frames: 4,
        }));
    }
    round_trips(&rooms::doors::Doors::Play);
}

#[test]
fn work_frames_past_the_last_frame_are_refused() {
    let past_the_slide = canonical::to_bytes(&(rooms::doors::LAST_BEFORE_THE_SLIDE + 1));
    assert!(
        canonical::from_bytes::<rooms::doors::WorkFrames<{ rooms::doors::LAST_BEFORE_THE_SLIDE }>>(
            &past_the_slide
        )
        .is_err()
    );
}
