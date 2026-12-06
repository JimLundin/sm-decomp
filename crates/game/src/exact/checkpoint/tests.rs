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

    round_trips(&screens_arrival::Start {
        place: view(),
        view: view(),
        station: types::StationId(0),
        own: types::RowColours([types::Colour::new(0x0123).unwrap(); 16]),
    });

    round_trips(&screens_intro::RoomTurnAwaited::restore(
        screens_intro::intro::RoomTurnCheckpoint {
            hide: screens_intro::intro::FightHide::Asked,
        },
    ));
    round_trips(&screens_intro::FightReply::ReadyToReturn);
    round_trips(&screens_intro::DiscoveryReply::ReadyForPageThree);
    round_trips(&screens_intro::TrackReply::NoneWaits);
    round_trips(&screens_intro::Language::Japanese);

    round_trips(&screens_playback::Handoff::Release);
    round_trips(&screens_playback::SceneStart::Discovery);
    round_trips(&(
        screens_playback::WholeX(178),
        screens_playback::CrossfadeCount(3),
    ));

    for phase in [
        world_doors::Phase::Arriving {
            placed: true,
            fetching: world_doors::Fetching::Tiles,
        },
        world_doors::Phase::Landing(world_doors::WorkFrames::new(1).unwrap()),
        world_doors::Phase::Brightening(world_doors::FadeTime(14)),
    ] {
        round_trips(&world_doors::Doors::Passing(world_doors::Passage {
            phase,
            door: world_doors::Door {
                doorway: types::DoorwayId(2),
                items_dark: true,
            },
            arrival: Some(world_doors::Arrival {
                way: types::Heading::Left,
                view: view(),
                speed: None,
                spawn: None,
            }),
            slide_frames: 4,
        }));
    }
    round_trips(&world_doors::Doors::Play);
}

#[test]
fn work_frames_past_the_last_frame_are_refused() {
    let past_the_slide = canonical::to_bytes(&(world_doors::LAST_BEFORE_THE_SLIDE + 1));
    assert!(
        canonical::from_bytes::<world_doors::WorkFrames<{ world_doors::LAST_BEFORE_THE_SLIDE }>>(
            &past_the_slide
        )
        .is_err()
    );
}
