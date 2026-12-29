use std::fmt::Debug;
use std::num::Wrapping;

use serde::Serialize;
use serde::de::DeserializeOwned;

fn round_trips<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let bytes = canonical::try_to_bytes(value).unwrap();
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
    round_trips(&sound::EffectOffer::usual(sound::CueId::Beam));
    round_trips(&sound::SenderCheckpoint::new(sound::OfferCurrent::ENABLED));
    round_trips(&flow::modes::Mode::Station);

    let mut clock = session::play_time::Clock::restore(session::play_time::PlayTime {
        hours: session::play_time::PlayHours::ZERO,
        minutes: session::play_time::PlayMinutes::MAX,
        seconds: session::play_time::PlaySeconds::MAX,
        frames: session::play_time::PlayFrames::MAX,
    });
    let _ = clock.advance(session::play_time::QualifiedOpportunity);
    round_trips(&clock);

    round_trips(&save_files::SaveCut::CeresEscape {
        area: types::Area::Ceres,
        station: types::StationId(1),
    });
    round_trips(&save_files::WriteStage::ChecksWritten);
    round_trips(&save_files::ChoiceStage::ChoiceLoaded);
}

#[test]
fn arrival_state_round_trips() {
    let own = render::Colour::new(0x0123).unwrap();
    round_trips(&scenes::arrival::Start {
        place: view(),
        view: view(),
        station: types::StationId(0),
        own: render::RowColours([
            own, own, own, own, own, own, own, own, own, own, own, own, own, own, own, own,
        ]),
    });
}

#[test]
fn intro_states_round_trip() {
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
    round_trips(&scenes::playback::WholeX(178));
    round_trips(&scenes::playback::CrossfadeCount(3));
}

#[test]
fn door_phases_round_trip() {
    for phase in [
        rooms::doors::Phase::Arriving {
            placed: rooms::doors::ArrivalPlacement::Placed,
            n: rooms::doors::WorkFrames::new(1).unwrap(),
        },
        rooms::doors::Phase::Landing(rooms::doors::WorkFrames::new(1).unwrap()),
        rooms::doors::Phase::Brightening(rooms::doors::FadeTime(14)),
    ] {
        round_trips(&rooms::doors::Doors::Passing(passage(phase)));
    }
    round_trips(&rooms::doors::Doors::Play);
}

fn passage(phase: rooms::doors::Phase) -> rooms::doors::Passage {
    rooms::doors::Passage {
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
        pending_draws: if phase == rooms::doors::Phase::CONTENTS_WORK {
            11
        } else {
            0
        },
        pending_music: if phase == rooms::doors::Phase::CONTENTS_WORK {
            Vec::from([sound::MusicRequest::stop()])
        } else {
            Vec::new()
        },
    }
}

#[test]
fn work_frames_past_the_last_frame_are_refused() {
    let past_the_slide =
        canonical::try_to_bytes(&u8::try_from(rooms::doors::LAST_BEFORE_THE_SLIDE + 1).unwrap())
            .unwrap();
    assert_eq!(
        canonical::from_bytes::<rooms::doors::WorkFrames<{ rooms::doors::LAST_BEFORE_THE_SLIDE }>>(
            &past_the_slide
        )
        .err(),
        Some(canonical::DecodeError::Refused)
    );
}

#[test]
fn departure_choices_round_trip() {
    use rooms::landing_load::MapAvailability;
    use scenes::zebes::content::SubtitleChoice;

    for (subtitles, map) in [
        (SubtitleChoice::EnglishOnly, MapAvailability::Unmapped),
        (SubtitleChoice::WithJapanese, MapAvailability::Mapped),
    ] {
        round_trips(&subtitles);
        round_trips(&map);
    }
}

#[test]
fn departure_checkpoint_round_trips_with_and_without_an_entry_door() {
    use flow::modes::DepartureState;
    use types::DoorwayId;

    #[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    struct Saved(#[serde(with = "super::departure")] DepartureState);

    for door in [Some(DoorwayId(0x1234)), None] {
        round_trips(&Saved(DepartureState::dispatched(door)));
    }
}
