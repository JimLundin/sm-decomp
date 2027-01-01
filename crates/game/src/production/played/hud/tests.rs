use super::super::State;
use super::super::tests::{clock, content, hud_frame, inputs, passing, rules, state};
use super::HudFrame;
use crate::production::blackout::tests::ordinary;
use crate::production::hud::UnproducedInput;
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
        .step(crate::production::played::frame::RoomTurnFrame {
            room_video: &mut RoomVideo::default(),
            clock: &mut clock,
            progress: &mut session::progress::Progress::default(),
            turn: crate::production::played::Frame {
                inputs: &inputs(types::Buttons::default()),
                passing: &passing(),
                hud: *hud,
            },
            content: &content(),
            rules: &rules(),
            display: crate::production::played::RoomDisplay::Encode,
        })
        .unwrap();
    outputs.hud.unwrap()
}

fn timer_activity(seed: State) -> types::Membership {
    use super::super::tests::play;
    use actors::population::stage::Stage;
    use rooms::doors::{Activity, Door, Doors, ItemVisibility, Passage};

    let passage = seed.passage;
    let mut room = State {
        passage: super::super::passage::State {
            doors: Doors::Passing(Passage::through(Door {
                doorway: types::DoorwayId(0),
                items_dark: ItemVisibility::Visible,
            })),
            ..passage
        },
        ..seed
    };
    let turn = play(&mut room, types::Buttons::default(), Stage::Calm).unwrap();
    turn.doors.runs.membership(Activity::Timer)
}

#[test]
fn the_doors_read_the_countdown_started_by_the_hud() {
    let played = state(Vec::new());
    assert_eq!(timer_activity(played.clone()), types::Membership::Absent);
    let seed = post_move(&played, &played.samus.movement);
    let after = super::PostMoveHud {
        countdown_start: StartTime::new(1, 0),
        ..seed
    };
    let hud = played
        .hud_frame(
            super::HudTurn {
                clock: clock(),
                supplies: session::progress::Progress::default().inventory.supplies,
                hud: hud_frame(),
                after,
            },
            &content(),
            &rules(),
        )
        .unwrap()
        .state;
    assert_eq!(
        timer_activity(State { hud, ..played }),
        types::Membership::Present
    );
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
        let base = state(Vec::new());
        let shown = base.hud;
        let mut played = State {
            hud: hud::HudState {
                countdown: Countdown::Begun(begun),
                ..shown
            },
            ..base
        };
        let clock = super::super::frame::State {
            finished_frames: finished,
            ..clock()
        };
        let _ = frame_of_play(&mut played, clock, &hud_frame());
        assert_eq!(
            played.hud.countdown,
            Countdown::Begun(BegunCountdown {
                time_left: TimeLeft::in_hundredths(left).unwrap(),
                age: CountdownAge::new(17).unwrap(),
                ..begun
            }),
            "the countdown stays begun"
        );
    }
}

fn post_move(played: &State, after: &player::movement::Samus) -> super::PostMoveHud {
    super::PostMoveHud {
        pose: after.pose,
        unfitted_position: after.position,
        energy: played.health.energy.whole,
        countdown_start: None,
    }
}

fn inputs_after(played: &State, after: &player::movement::Samus) -> hud::FrameInputs {
    super::hud_frame(
        played,
        super::HudTurn {
            clock: clock(),
            supplies: session::progress::Progress::default().inventory.supplies,
            hud: hud_frame(),
            after: post_move(played, after),
        },
    )
    .inputs()
}

#[test]
fn the_switch_reads_samus_facing_as_the_frame_begins() {
    let base = state(Vec::new());
    let samus = base.samus;
    let movement = samus.movement;
    let pose = movement.pose;
    let played = State {
        samus: player::State {
            movement: player::movement::Samus {
                pose: player::pose::Pose {
                    facing: types::Facing::Screen,
                    ..pose
                },
                ..movement
            },
            ..samus
        },
        ..base
    };
    let after = player::movement::Samus {
        pose: player::pose::Pose {
            facing: types::Facing::Left,
            ..pose
        },
        ..movement
    };
    let inputs = inputs_after(&played, &after);
    assert_eq!(inputs.controls.facing, types::Facing::Screen);
}

#[test]
fn the_shafts_lock_passes_the_elevator_as_who_moves_samus() {
    use actors::shaft::picture::ElevatorAtStart;
    use actors::shaft::rotation::{ShaftRotation, ShaftRotationMode, TiltDirection};
    use types::ceres_shaft::ShaftView;

    let played = state(Vec::new());
    let after = played.samus.movement;
    let anchor = Pair {
        x: std::num::Wrapping(0),
        y: std::num::Wrapping(0),
    };
    let shaft = |locked| crate::production::played::shaft::EscapeShaft {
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
        effects: crate::production::played::shaft::ShaftEffects::default(),
        locked,
    };
    for (locked, moved_by) in [
        (ElevatorAtStart::Unlocked, hud::MovedBy::Player),
        (ElevatorAtStart::Locked, hud::MovedBy::Elevator),
    ] {
        let station = played.station.clone();
        let locked_room = State {
            station: super::super::station::State {
                escape_shaft: Some(shaft(locked)),
                ..station
            },
            ..played.clone()
        };
        assert_eq!(inputs_after(&locked_room, &after).moved_by, moved_by);
    }
}

fn hud_frame_of(played: &State, hud: HudFrame) -> Option<super::super::Fault> {
    let samus = played.samus.movement;
    played
        .hud_frame(
            super::HudTurn {
                clock: clock(),
                supplies: session::progress::Progress::default().inventory.supplies,
                hud,
                after: post_move(played, &samus),
            },
            &content(),
            &rules(),
        )
        .err()
}

fn selected() -> hud::Selection {
    hud::Selection::Item(hud::Selectable::Ammo(hud::Ammo::Missiles))
}

#[test]
fn a_frame_with_a_selection_a_drop_could_clear_is_refused() {
    let played = state(Vec::new());
    assert_eq!(hud_frame_of(&played, hud_frame()), None);
    let shown = played.hud;
    let selecting = State {
        hud: hud::HudState {
            selection: selected(),
            ..shown
        },
        ..played
    };
    assert_eq!(
        hud_frame_of(&selecting, hud_frame()),
        Some(super::super::Fault::HudInput(UnproducedInput::Drop))
    );
}

#[test]
fn a_frame_with_the_grapple_beam_on_is_refused() {
    let played = state(Vec::new());
    let mut hud = hud_frame();
    hud.stock_at_start.equipped.insert(types::Item::GrappleBeam);
    assert_eq!(
        hud_frame_of(&played, hud),
        Some(super::super::Fault::HudInput(UnproducedInput::GrappleBeam))
    );
}

#[test]
fn the_escape_restores_the_same_run_with_the_receivers_display_content_and_rules() {
    let room = state(Vec::new());
    let progress = loaded_progress(
        &session::progress::Progress::default(),
        room.passage.room.area,
    );
    let carried = room.escape_hud(&progress, ordinary());
    let original = carried.content(&content(), &rules());
    let base = content();
    let assets = super::super::Content {
        hud: hud::HudPictures {
            blank: hud::Picture::new(3).unwrap(),
            ..base.hud
        },
        ..base
    };
    let defaults = rules();
    let receiving = super::super::Rules {
        hud: hud::Rules {
            samus_blink: hud::Alternation { frames_each_way: 4 },
            ..defaults.hud
        },
        ..defaults
    };
    let restored = carried.content(&assets, &receiving);
    assert_ne!(original.pictures, restored.pictures);
    assert_ne!(original.rules, restored.rules);
    assert_eq!(restored.rules, receiving.hud);
    assert_eq!(restored.pictures, assets.hud);
    assert_eq!(restored.stock, original.stock);
    assert_eq!(restored.room, original.room);
    assert_eq!(restored.map_collected, original.map_collected);
}

#[test]
fn locked_hud_takes_stock_and_the_current_map_from_live_progress() {
    use session::progress::Progress;
    use types::supplies::Ammo;

    let room = state(Vec::new());
    let blank = Progress::default();
    let empty = room
        .escape_hud(&blank, ordinary())
        .content(&content(), &rules());
    assert_eq!(empty.map_collected, hud::AreaMap::Uncollected);
    assert_eq!(empty.stock, hud_frame().stock_at_start);
    let progress = loaded_progress(&blank, room.passage.room.area);
    let loaded = room
        .escape_hud(&progress, ordinary())
        .content(&content(), &rules());
    assert_eq!(loaded.map_collected, hud::AreaMap::Collected);
    assert_eq!(loaded.stock.counts[Ammo::Missiles], 3);
    assert_eq!(loaded.stock.equipped, progress.inventory.items_switched_on);
}

fn loaded_progress(
    blank: &session::progress::Progress,
    area: types::Area,
) -> session::progress::Progress {
    use session::progress::{Inventory, MapStatus, Progress};
    use types::supplies::{Ammo, Stock, Supplies};
    let missiles = |ammo: Ammo, stock: Stock| {
        if ammo == Ammo::Missiles {
            Stock { count: 3, ..stock }
        } else {
            stock
        }
    };
    let downloaded = |at: types::Area, status: MapStatus| {
        if at == area {
            MapStatus::Downloaded
        } else {
            status
        }
    };
    let inventory = blank.inventory;
    let supplies = inventory.supplies;
    let rest = blank.clone();
    Progress {
        inventory: Inventory {
            items_switched_on: types::set_of([types::Item::VariaSuit]),
            supplies: Supplies {
                ammunition: supplies.ammunition.map(missiles),
                ..supplies
            },
            ..inventory
        },
        maps: blank.maps.map(downloaded),
        ..rest
    }
}

#[test]
fn the_locked_hud_refuses_a_frame_with_a_selection() {
    use crate::production::blackout::Fault;
    let content = content();
    let prepare = |played: &State| {
        let mut locked = played.locked_hud();
        let assets = played
            .escape_hud(&session::progress::Progress::default(), ordinary())
            .content(&content, &rules());
        locked
            .prepare(
                &assets,
                &locked_bar(),
                &mut crate::state::video::NmiBatch::default(),
            )
            .err()
    };
    let played = state(Vec::new());
    assert_eq!(prepare(&played), None);
    let shown = played.hud;
    let selecting = State {
        hud: hud::HudState {
            selection: selected(),
            ..shown
        },
        ..played
    };
    assert_eq!(
        prepare(&selecting),
        Some(Fault::HudInput(UnproducedInput::Drop))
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
