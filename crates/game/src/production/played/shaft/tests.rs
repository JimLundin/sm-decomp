use crate::production::played::Fault;
use crate::production::played::tests::{content, play, play_with, state};
use crate::production::tests::fixtures;
use actors::population::stage::Stage;
use actors::shaft::pad::PadAndCover;
use core::num::Wrapping;
use rooms::doors::{Doors, FadeTime, Passage};
use types::{Pair, Parts};

fn on_the_pad(wait: u16) -> PadAndCover {
    let her = fixtures::samus().position;
    let mut placed = PadAndCover::arrival(
        Pair {
            x: her.x.pixel(),
            y: her.y.pixel(),
        },
        &actors::population::rules::Rules::default(),
    )
    .pad_and_cover;
    if let Some(pad) = placed.pad.as_mut() {
        pad.wait = actors::shaft::pad::wait::PadWait::new(wait).unwrap();
    }
    placed
}

#[test]
fn while_the_pad_holds_her_her_moves_and_animation_dont_run_and_it_sets_her_height() {
    let mut held = state(Vec::new());
    held.station.pad_and_cover = on_the_pad(1);
    held.samus.movement.position.y = types::fixed(Wrapping(71), 0);
    let before = held.clone();
    let outputs = play(&mut held, types::button::RIGHT, Stage::Calm).unwrap();
    assert_eq!(outputs.movement, None);
    assert_eq!(
        held.samus.movement.position.x,
        before.samus.movement.position.x
    );
    assert_eq!(
        held.samus.movement.position.y,
        types::fixed(Wrapping(72), 0)
    );
    assert_eq!(held.samus.appearance, before.samus.appearance);
    assert!(
        held.station.pad_and_cover.holds_her(),
        "she reaches the floor held"
    );
    play(&mut held, types::button::RIGHT, Stage::Calm).unwrap();
    assert!(!held.station.pad_and_cover.holds_her());
    assert_eq!(
        held.samus.movement.position.x,
        before.samus.movement.position.x
    );
    play(&mut held, types::button::RIGHT, Stage::Calm).unwrap();
    assert!(held.samus.movement.position.x.0 > before.samus.movement.position.x.0);
}

#[test]
fn restoring_the_escape_requires_the_overlay_and_its_shaft_together() {
    use crate::production::played::tests::{clock, rules, set_station_head};
    use crate::production::{AdmissionFault, RoomAdmission};
    use actors::population::roster::HeadActor;
    use actors::shaft::overlay::place_shaft_overlay;

    let admission = RoomAdmission::new(content(), rules()).unwrap();
    let video = crate::production::played::room_video::RoomVideo::default();
    let progress = session::progress::Progress::default();
    let restore = |room: &crate::production::played::State| {
        let saved = admission
            .save((room, &video, None, clock(), &progress))
            .unwrap();
        admission.restore(&saved)
    };
    let mut room = state(Vec::new());
    set_station_head(&mut room.station.actors, &HeadActor::Lights);
    assert!(restore(&room).is_ok());

    room.station.stage = Stage::Escape;
    let refused = || {
        Some(AdmissionFault::Played(Fault::Actor(
            crate::production::played::station::ActorFault::STATION_STATE,
        )))
    };
    assert_eq!(restore(&room).err(), refused());
    let overlay = place_shaft_overlay(
        Stage::Escape,
        Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
    )
    .overlay;
    set_station_head(&mut room.station.actors, &HeadActor::Overlay(overlay));
    assert_eq!(restore(&room).err(), refused());
    room.station.stage = Stage::Calm;
    assert_eq!(restore(&room).unwrap().0.station, room.station);
}

#[test]
fn with_the_shafts_overlay_the_beacon_sets_its_colours_from_the_count_of_finished_frames() {
    let mut content = content();
    let mut beacon = data::assets::actors::BeaconColours::default();
    for (step, set) in beacon.sets.iter_mut().enumerate() {
        *set = [data::assets::art::Colour::new(u16::try_from(step).unwrap() + 1).unwrap(); 6];
    }
    content.rooms.actors.beacon = beacon;
    let mut shaft = state(Vec::new());
    crate::production::played::tests::set_station_head(
        &mut shaft.station.actors,
        &actors::population::roster::HeadActor::Lights,
    );
    let mut clock = crate::production::played::tests::clock();
    clock.finished_frames = 24;
    let outputs = play_with(
        (&mut shaft, &mut clock),
        &content,
        types::Buttons::default(),
        Stage::Calm,
    )
    .unwrap();
    assert_eq!(
        outputs
            .station
            .lights
            .and_then(|lights| lights.beacon)
            .map(actors::shaft::lights::BeaconStep::place),
        Some(3)
    );
    let first = data::assets::actors::BeaconColours::FIRST;
    assert_eq!(shaft.palette.current.0[first - 1], render::Colour::BLACK);
    assert!(
        shaft.palette.current.0[first..first + 6]
            .iter()
            .all(|colour| colour.bits() == 4)
    );
    assert_eq!(shaft.palette.current.0[first + 6], render::Colour::BLACK);
    assert_eq!(clock.finished_frames, 25);
    assert_eq!(
        play_with(
            (&mut shaft, &mut clock),
            &content,
            types::Buttons::default(),
            Stage::Escape
        ),
        Err(Fault::Escape)
    );
}

#[test]
fn the_beacon_shows_before_the_fade_in_takes_its_step_and_not_once_the_fade_out_has() {
    let mut content = content();
    content.rooms.actors.beacon = data::assets::actors::BeaconColours {
        sets: [[data::assets::art::Colour::new(7).unwrap(); 6]; 8],
    };
    let fading = |phase| {
        let mut shaft = state(Vec::new());
        crate::production::played::tests::set_station_head(
            &mut shaft.station.actors,
            &actors::population::roster::HeadActor::Lights,
        );
        shaft.passage.doors = Doors::Passing(Passage {
            phase,
            door: rooms::doors::Door {
                doorway: types::DoorwayId(0),
                items_dark: rooms::doors::ItemVisibility::Visible,
            },
            arrival: None,
            slide_frames: 0,
            contents: rooms::doors::ContentsProgress::BeforeSet,
            pending_music: Vec::new(),
        });
        let outputs = play_with(
            (&mut shaft, &mut crate::production::played::tests::clock()),
            &content,
            types::Buttons::default(),
            Stage::Calm,
        )
        .unwrap();
        (
            outputs.station.lights.and_then(|lights| lights.beacon),
            shaft,
        )
    };
    let first = data::assets::actors::BeaconColours::FIRST;
    let (shown, brightening) = fading(rooms::doors::Phase::Brightening(FadeTime::START));
    assert!(shown.is_some());
    assert_eq!(brightening.palette.current.0[first].bits(), 7);
    let (shown, darkening) = fading(rooms::doors::Phase::Darkening(FadeTime::START));
    assert_eq!(shown, None);
    assert_eq!(darkening.palette.current.0[first], render::Colour::BLACK);
}
