use super::super::tests::{content, hud_frame, inputs, rules, state};
use super::super::{State, arrival, passage};
use super::{HudFrame, UnproducedInput, countdown_begun};
use interface_hud::{
    BegunCountdown, Countdown, CountdownAge, CountdownPlace, FrameOutputs, StartTime, TimeLeft,
};
use types::Pair;

fn frame_of_play(state: &mut State, hud: &HudFrame) -> FrameOutputs {
    let passing = passage::Passing {
        actor_fetch: crate::production::played::passage::ActorFetch::Place,
        enemy_tiles: crate::production::played::passage::EnemyTileTransfer::Waiting,
        shaft_background: crate::production::played::room_tiles::ShaftBackground::Pending,
        shaft_raster: crate::production::played::passage::ShaftRaster::Pending,
        room_hdma: crate::production::played::passage::RoomHdma::Hold,
        work_begun: true,
        work_done: true,
        publishes: true,
        audio: passage::PassageAudio {
            shaft_reply: None,
            sounds_sent: true,
            music_ready: true,
        },
        random: None,
        start: arrival::Readiness::NotYet,
    };
    let outputs = state
        .step(
            &inputs(types::Buttons::default()),
            &passing,
            hud,
            &content(),
            &rules(),
        )
        .unwrap();
    outputs.hud.unwrap()
}

#[test]
fn the_scenes_start_begins_the_countdown_the_doors_then_read() {
    let mut played = state(Vec::new());
    assert!(!countdown_begun(&played.hud.0));
    let start = StartTime::new(1, 0);
    frame_of_play(
        &mut played,
        &HudFrame {
            countdown_starts: start,
            ..hud_frame()
        },
    );
    assert!(countdown_begun(&played.hud.0));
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
    // The rhythm's first cell takes one hundredth and its second two.
    for (finished, left) in [(0, 5999), (1, 5998)] {
        let mut played = state(Vec::new());
        played.hud.0.countdown = Countdown::Begun(begun);
        played.frame.finished_frames = finished;
        frame_of_play(&mut played, &hud_frame());
        let Countdown::Begun(after) = played.hud.0.countdown else {
            panic!("the countdown stays begun");
        };
        assert_eq!(after.time_left.hundredths(), left);
    }
}

/// The HUD's inputs for a frame of `played` whose moves leave her as `after`.
fn inputs_after<'a>(
    played: &State,
    after: &samus_movement::Samus,
    content: &'a super::super::Content,
) -> interface_hud::FrameInputs<'a> {
    super::hud_inputs(
        &hud_frame(),
        played,
        after,
        after.position,
        played.health.0,
        content,
    )
}

#[test]
fn the_switch_reads_her_facing_as_the_frame_begins() {
    let mut played = state(Vec::new());
    played.samus.movement.0.pose.facing = types::Facing::Screen;
    let mut after = played.samus.movement.0;
    after.pose.facing = types::Facing::Left;
    let content = content();
    let inputs = inputs_after(&played, &after, &content);
    assert_eq!(inputs.controls.facing, interface_hud::Facing::Screen);
}

#[test]
fn the_shafts_lock_passes_the_elevator_as_who_moves_her() {
    use boss_ceres_ridley::{BurstPoint, BurstWait, RumbleTurns, ShaftOverlayPhase};
    use types::ceres_shaft::{ShaftOverlay, ShaftRotation, ShaftView, TiltDirection};

    let mut played = state(Vec::new());
    let after = played.samus.movement.0;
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
            active: false,
            next: 0,
            direction: TiltDirection::Forward,
            hold: 0,
            view: ShaftView {
                pivot: anchor,
                matrix: [0; 4],
            },
        },
        vents: Vec::new(),
        actor_clocks: crate::production::played::shaft::actor_picture::Clocks::placed(&[]).unwrap(),
        effects: crate::production::played::shaft::ShaftEffects::default(),
        locked,
    };
    let content = content();
    for (locked, moved_by) in [
        (false, interface_hud::MovedBy::Player),
        (true, interface_hud::MovedBy::Elevator),
    ] {
        played.station.escape_shaft = Some(shaft(locked));
        assert_eq!(inputs_after(&played, &after, &content).moved_by, moved_by);
    }
}

/// The played loop's HUD frame of `played` under `hud`, as its moves leave her where she is.
fn hud_frame_of(played: &State, hud: &HudFrame) -> Result<(), super::super::Fault> {
    let samus = played.samus.movement.0;
    played
        .hud_frame(
            hud,
            &samus,
            samus.position,
            played.health.0,
            &content(),
            &rules(),
        )
        .map(|_| ())
}

fn selected() -> interface_hud::Selection {
    interface_hud::Selection::Item(interface_hud::SelectableItem::Ammo(
        interface_hud::Ammo::Missiles,
    ))
}

#[test]
fn a_frame_with_a_selection_a_drop_could_clear_is_refused() {
    let mut played = state(Vec::new());
    assert_eq!(hud_frame_of(&played, &hud_frame()), Ok(()));
    played.hud.0.selection = selected();
    assert_eq!(
        hud_frame_of(&played, &hud_frame()),
        Err(super::super::Fault::HudInput(UnproducedInput::Drop))
    );
}

#[test]
fn a_frame_with_the_grapple_beam_on_is_refused() {
    let played = state(Vec::new());
    let mut hud = hud_frame();
    hud.stock_at_start.equipped.grapple_beam = true;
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
    played.hud.0.selection = selected();
    assert_eq!(
        prepare(&played),
        Err(Fault::HudInput(UnproducedInput::Drop))
    );
}

/// The inputs the scene gives the status bar on a wait pass.
fn locked_bar() -> types::ceres_blackout::StatusBarInputs {
    use types::ceres_blackout::{
        CountdownRuns, FinishedPasses, Mover, StatusBarFrames, StatusBarInputs,
    };
    let ordinary = crate::production::blackout::tests::ordinary();
    StatusBarInputs {
        mover: Mover::StationElevator,
        energy: ordinary.capacity,
        frame: StatusBarFrames(0),
        finished: FinishedPasses(0),
        countdown: CountdownRuns::OnlyShows,
        ordinary,
        events: Vec::new(),
    }
}
