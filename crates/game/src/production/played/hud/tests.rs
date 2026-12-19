use super::super::State;
use super::super::tests::{clock, content, hud_frame, inputs, passing, rules, state};
use super::{HudFrame, UnproducedInput, countdown_begun};
use crate::production::played::room_video::RoomVideo;
use hud::{
    BegunCountdown, Countdown, CountdownAge, CountdownPlace, FrameOutputs, StartTime, TimeLeft,
};
use types::Pair;

fn frame_of_play(
    state: &mut State,
    mut clock: super::super::frame::State,
    hud: &HudFrame,
) -> FrameOutputs {
    let outputs = state
        .step(
            (
                &mut RoomVideo::default(),
                &mut clock,
                &mut session::progress::Progress::default(),
            ),
            crate::production::played::Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing(),
                hud,
            },
            (&content(), &rules()),
        )
        .unwrap();
    outputs.hud.unwrap()
}

#[test]
fn the_doors_read_the_countdown_started_by_the_hud() {
    let played = state(Vec::new());
    assert_eq!(
        countdown_begun(&played.hud),
        rooms::doors::PassageTimer::Dormant
    );
    let mut after = post_move(&played, &played.samus.movement);
    after.countdown_start = StartTime::new(1, 0);
    let (hud, _) = played
        .hud_frame(
            (clock(), &session::progress::Progress::default()),
            (&hud_frame(), after),
            (&content(), &rules()),
        )
        .unwrap();
    assert_eq!(countdown_begun(&hud), rooms::doors::PassageTimer::Running);
}

#[test]
fn a_running_countdown_takes_the_rhythm_of_the_count_of_finished_frames_state_carries() {
    let begun = BegunCountdown {
        time_left: TimeLeft::new(1, 0, 0).unwrap(),
        age: CountdownAge::new(16).unwrap(),
        place: CountdownPlace::new(Pair {
            x: 128 * 256,
            y: 128 * 256,
        })
        .unwrap(),
    };
    for (finished, left) in [(0, 5999), (1, 5998)] {
        let mut played = state(Vec::new());
        played.hud.countdown = Countdown::Begun(begun);
        let mut clock = clock();
        clock.finished_frames = finished;
        frame_of_play(&mut played, clock, &hud_frame());
        let Countdown::Begun(after) = played.hud.countdown else {
            panic!("the countdown stays begun");
        };
        assert_eq!(after.time_left.hundredths(), left);
    }
}

fn post_move(played: &State, after: &player::movement::Samus) -> super::PostMoveHud {
    super::PostMoveHud {
        pose: after.pose,
        position_before_pose_fit: after.position,
        energy: played.health.energy.whole,
        countdown_start: None,
    }
}

fn inputs_after(played: &State, after: &player::movement::Samus) -> hud::FrameInputs {
    super::hud_inputs(
        &hud_frame(),
        (played, clock(), &session::progress::Progress::default()),
        post_move(played, after),
    )
}

#[test]
fn the_switch_reads_her_facing_as_the_frame_begins() {
    let mut played = state(Vec::new());
    played.samus.movement.pose.facing = types::Facing::Screen;
    let mut after = played.samus.movement;
    after.pose.facing = types::Facing::Left;
    let inputs = inputs_after(&played, &after);
    assert_eq!(inputs.controls.facing, types::Facing::Screen);
}

#[test]
fn the_shafts_lock_passes_the_elevator_as_who_moves_her() {
    use actors::shaft::overlay::ShaftOverlay;
    use actors::shaft::overlay::{BurstPoint, BurstWait, RumbleTurns, ShaftOverlayPhase};
    use actors::shaft::rotation::{ShaftRotation, ShaftRotationMode, TiltDirection};
    use types::ceres_shaft::ShaftView;

    let mut played = state(Vec::new());
    let after = played.samus.movement;
    let anchor = Pair {
        x: std::num::Wrapping(0),
        y: std::num::Wrapping(0),
    };
    let shaft = |locked| crate::production::played::shaft::EscapeShaft {
        overlay: ShaftOverlay {
            anchor,
            phase: ShaftOverlayPhase::Rumbling {
                remaining: RumbleTurns::MAX,
                wait: BurstWait::ZERO,
                point: BurstPoint::First,
            },
        },
        rotation: ShaftRotation {
            mode: ShaftRotationMode::Still,
            next: 0,
            direction: TiltDirection::Forward,
            hold: 0,
            view: ShaftView {
                pivot: anchor,
                matrix: [0; 4],
            },
        },
        vents: Vec::new(),
        actor_clocks: crate::production::played::shaft::actor_picture::Clocks::placed(0),
        effects: crate::production::played::shaft::ShaftEffects::default(),
        locked: if locked {
            actors::shaft::picture::ElevatorAtStart::Locked
        } else {
            actors::shaft::picture::ElevatorAtStart::Unlocked
        },
    };
    for (locked, moved_by) in [
        (false, hud::MovedBy::Player),
        (true, hud::MovedBy::Elevator),
    ] {
        played.station.escape_shaft = Some(shaft(locked));
        assert_eq!(inputs_after(&played, &after).moved_by, moved_by);
    }
}

fn hud_frame_of(played: &State, hud: &HudFrame) -> Result<(), super::super::Fault> {
    let samus = played.samus.movement;
    played
        .hud_frame(
            (clock(), &session::progress::Progress::default()),
            (hud, post_move(played, &samus)),
            (&content(), &rules()),
        )
        .map(|_| ())
}

fn selected() -> hud::Selection {
    hud::Selection::Item(hud::Selectable::Ammo(hud::Ammo::Missiles))
}

#[test]
fn a_frame_with_a_selection_a_drop_could_clear_is_refused() {
    let mut played = state(Vec::new());
    assert_eq!(hud_frame_of(&played, &hud_frame()), Ok(()));
    played.hud.selection = selected();
    assert_eq!(
        hud_frame_of(&played, &hud_frame()),
        Err(super::super::Fault::HudInput(UnproducedInput::Drop))
    );
}

#[test]
fn a_frame_with_the_grapple_beam_on_is_refused() {
    let played = state(Vec::new());
    let mut hud = hud_frame();
    hud.stock_at_start.equipped[types::Item::GrappleBeam] = true;
    assert_eq!(
        hud_frame_of(&played, &hud),
        Err(super::super::Fault::HudInput(UnproducedInput::GrappleBeam))
    );
}

#[test]
fn the_locked_hud_refuses_a_frame_with_a_selection() {
    use crate::production::blackout::Fault;
    let content = content();
    let prepare = |played: &State| {
        let (mut locked, assets) = played.locked_hud(&content, &rules(), &hud_frame());
        locked
            .prepare(
                &assets,
                &locked_bar(),
                &mut crate::state::video::NmiBatch::default(),
            )
            .map(|_| ())
    };
    let mut played = state(Vec::new());
    assert_eq!(prepare(&played), Ok(()));
    played.hud.selection = selected();
    assert_eq!(
        prepare(&played),
        Err(Fault::HudInput(UnproducedInput::Drop))
    );
}

fn locked_bar() -> scenes::blackout::LockedStatusBar {
    use scenes::blackout::{
        CountdownRuns, FinishedPasses, LockedStatusBar, Mover, StatusBarFrames,
    };
    let ordinary = crate::production::blackout::tests::ordinary();
    let supplies = crate::production::blackout::tests::supplies();
    LockedStatusBar {
        mover: Mover::StationElevator,
        energy: supplies.energy_capacity,
        frame: StatusBarFrames(0),
        finished: FinishedPasses(0),
        countdown: CountdownRuns::OnlyShows,
        ordinary,
        supplies,
        events: Vec::new(),
    }
}
