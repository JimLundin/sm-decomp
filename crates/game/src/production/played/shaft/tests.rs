use super::{EscapeShaft, TiltSample};
use crate::production::played::frame::RoomTurnFrame;
use crate::production::played::tests::{
    FrameAt, clock, content, hud_frame, inputs, passing, play, play_with, rules, set_station_head,
    state,
};
use crate::production::played::{Content, Fault, Frame, Outputs, RoomDisplay};
use crate::production::tests::fixtures;
use crate::production::{AdmissionFault, RoomAdmission, RoomSnapshot};
use crate::state::video::{Mode7, Mode7Select};
use actors::population::roster::HeadActor;
use actors::population::stage::Stage;
use actors::shaft::overlay::place_shaft_overlay;
use actors::shaft::pad::PadAndCover;
use core::num::Wrapping;
use rooms::doors::{FadeTime, PassagePublication};
use rooms::shaft_entry::state::AffineView;
use types::{Pair, Parts};

fn on_the_pad(wait: actors::shaft::pad::wait::PadWait) -> PadAndCover {
    let samus = fixtures::samus().position;
    let rules = actors::population::rules::Rules {
        pad_wait: wait,
        ..actors::population::rules::Rules::default()
    };
    PadAndCover::arrival(
        Pair {
            x: samus.x.pixel(),
            y: samus.y.pixel(),
        },
        &rules,
    )
    .pad_cover
}

#[test]
fn while_the_pad_holds_samus_the_moves_and_animation_dont_run_and_it_sets_samus_height() {
    let mut held = state(Vec::new());
    held.station.place_pad(on_the_pad(
        actors::shaft::pad::wait::PadWait::new(1).unwrap(),
    ));
    held.samus
        .movement
        .place_at_height(types::fixed(Wrapping(71), 0));
    let starting_x = held.samus.movement.position.x;
    let starting_appearance = held.samus.appearance;
    let outputs = play(&mut held, types::button::RIGHT, Stage::Calm).unwrap();
    assert_eq!(outputs.movement, None);
    assert_eq!(held.samus.movement.position.x, starting_x);
    assert_eq!(
        held.samus.movement.position.y,
        types::fixed(Wrapping(72), 0)
    );
    assert_eq!(held.samus.appearance, starting_appearance);
    assert_eq!(
        held.station.pad_cover.pad_hold(),
        types::PadHold::Holding,
        "she reaches the floor held"
    );
    let _ = play(&mut held, types::button::RIGHT, Stage::Calm).unwrap();
    assert_eq!(held.station.pad_cover.pad_hold(), types::PadHold::Released);
    assert_eq!(held.samus.movement.position.x, starting_x);
    let _ = play(&mut held, types::button::RIGHT, Stage::Calm).unwrap();
    assert_eq!(
        held.samus.movement.position.x,
        types::fixed(Wrapping(100), 0xC000)
    );
}

#[test]
fn restoring_the_escape_requires_the_overlay_and_its_shaft_together() {
    let admission = RoomAdmission::new(content(), rules()).unwrap();
    let video = crate::production::played::room_video::RoomVideo::default();
    let progress = session::progress::Progress::default();
    let restore = |room: &crate::production::played::State| {
        let saved = admission
            .save(&super::super::tests::quiet_snapshot(
                room, &video, &progress,
            ))
            .unwrap();
        admission.restore(&saved)
    };
    let mut room = state(Vec::new());
    set_station_head(&mut room.station.actors, &HeadActor::Lights);
    assert_eq!(restore(&room).err(), None, "the room must restore");

    room.station.enter_stage(Stage::Escape);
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
    room.station.enter_stage(Stage::Calm);
    assert_eq!(restore(&room).unwrap().room.station, room.station);
}

fn beacon_content(content: Content, beacon: data::assets::actors::BeaconColours) -> Content {
    Content {
        beacon: beacon.effect().unwrap(),
        ..content
    }
}

fn levelled_beacon_content() -> Content {
    beacon_content(
        content(),
        data::assets::actors::BeaconColours {
            sets: [1, 2, 3, 4, 5, 6, 7, 8]
                .map(|level| std::array::repeat(data::assets::art::Colour::new(level).unwrap())),
        },
    )
}

fn lit_shaft() -> crate::production::played::State {
    let mut shaft = state(Vec::new());
    crate::production::played::tests::set_station_head(
        &mut shaft.station.actors,
        &actors::population::roster::HeadActor::Lights,
    );
    shaft
}

fn check_beacon_band(shaft: &crate::production::played::State) {
    let first = data::assets::actors::BeaconColours::FIRST;
    assert_eq!(
        shaft.palette.current.0.get(first - 1),
        Some(&render::Colour::BLACK)
    );
    assert_eq!(
        shaft
            .palette
            .current
            .0
            .get(first..first + 6)
            .expect("the beacon band")
            .iter()
            .find(|colour| colour.bits() != 4),
        None
    );
    assert_eq!(
        shaft.palette.current.0.get(first + 6),
        Some(&render::Colour::BLACK)
    );
}

#[test]
fn with_the_shafts_overlay_the_beacon_sets_its_colours_from_the_count_of_finished_frames() {
    let content = levelled_beacon_content();
    let mut shaft = lit_shaft();
    let mut clock = crate::production::played::frame::State {
        finished_frames: 24,
        ..crate::production::played::tests::clock()
    };
    let outputs = play_with(
        &mut shaft,
        &mut clock,
        &content,
        FrameAt {
            held: types::Buttons::default(),
            ceres: Stage::Calm,
        },
    )
    .unwrap();
    assert_eq!(
        outputs
            .station
            .lights
            .and_then(|lights| lights.beacon)
            .map(|types::program::StepIndex(step)| step),
        Some(3)
    );
    check_beacon_band(&shaft);
    assert_eq!(clock.finished_frames, 25);
    assert_eq!(
        play_with(
            &mut shaft,
            &mut clock,
            &content,
            FrameAt {
                held: types::Buttons::default(),
                ceres: Stage::Escape,
            },
        ),
        Err(Fault::Escape)
    );
}

struct ShaftObservation {
    shown: Option<types::program::StepIndex>,
    brightening: crate::production::played::State,
}

fn faded(content: &Content, phase: rooms::doors::Phase) -> ShaftObservation {
    let mut shaft = state(Vec::new());
    crate::production::played::tests::set_station_head(
        &mut shaft.station.actors,
        &actors::population::roster::HeadActor::Lights,
    );
    shaft
        .passage
        .replace_doors(crate::production::played::tests::doors_at(phase));
    let outputs = play_with(
        &mut shaft,
        &mut crate::production::played::tests::clock(),
        content,
        FrameAt {
            held: types::Buttons::default(),
            ceres: Stage::Calm,
        },
    )
    .unwrap();
    ShaftObservation {
        shown: outputs.station.lights.and_then(|lights| lights.beacon),
        brightening: shaft,
    }
}

#[test]
fn the_beacon_shows_before_the_fade_in_takes_its_step_and_not_once_the_fade_out_has() {
    let seven = data::assets::art::Colour::new(7).unwrap();
    let content = beacon_content(
        content(),
        data::assets::actors::BeaconColours {
            sets: std::array::repeat(std::array::repeat(seven)),
        },
    );
    let first = data::assets::actors::BeaconColours::FIRST;
    let ShaftObservation { shown, brightening } =
        faded(&content, rooms::doors::Phase::Brightening(FadeTime::START));
    assert_ne!(shown, None, "shown must not be None");
    assert_eq!(
        brightening
            .palette
            .current
            .0
            .get(first)
            .expect("the beacon slot")
            .bits(),
        7
    );
    let ShaftObservation {
        shown: darkened,
        brightening: darkening,
    } = faded(&content, rooms::doors::Phase::Darkening(FadeTime::START));
    assert_eq!(darkened, None);
    assert_eq!(
        darkening.palette.current.0.get(first),
        Some(&render::Colour::BLACK)
    );
}

fn shaft_room() -> RoomSnapshot {
    let mut room = state(Vec::new());
    let overlay = place_shaft_overlay(
        Stage::Escape,
        Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
    )
    .overlay;
    set_station_head(&mut room.station.actors, &HeadActor::Overlay(overlay));
    let escape_shaft = Some(EscapeShaft::place(&room.passage.room.entry.view).unwrap());
    let station = room.station;
    let escaping = crate::production::played::State {
        station: crate::production::played::station::State {
            stage: Stage::Escape,
            escape_shaft,
            ..station
        },
        ..room
    };
    RoomSnapshot {
        room: escaping,
        video: Box::default(),
        cartridge: None,
        clock: clock(),
        progress: session::progress::Progress::default(),
    }
}

fn rising_tilt(index: usize) -> TiltSample {
    TiltSample {
        hold: 2,
        diagonal: i16::try_from(index).unwrap(),
        cross: 5,
    }
}

fn shaft_content() -> Content {
    let track = core::array::from_fn(rising_tilt);
    Content {
        shaft_burst_art: Some(crate::production::played::tests::plain_burst_art()),
        shaft_track: Some(super::Track::new(track)),
        ..content()
    }
}

fn step_shaft(snapshot: &mut RoomSnapshot, admission: &RoomAdmission) -> Result<Outputs, Fault> {
    advance_shaft(snapshot, admission, PassagePublication::Publishes)
}

fn advance_shaft(
    snapshot: &mut RoomSnapshot,
    admission: &RoomAdmission,
    publishes: PassagePublication,
) -> Result<Outputs, Fault> {
    let RoomSnapshot {
        room,
        video,
        clock: time,
        progress,
        ..
    } = snapshot;
    let ready = passing();
    let timing = ready.timing;
    let passage = crate::production::played::passage::Passing {
        timing: crate::production::played::passage::Timing {
            work_begun: session::modes::WorkStart::Continues,
            publishes,
            ..timing
        },
        ..ready
    };
    room.step(RoomTurnFrame {
        room_video: video,
        clock: time,
        progress,
        turn: Frame {
            inputs: &inputs(types::Buttons::default()),
            passing: &passage,
            hud: hud_frame(),
        },
        content: admission.content(),
        rules: admission.rules(),
        display: RoomDisplay::Encode,
    })
}

#[test]
fn malformed_shaft_cursor_refuses_restore_and_raw_step_without_losing_the_retry() {
    use super::station::ActorFault;
    let admission = RoomAdmission::new(shaft_content(), rules()).unwrap();
    let mut fresh = shaft_room();
    let initial = fresh.clone();
    let expected = step_shaft(&mut fresh, &admission).unwrap();
    let fault = Fault::Actor(ActorFault::SHAFT_CURSOR);
    let without_track = RoomAdmission::new(content(), rules()).unwrap();
    let mut missing = initial.clone();
    assert_eq!(step_shaft(&mut missing, &without_track).err(), Some(fault));
    assert_eq!(missing, initial);

    for invalid in [69, 32768] {
        let mut retry = with_cursor(initial.clone(), invalid);
        let saved = save_shaft(&retry, &admission);
        assert_eq!(
            admission.restore(&saved).unwrap_err(),
            AdmissionFault::Played(fault)
        );
        let before = retry.clone();
        assert_eq!(step_shaft(&mut retry, &admission).err(), Some(fault));
        assert_eq!(retry, before);
        let mut repaired = with_cursor(retry, 34);
        assert_eq!(step_shaft(&mut repaired, &admission).unwrap(), expected);
        assert_eq!(repaired, fresh);
    }
}

fn with_cursor(snapshot: RoomSnapshot, next: usize) -> RoomSnapshot {
    let room = snapshot.room;
    let station = room.station;
    let shaft = station.escape_shaft.unwrap();
    let rotation = shaft.rotation;
    RoomSnapshot {
        room: crate::production::played::State {
            station: crate::production::played::station::State {
                escape_shaft: Some(EscapeShaft {
                    rotation: actors::shaft::rotation::ShaftRotation { next, ..rotation },
                    ..shaft
                }),
                ..station
            },
            ..room
        },
        ..snapshot
    }
}

fn save_shaft(
    snapshot: &RoomSnapshot,
    admission: &RoomAdmission,
) -> crate::production::SavedProduction {
    admission.save(snapshot).unwrap()
}

use rooms::shaft_entry::state::RotationDirection;
use rooms::shaft_entry::state::RotationDirection::{Clockwise, Counterclockwise};

struct TurnCase {
    sample: i16,
    direction: RotationDirection,
    index: usize,
    next: i16,
    after: RotationDirection,
}

const TURN_CASES: [TurnCase; 3] = [
    TurnCase {
        sample: -34,
        direction: Counterclockwise,
        index: 0,
        next: -33,
        after: Clockwise,
    },
    TurnCase {
        sample: 34,
        direction: Clockwise,
        index: 68,
        next: 33,
        after: Counterclockwise,
    },
    TurnCase {
        sample: 2,
        direction: Counterclockwise,
        index: 36,
        next: 1,
        after: Counterclockwise,
    },
];

#[test]
fn the_shaft_projects_the_consumed_matrix_and_next_turn_before_publication() {
    let admission = RoomAdmission::new(shaft_content(), rules()).unwrap();
    for TurnCase {
        sample,
        direction,
        index,
        next,
        after,
    } in TURN_CASES
    {
        let mut live = turning_shaft(sample, direction, index);
        let mut unpublished = live.clone();
        let previously_shown = unpublished.room.passage.room.entry.displayed;
        let _ = step_shaft(&mut live, &admission).unwrap();
        let RoomSnapshot { room: turned, .. } = &live;
        let entry = &turned.passage.room.entry;
        let diagonal = i16::try_from(index).unwrap();
        assert_eq!(
            entry.view.room.transform.matrix,
            [diagonal, 5, -5, diagonal]
        );
        assert_eq!(entry.view.rotation.sample, next);
        assert_eq!(entry.view.rotation.reverse, after);
        assert_eq!(entry.view.rotation.hold, 2);
        assert_eq!(entry.displayed, entry.view.room.transform);
        let _ = advance_shaft(&mut unpublished, &admission, PassagePublication::Held).unwrap();
        let RoomSnapshot { room: hidden, .. } = &unpublished;
        assert_eq!(hidden.passage.room.entry.view, entry.view);
        assert_eq!(hidden.passage.room.entry.displayed, previously_shown);
        let shown = entry.displayed;
        let _ = step_shaft(&mut live, &admission).unwrap();
        let RoomSnapshot { room: later, .. } = &live;
        let held = &later.passage.room.entry;
        assert_eq!(held.displayed, shown);
        assert_eq!(held.view.rotation.sample, next);
        assert_eq!(held.view.rotation.hold, 1);

        resume_held_transform(unpublished, &admission, previously_shown, shown);
    }
}

fn resume_held_transform(
    mut uninterrupted: RoomSnapshot,
    admission: &RoomAdmission,
    before: types::ceres_shaft::ShaftView,
    shown: types::ceres_shaft::ShaftView,
) {
    let saved = save_shaft(&uninterrupted, admission);
    let mut restored = admission.restore(&saved).unwrap();
    assert_eq!(restored.room.passage.room.entry.displayed, before);
    assert_eq!(save_shaft(&restored, admission), saved);
    assert_eq!(
        step_shaft(&mut restored, admission).unwrap(),
        step_shaft(&mut uninterrupted, admission).unwrap(),
    );
    assert_eq!(restored, uninterrupted);
    assert_eq!(restored.room.passage.room.entry.displayed, shown);
}

fn turning_shaft(
    sample: i16,
    reverse: rooms::shaft_entry::state::RotationDirection,
    index: usize,
) -> RoomSnapshot {
    let live = shaft_room();
    let entry = live.room.passage.room.entry.clone();
    let still = entry.view;
    let view = crate::production::shaft_entry::View {
        rotation: crate::production::shaft_entry::Rotation {
            sample,
            reverse,
            hold: 0,
        },
        ..still
    };
    let placed = EscapeShaft::place(&view).unwrap();
    assert_eq!(placed.rotation.next, index);
    let rotation = placed.rotation;
    let shaft = EscapeShaft {
        rotation: actors::shaft::rotation::ShaftRotation {
            mode: actors::shaft::rotation::ShaftRotationMode::Turning,
            ..rotation
        },
        ..placed
    };
    let displayed = entry.displayed;
    let turned = crate::production::shaft_entry::State {
        view,
        displayed: types::ceres_shaft::ShaftView {
            matrix: [8, 1, -1, 8],
            ..displayed
        },
        ..entry
    };
    RoomSnapshot {
        room: with_turning_shaft(live.room, turned, shaft),
        ..live
    }
}

fn with_turning_shaft(
    room: crate::production::played::State,
    entry: crate::production::shaft_entry::State,
    shaft: EscapeShaft,
) -> crate::production::played::State {
    let passage = room.passage;
    let placed = passage.room;
    let station = room.station;
    crate::production::played::State {
        passage: crate::production::played::passage::State {
            room: crate::production::played::passage::Room { entry, ..placed },
            ..passage
        },
        station: crate::production::played::station::State {
            escape_shaft: Some(shaft),
            ..station
        },
        ..room
    }
}

#[test]
fn shaft_turn_continues_after_restore() {
    let admission = RoomAdmission::new(shaft_content(), rules()).unwrap();
    for TurnCase {
        sample,
        direction,
        index,
        ..
    } in TURN_CASES
    {
        let mut live = turning_shaft(sample, direction, index);

        let saved = save_shaft(&live, &admission);
        let mut restored = admission.restore(&saved).unwrap();
        assert_eq!(save_shaft(&restored, &admission), saved);
        assert_eq!(
            step_shaft(&mut restored, &admission).unwrap(),
            step_shaft(&mut live, &admission).unwrap()
        );
        assert_eq!(restored, live);
    }
}

#[test]
fn admission_refuses_a_shaft_with_no_beacon_tile_assignment() {
    let base = content();
    let mut plans = base.loader.into_plans();
    let shaft = lit_shaft();
    let room = plans.rooms.get_mut(&shaft.passage.room.id).unwrap();
    let render::ActorOwner(beacon) = data::assets::actors::BEACON_OWNER;
    let assignments = &mut room.usual.owner_sets.actors_by_number;
    let _ = assignments.get_mut(usize::from(beacon)).unwrap().take();
    let candidate = Content {
        loader: plans.prepare(),
        ..base
    };
    let admission = RoomAdmission::new(candidate, rules()).unwrap();
    let snapshot = super::super::tests::quiet_snapshot(
        &shaft,
        &crate::production::played::room_video::RoomVideo::default(),
        &session::progress::Progress::default(),
    );
    let refused = || {
        AdmissionFault::Played(Fault::Actor(
            crate::production::played::station::ActorFault::STATION_STATE,
        ))
    };
    assert_eq!(admission.admit(snapshot.clone()).err(), Some(refused()));
    let saved = admission.save(&snapshot).unwrap();
    assert_eq!(admission.restore(&saved).err(), Some(refused()));
}

#[test]
fn locked_projection_uses_a_signed_pivot_and_rounds_each_product_down() {
    use crate::production::blackout::StandingFrame;
    use player::appearance::{ArtDisplacement, ScreenPoint};
    use types::ceres_shaft::ShaftView;

    let mut samus = state(Vec::new()).samus;
    samus.movement.place_at(Pair {
        x: types::fixed(Wrapping(3), u16::MAX),
        y: types::fixed(Wrapping(4), u16::MAX),
    });
    let camera = Pair {
        x: types::px(Wrapping(1)),
        y: types::px(Wrapping(2)),
    };
    let view = ShaftView {
        pivot: Pair {
            x: Wrapping((-2_i16).cast_unsigned()),
            y: Wrapping((-3_i16).cast_unsigned()),
        },
        matrix: [129, 47, -47, 129],
    };
    let frame = StandingFrame::from_locked(&samus, camera, view);
    assert_eq!(frame.projection.pivot, Pair { x: -2, y: -3 });
    assert_eq!(
        frame.projection.origin(ArtDisplacement(3)),
        ScreenPoint(Pair { x: -3, y: 3 })
    );
}

#[test]
fn enabling_affine_after_a_held_restore_keeps_the_committed_selector() {
    let admission = RoomAdmission::new(shaft_content(), rules()).unwrap();
    let old = Mode7 {
        select: Mode7Select(0xc2),
        matrix: [8, 1, -1, 8],
        centre: [0, 0],
    };
    let prepared = Mode7 {
        select: Mode7Select(0x81),
        matrix: [36, 5, -5, 36],
        centre: [-47, 83],
    };
    let mut live = affine_off_snapshot(old, prepared);
    let _ = advance_shaft(&mut live, &admission, PassagePublication::Held).unwrap();
    assert_eq!(
        live.room.passage.room.entry.view.room.affine,
        AffineView::Off
    );
    assert_eq!(live.video.video.committed.mode7, old);

    let saved = save_shaft(&live, &admission);
    let restored = admission.restore(&saved).unwrap();
    assert_eq!(restored.video.video.committed.mode7, old);
    let resumed = resume_with_affine(restored, &admission, old, prepared);
    let uninterrupted = resume_with_affine(live, &admission, old, prepared);
    assert_eq!(resumed, uninterrupted);
}

fn affine_off_snapshot(old: Mode7, prepared: Mode7) -> RoomSnapshot {
    use crate::state::video::{NmiBatch, Registers, Video};

    let live = turning_shaft(2, Counterclockwise, 36);
    let source = live.video.video.as_ref().clone();
    let Video {
        batch, committed, ..
    } = source;
    let video = Box::new(Video {
        batch: NmiBatch {
            registers: Registers {
                mode7: Mode7 {
                    select: prepared.select,
                    ..batch.registers.mode7
                },
                ..batch.registers
            },
            ..batch
        },
        committed: Registers {
            mode7: old,
            ..committed
        },
        ..source
    });
    let seeded = RoomSnapshot {
        video: Box::new(live.video.showing(video)),
        ..live
    };
    with_affine(seeded, AffineView::Off, prepared.centre)
}

fn with_affine(snapshot: RoomSnapshot, affine: AffineView, centre: [i16; 2]) -> RoomSnapshot {
    let room = snapshot.room;
    let previous = room.passage.room.entry.clone();
    let view = previous.view;
    let [x, y] = centre.map(i16::cast_unsigned);
    let room_view = rooms::shaft_entry::state::RoomView {
        affine,
        transform: types::ceres_shaft::ShaftView {
            pivot: Pair {
                x: Wrapping(x),
                y: Wrapping(y),
            },
            ..view.room.transform
        },
        ..view.room
    };
    let entry = crate::production::shaft_entry::State {
        view: crate::production::shaft_entry::View {
            room: room_view,
            ..view
        },
        ..previous
    };
    let shaft = room.station.escape_shaft.clone().unwrap();
    RoomSnapshot {
        room: with_turning_shaft(room, entry, shaft),
        ..snapshot
    }
}

fn resume_with_affine(
    snapshot: RoomSnapshot,
    admission: &RoomAdmission,
    old: Mode7,
    prepared: Mode7,
) -> RoomSnapshot {
    let mut room = with_affine(snapshot, AffineView::On, prepared.centre);
    let _ = advance_shaft(&mut room, admission, PassagePublication::Held).unwrap();
    assert_eq!(room.video.video.committed.mode7, old);
    assert_eq!(room.video.video.batch.registers.mode7, prepared);
    let _ = step_shaft(&mut room, admission).unwrap();
    let shown = Mode7 {
        select: old.select,
        ..prepared
    };
    assert_eq!(room.video.video.committed.mode7, shown);
    room
}
