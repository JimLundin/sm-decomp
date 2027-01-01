use super::{
    ObservationLanes, Outcome, Picture, clock, data_failure, played, ridley_warning_native, sign,
};
use crate::replay::compared;
use crate::replay::played::ReplayStop;
use crate::replay::played::tests::{flip_word, flipped_colour, flipped_vram, write_words};
use crate::replay::played::{rows::Playback, rows::Replay, seed_controller, tests::RoomFixture};

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_sign_samples_the_ink_and_its_published_colours() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, ready) = fixture.start("samus-ceres-push", 1270)?;
    let controller = seed_controller(&ready)?;
    assert_eq!(
        run.through(&mut rows, Playback::new(ready, controller, 1271..=1284))?,
        ReplayStop::expected_end(14)
    );

    let heading = rows.record(1284)?;
    let native = ridley_warning_native::state(&heading)?;
    check_sign_mutations(
        &run.warning_picture,
        native.phase,
        &heading,
        &run.view()?.video.video,
    )?;

    let mut restored = run.restore_room(1284)?;
    let heading_controller = seed_controller(&heading)?;
    assert_eq!(
        restored.through(
            &mut rows,
            Playback::new(heading, heading_controller, 1285..=1413)
        )?,
        ReplayStop::expected_end(129)
    );
    Ok(())
}

fn check_sign_mutations(
    picture: &Picture,
    phase: ridley_warning_native::Phase,
    heading: &oracle_record::FrameRecord,
    live: &game::state::video::Video,
) -> Result<(), Outcome> {
    let check = |video| {
        let ObservationLanes { expected, actual } = sign::compare(picture, phase, heading, video)?;
        compared(1284, &expected, &actual)
    };
    check(live)?;

    let memory = &live.memory;
    let unused = game::state::video::Video {
        memory: game::state::video::VideoMemory {
            vram: flipped_vram(&memory.vram, 0x7ef0, u16::MAX),
            cgram: flipped_colour(&flipped_colour(&memory.cgram, 96, 1), 97, 0x8000),
            ..memory.clone()
        },
        ..live.clone()
    };
    check(&unused)?;

    let glow = game::state::video::Video {
        memory: game::state::video::VideoMemory {
            cgram: flipped_colour(&memory.cgram, 97, 1),
            ..memory.clone()
        },
        ..live.clone()
    };
    assert_eq!(check(&glow), Err(difference(1284, "ridley.warning.text")));

    let mut glyph = live.clone();
    flip_word(&mut glyph.memory.vram, picture.footprint.heading.start, 1);
    assert_eq!(check(&glyph), Err(difference(1284, "ridley.warning.text")));
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn warning_clock_checks_visible_art_and_the_held_publication() -> Result<(), Outcome> {
    let fixture = RoomFixture::load()?;
    let (mut run, mut rows, ready) = fixture.start("chain-any-0006-E0B5", 1270)?;
    let controller = seed_controller(&ready)?;
    let carried = ready
        .vram
        .get(0x7ef0..0x7f00)
        .expect("the clock's words")
        .to_vec();
    assert_eq!(
        run.through(&mut rows, Playback::new(ready, controller, 1271..=1603))?,
        ReplayStop::expected_end(333)
    );
    let exposure = rows.record(1603)?;
    check_short_sheet(run.view()?.video, &exposure, &carried)?;
    let exposure_controller = seed_controller(&exposure)?;
    assert_eq!(
        run.through(
            &mut rows,
            Playback::new(exposure, exposure_controller, 1604..=1610)
        )?,
        ReplayStop::expected_end(7)
    );
    let before = rows.record(1610)?;
    let pending = run.view()?.video.clock_picture.published.clone();
    let countdown = begun(&before)?;
    check_clock_mutations(run.view()?.video, &before, countdown)?;

    let mut resumed = run.restore_room(1610)?;
    let prior_controller = seed_controller(&before)?;
    let mut replay = Replay::new(Playback::new(before, prior_controller, 1611..=1613));
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut rows, cut)?;
        resumed_turn(&mut resumed, turn, &pending)?;
    }
    Ok(())
}

fn clock_compared(
    record: &oracle_record::FrameRecord,
    video: &played::room_video::RoomVideo,
    countdown: hud::BegunCountdown,
) -> Result<(), Outcome> {
    let super::ClockObservations { expected, actual } = clock::fields(
        record,
        video,
        countdown,
        rooms::doors::PassagePublication::Publishes,
    )?;
    compared(record.index, &expected, &actual)
}

fn check_clock_mutations(
    live: &played::room_video::RoomVideo,
    record: &oracle_record::FrameRecord,
    countdown: hud::BegunCountdown,
) -> Result<(), Outcome> {
    let check = |video| clock_compared(record, video, countdown);
    check(live)?;

    let mut unused = live.clone();
    unused
        .video
        .memory
        .show_colours(flipped_colour(&unused.video.memory.cgram, 208, 1));
    flip_word(&mut unused.video.memory.vram, 0x100, 1);
    insert_hidden_piece(&mut unused);
    check(&unused)?;

    let mut coloured = live.clone();
    coloured
        .video
        .memory
        .show_colours(flipped_colour(&coloured.video.memory.cgram, 209, 1));
    assert_eq!(
        check(&coloured),
        Err(difference(1610, "ridley.warning.clock.colours"))
    );

    assert_eq!(
        check(&misplaced_clock(live)),
        Err(difference(1610, "ridley.warning.clock.published"))
    );
    Ok(())
}

fn insert_hidden_piece(unused: &mut played::room_video::RoomVideo) {
    let original = *unused
        .clock_picture
        .published
        .first()
        .expect("published clock");
    let hidden = played::clock_picture::ClockPiece {
        place: render::sprite::SpriteDecodedPlace::Parked,
        ..original
    };
    unused.clock_picture.published.insert(0, hidden);
}

fn misplaced_clock(live: &played::room_video::RoomVideo) -> played::room_video::RoomVideo {
    let mut misplaced = live.clone();
    let first = misplaced.clock_picture.published.remove(0);
    let point = first.place.point().expect("visible clock piece");
    let shifted = played::clock_picture::ClockPiece {
        place: render::sprite::SpriteDecodedPlace::Point(types::Pair {
            x: point.x ^ 1,
            ..point
        }),
        ..first
    };
    misplaced.clock_picture.published.insert(0, shifted);
    misplaced
}

fn resumed_turn(
    resumed: &mut crate::replay::played::Run,
    turn: &crate::replay::played::rows::Turn,
    pending: &[played::clock_picture::ClockPiece],
) -> Result<(), Outcome> {
    let _ = turn.advance_checked(resumed)?;
    match turn.cut {
        1611 => check_stale_publication(resumed, turn, pending),
        1613 => check_pending(resumed.view()?.video, &turn.current),
        _ => Ok(()),
    }
}

fn check_stale_publication(
    resumed: &crate::replay::played::Run,
    turn: &crate::replay::played::rows::Turn,
    pending: &[played::clock_picture::ClockPiece],
) -> Result<(), Outcome> {
    let current_countdown = begun(&turn.current)?;
    let mut stale = resumed.view()?.video.clone();
    stale.clock_picture.published.clear();
    stale.clock_picture.published.extend_from_slice(pending);
    let super::ClockObservations { expected, actual } = clock::fields(
        &turn.current,
        &stale,
        current_countdown,
        rooms::doors::PassagePublication::Publishes,
    )?;
    assert_eq!(
        compared(1611, &expected, &actual),
        Err(difference(1611, "ridley.warning.clock.published"))
    );
    Ok(())
}

fn check_pending(
    video: &played::room_video::RoomVideo,
    record: &oracle_record::FrameRecord,
) -> Result<(), Outcome> {
    use rooms::doors::PassagePublication::{Held, Publishes};

    let countdown = begun(record)?;
    let check = |sample, at| {
        let super::ClockObservations { expected, actual } =
            clock::fields(record, sample, countdown, at)?;
        compared(record.index, &expected, &actual)
    };
    check(video, Held)?;

    let mut stale = video.clone();
    stale.clock_picture.prepared.clear();
    check(&stale, Publishes)?;
    assert_eq!(
        check(&stale, Held),
        Err(difference(1613, "ridley.warning.clock.prepared"))
    );
    Ok(())
}

fn check_short_sheet(
    video: &played::room_video::RoomVideo,
    record: &oracle_record::FrameRecord,
    carried: &[u16],
) -> Result<(), Outcome> {
    let countdown = begun(record)?;
    let check = |sample| {
        let super::ClockObservations { expected, actual } = clock::fields(
            record,
            sample,
            countdown,
            rooms::doors::PassagePublication::Publishes,
        )?;
        compared(record.index, &expected, &actual)
    };
    check(video)?;

    let mut missing = video.clone();
    write_words(&mut missing.video.memory.vram, 0x7ef0, carried);
    assert_eq!(
        check(&missing),
        Err(difference(1603, "ridley.warning.clock.published"))
    );
    Ok(())
}

fn begun(record: &oracle_record::FrameRecord) -> Result<hud::BegunCountdown, Outcome> {
    match ridley_warning_native::state(record)?.countdown {
        hud::Countdown::Begun(clock) => Ok(clock),
        hud::Countdown::Dormant => Err(data_failure(Some(record.index), "begun warning countdown")),
    }
}

fn difference(cut: u64, field: &str) -> Outcome {
    Outcome::Difference {
        cut,
        field: field.into(),
    }
}
