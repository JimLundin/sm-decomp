use super::{
    Fault, HudFrame, Inputs, Outputs, Passing, State, SupplementaryFixture, UnproducedInput, clock,
    doors_at, figure, hud_frame, inputs, passage, passing, rules, state, supplementary_fixture,
};
use crate::production::played::Frame;
use crate::production::tests::{fixtures, terrain_cells};
use crate::production::{
    AdmissionFault, Production, ProductionFault, RoomAdmission, RoomSnapshot, SceneFrame,
    SceneOutputs, Unsupported,
};
use ::camera::{RememberedPosition, ViewPosition};
use actors::shaft::pad::PadAndCover;
use core::num::Wrapping;
use data::assets::art::Tile;
use rooms::loader::{RoomPlan, VersionPlan};
use session::progress::Progress;
use tilemap::{Place, Placement, Run, ScreenChange, ScreensAtStart, Touched};
use types::Pair;
use types::ScreenKind::{Closed, Open, Short};
use types::{Parts, Position, ScreenKind, px};

fn at(x: u16, y: u16) -> Position {
    Pair {
        x: px(Wrapping(x)),
        y: px(Wrapping(y)),
    }
}

struct ScrollRoom {
    layout: ScreenLayout,
    lower_threshold: u16,
    her_y: u16,
    view_top: u16,
}

enum ScreenLayout {
    WithContact,
    Carried,
}

struct GridExtent {
    width: u8,
    cells: usize,
}

impl GridExtent {
    fn air(self) -> tilemap::RoomCells {
        terrain_cells(
            self.width,
            Vec::from_iter(std::iter::repeat_n(
                types::room_cell::CellKind::Air,
                self.cells,
            )),
        )
    }
}

const WITH_TOUCH: ScrollRoom = ScrollRoom {
    layout: ScreenLayout::WithContact,
    lower_threshold: 106,
    her_y: 355,
    view_top: 240,
};

const CARRIED: ScrollRoom = ScrollRoom {
    layout: ScreenLayout::Carried,
    lower_threshold: 104,
    her_y: 353,
    view_top: 250,
};

fn admission(shape: &ScrollRoom) -> RoomAdmission {
    let width: u8 = match shape.layout {
        ScreenLayout::WithContact => 2,
        ScreenLayout::Carried => 1,
    };
    let SupplementaryFixture { room, content, .. } = supplementary_fixture(None);
    let mut plans = content.loader.into_plans();
    let id = room.passage.room.id;
    let plan = plans.rooms.remove(&id).unwrap();
    let cell_width = width.strict_mul(16);
    let cells = GridExtent {
        width: cell_width,
        cells: usize::from(cell_width) * 32,
    }
    .air();
    let version = shaped_version(shape, cells, plan.usual);
    let _ = plans.rooms.insert(
        id,
        RoomPlan {
            size: Pair { x: width, y: 2 },
            heights: ::camera::Heights {
                while_not_rising: Wrapping(shape.lower_threshold),
                while_rising: Wrapping(150),
            },
            usual: version,
            ..plan
        },
    );
    let prepared = super::Content {
        loader: plans.prepare(),
        ..content
    };
    RoomAdmission::new(prepared, rules()).unwrap()
}

fn shaped_version(
    shape: &ScrollRoom,
    cells: tilemap::RoomCells,
    usual: VersionPlan,
) -> VersionPlan {
    match shape.layout {
        ScreenLayout::WithContact => VersionPlan {
            cells,
            screens: ScreensAtStart::Preset(Vec::from([Open, Short, Closed, Short])),
            placements: usual
                .placements
                .into_iter()
                .chain([Placement::Scroll {
                    cell: Pair { x: 7, y: 23 },
                    changes: Vec::from([ScreenChange {
                        screen: Pair { x: 0, y: 1 },
                        becomes: Open,
                    }]),
                }])
                .collect(),
            ..usual
        },
        ScreenLayout::Carried => VersionPlan {
            cells,
            screens: ScreensAtStart::Preset(Vec::from([Open, Open])),
            ..usual
        },
    }
}

fn start() -> RoomSnapshot {
    RoomSnapshot {
        room: state(Vec::new()),
        video: Box::default(),
        cartridge: None,
        clock: clock(),
        progress: Progress::default(),
    }
}

fn falling_at(room: &State, her: Position) -> player::State {
    let movement = fixtures::samus();
    let vertical = movement.vertical;
    player::State {
        movement: player::movement::Samus {
            position: her,
            vertical: player::movement::Vertical {
                speed: px(Wrapping(5)),
                ..vertical
            },
            ..movement
        },
        figure: figure(),
        ..room.samus
    }
}

fn install(snapshot: RoomSnapshot, shape: &ScrollRoom) -> Production {
    let entry = admission(shape);
    let RoomSnapshot {
        mut room,
        mut video,
        cartridge,
        clock,
        progress,
    } = snapshot;
    room.load_seeded(
        types::DoorwayId(0),
        super::super::passage::Seeded {
            room_video: &mut video,
            clock,
            progress: &progress,
            content: entry.content(),
            rules: entry.rules(),
        },
    )
    .unwrap();
    entry
        .admit(RoomSnapshot {
            room: falling_into(room, shape),
            video,
            cartridge,
            clock,
            progress,
        })
        .unwrap()
}

fn falling_into(room: State, shape: &ScrollRoom) -> State {
    let her = at(128, shape.her_y);
    let samus = falling_at(&room, her);
    let loaded_station = room.station;
    let station = super::super::station::State {
        pad_and_cover: crate::production::shaft::GONE,
        ..loaded_station
    };
    let view = ViewPosition(at(0, shape.view_top));
    State {
        samus,
        station,
        camera: ::camera::Camera::initialise(view, RememberedPosition(her)),
        exposure: ::camera::ExposureState::filled(view),
        ..room
    }
}

fn room_turn(
    game: &mut Production,
    inputs: &Inputs,
    hud: &HudFrame,
    blocks: Run,
) -> Result<Option<SceneOutputs>, ProductionFault> {
    let base = passing();
    let admitted = base.admitted;
    let passing = Passing {
        admitted: passage::Admitted { blocks, ..admitted },
        ..base
    };
    let frame = Frame {
        inputs,
        hud,
        passing: &passing,
    };
    game.advance(SceneFrame::Played(frame.into()).into())
        .map(|outputs| outputs.scene)
}

fn advance(game: &mut Production, blocks: Run) -> Outputs {
    room_turn(
        game,
        &inputs(types::Buttons::default()),
        &hud_frame(),
        blocks,
    )
    .unwrap()
    .and_then(SceneOutputs::played)
    .expect("expected room turn")
    .room
}

fn current(game: &Production) -> &State {
    game.state()
        .mode
        .as_ref()
        .and_then(crate::ModeState::played)
        .expect("room play")
}

fn check(game: &Production, third: ScreenKind, corner: Position, reservations: usize) {
    let room = current(game);
    let blocks = &room.passage.room.blocks;
    assert_eq!(room.camera.position(), corner);
    assert_eq!(blocks.screens.kinds[2], third);
    assert_eq!(
        blocks
            .places
            .0
            .iter()
            .filter(|p| matches!(p, Place::HeldUntilRun))
            .count(),
        reservations
    );
    assert_eq!(
        blocks
            .places
            .0
            .iter()
            .filter(|p| matches!(p, Place::Scroll(s) if s.touched == Touched::Yes))
            .count(),
        reservations
    );
}

fn smaller(game: Production, kind: ScreenKind, top: u16) {
    let mut carried = install(RoomAdmission::into_room(game).unwrap(), &CARRIED);
    let _ = advance(&mut carried, Run::Runs);
    check(&carried, kind, at(0, top), 0);
}

fn touched_corner(game: &Production) -> Pair<i32> {
    use crate::intent::on_screen;
    let front = game.video().unwrap().batch.registers.scroll[0];
    Pair {
        x: on_screen(112, front.x),
        y: on_screen(368, front.y),
    }
}

#[test]
fn a_downward_contact_changes_this_view_and_the_next_room() {
    let mut game = install(start(), &WITH_TOUCH);
    let movement = advance(&mut game, Run::Runs).movement.unwrap();
    let touch = movement.reached_touches().into_iter().next().unwrap();
    assert_eq!(touch.cell, Pair { x: 7, y: 23 });
    assert_eq!(touch.way, types::Way::Move(types::Heading::Down));
    assert_eq!(current(&game).camera.seen(), at(128, 360));
    check(&game, Open, at(0, 246), 0);
    assert_eq!(touched_corner(&game), Pair { x: 112, y: 122 });
    smaller(game, Open, 254);
}

fn held_on_pad(snapshot: RoomSnapshot, entry: &RoomAdmission) -> RoomSnapshot {
    let RoomSnapshot { room, .. } = snapshot;
    let pos = room.samus.movement.position;
    let arrival = PadAndCover::arrival(
        Pair {
            x: pos.x.pixel(),
            y: pos.y.pixel(),
        },
        &entry.rules().ceres,
    )
    .pad_and_cover;
    let station = room.station;
    RoomSnapshot {
        room: State {
            station: crate::production::played::station::State {
                pad_and_cover: arrival,
                ..station
            },
            ..room
        },
        ..snapshot
    }
}

#[test]
fn a_restored_scroll_can_open_while_the_pad_holds_her() {
    struct ScrollAfterRestore {
        opportunity: Run,
        kind: ScreenKind,
        corner: Position,
        reservations: usize,
        next_room_top: u16,
    }

    let mut game = install(start(), &WITH_TOUCH);
    let _ = advance(&mut game, Run::Paused);
    check(&game, Closed, at(3, 238), 1);
    assert_eq!(touched_corner(&game), Pair { x: 109, y: 130 });
    let saved = game.save().unwrap();
    drop(game);
    let entry = admission(&WITH_TOUCH);
    for case in [
        ScrollAfterRestore {
            opportunity: Run::Paused,
            kind: Closed,
            corner: at(6, 235),
            reservations: 1,
            next_room_top: 248,
        },
        ScrollAfterRestore {
            opportunity: Run::Runs,
            kind: Open,
            corner: at(3, 238),
            reservations: 0,
            next_room_top: 254,
        },
    ] {
        let snapshot = held_on_pad(entry.restore(&saved).unwrap(), &entry);
        let mut restored = entry.admit(snapshot).unwrap();
        assert_eq!(advance(&mut restored, case.opportunity).movement, None);
        check(&restored, case.kind, case.corner, case.reservations);
        smaller(restored, case.kind, case.next_room_top);
    }
}

#[test]
fn room_entry_and_restore_require_the_grid_to_span_the_same_screens_as_the_camera() {
    let entry = admission(&WITH_TOUCH);
    let game = install(start(), &WITH_TOUCH);
    let valid = game.save().unwrap();
    for extent in [
        GridExtent {
            width: 16,
            cells: 256,
        },
        GridExtent {
            width: 16,
            cells: 1024,
        },
        GridExtent {
            width: 32,
            cells: 512,
        },
    ] {
        let snapshot = entry.restore(&valid).unwrap();
        let mismatched = with_room_blocks(snapshot, ScrollBlocks::Grid(extent));
        rejected(
            &entry,
            mismatched,
            &AdmissionFault::Played(Fault::CameraTurn),
        );
    }
    let mut restored = entry.admit(entry.restore(&valid).unwrap()).unwrap();
    assert_eq!(restored.save().unwrap(), valid);
    let _ = advance(&mut restored, Run::Runs);
}

fn invalid_snapshot(
    entry: &RoomAdmission,
    snapshot: RoomSnapshot,
    reason: tilemap::ScrollUnsupported,
) {
    let expected =
        AdmissionFault::Played(Fault::Blocks(tilemap::ScrollRefusal::Unsupported(reason)));
    rejected(entry, snapshot, &expected);
}

fn rejected(entry: &RoomAdmission, snapshot: RoomSnapshot, expected: &AdmissionFault) {
    let RoomSnapshot {
        room: state,
        video,
        cartridge,
        clock,
        progress,
    } = &snapshot;
    let saved = entry
        .save((state, video, cartridge.as_deref(), *clock, progress))
        .unwrap();
    assert_eq!(&entry.restore(&saved).unwrap_err(), expected);
    assert_eq!(&entry.admit(snapshot).unwrap_err(), expected);
}

enum ScrollBlocks {
    Grid(GridExtent),
    Place { before: Place, after: Place },
}

fn with_room_blocks(snapshot: RoomSnapshot, change: ScrollBlocks) -> RoomSnapshot {
    let RoomSnapshot { room, .. } = snapshot;
    let State { passage, .. } = room;
    let passage::State { room: loaded, .. } = passage;
    let passage::Room { blocks, .. } = loaded;
    RoomSnapshot {
        room: State {
            passage: passage::State {
                room: passage::Room {
                    blocks: match change {
                        ScrollBlocks::Grid(extent) => tilemap::State {
                            cells: extent.air(),
                            places: tilemap::Places::default(),
                            ..blocks
                        },
                        ScrollBlocks::Place { before, after } => tilemap::State {
                            places: replace_first_place(blocks.places, &before, &after),
                            ..blocks
                        },
                    },
                    ..loaded
                },
                ..passage
            },
            ..room
        },
        ..snapshot
    }
}

fn replace_first_place(places: tilemap::Places, before: &Place, after: &Place) -> tilemap::Places {
    let index = places
        .iter()
        .position(|place| place == before)
        .expect("expected scroll fixture placement");
    let changed: Vec<Place> = Vec::from(places)
        .into_iter()
        .enumerate()
        .map(|(slot, place)| if slot == index { after.clone() } else { place })
        .collect();
    tilemap::Places::try_from(changed).unwrap()
}

#[test]
fn room_entry_and_restore_reject_an_untouched_stand_in_cycle() {
    use tilemap::ScrollUnsupported;
    use types::room_cell::StandInWay;

    let entry = admission(&WITH_TOUCH);
    let game = install(start(), &WITH_TOUCH);
    let mut cycle = RoomAdmission::into_room(game).unwrap();
    let origin = Pair { x: 0, y: 22 };
    let RoomSnapshot {
        room: cycle_room, ..
    } = &mut cycle;
    cycle_room
        .passage
        .room
        .blocks
        .start_placements(&[
            Placement::StandIn {
                cell: origin,
                way: StandInWay::Across,
                reach: 1,
            },
            Placement::StandIn {
                cell: Pair { x: 1, y: 22 },
                way: StandInWay::Across,
                reach: -1,
            },
        ])
        .unwrap();
    invalid_snapshot(&entry, cycle, ScrollUnsupported::StandInCycle(origin));
}

#[test]
fn room_entry_and_restore_reject_a_reservation_without_a_pending_scroll() {
    let entry = admission(&WITH_TOUCH);
    let game = install(start(), &WITH_TOUCH);
    let room = RoomAdmission::into_room(game).unwrap();
    let orphan = with_room_blocks(
        room,
        ScrollBlocks::Place {
            before: Place::Free,
            after: Place::HeldUntilRun,
        },
    );
    invalid_snapshot(&entry, orphan, tilemap::ScrollUnsupported::PendingPlacement);
}

#[test]
fn room_entry_and_restore_reject_missing_and_duplicate_pending_scroll_places() {
    use tilemap::ScrollUnsupported;

    let entry = admission(&WITH_TOUCH);
    let mut game = install(start(), &WITH_TOUCH);
    let _ = advance(&mut game, Run::Paused);
    let pending = RoomAdmission::into_room(game).unwrap();
    let scroll = pending
        .room
        .passage
        .room
        .blocks
        .places
        .iter()
        .find(|place| matches!(place, Place::Scroll(_)))
        .unwrap()
        .clone();
    let missing = with_room_blocks(
        pending,
        ScrollBlocks::Place {
            before: Place::HeldUntilRun,
            after: Place::Free,
        },
    );
    invalid_snapshot(&entry, missing.clone(), ScrollUnsupported::PendingPlacement);

    let duplicate = with_room_blocks(
        missing,
        ScrollBlocks::Place {
            before: Place::Free,
            after: scroll,
        },
    );
    invalid_snapshot(
        &entry,
        duplicate,
        ScrollUnsupported::DuplicatePlacement(Pair { x: 7, y: 23 }),
    );
}

fn played_refusal(outcome: &Result<Option<SceneOutputs>, ProductionFault>) -> Option<Fault> {
    match outcome {
        &Err(ProductionFault::Unsupported(Unsupported::Played(reason))) => Some(reason),
        _ => None,
    }
}

fn refused(game: &mut Production, inputs: &Inputs, hud: &HudFrame) -> Fault {
    let before = game.save().unwrap();
    let reason =
        played_refusal(&room_turn(game, inputs, hud, Run::Runs)).expect("expected a room refusal");
    assert_eq!(game.save().unwrap(), before);
    reason
}

#[test]
fn refused_player_inputs_preserve_the_turn_and_an_ordinary_retry_still_touches() {
    use play::ScrollPlayerUnsupported::{ScrewAttack, SpeedBooster};
    let mut game = install(start(), &WITH_TOUCH);
    for (item, reason) in [
        (types::Item::ScrewAttack, ScrewAttack),
        (types::Item::SpeedBooster, SpeedBooster),
    ] {
        let input = Inputs {
            items: types::set_of([item]).into(),
            ..inputs(types::Buttons::default())
        };
        assert_eq!(
            refused(&mut game, &input, &hud_frame()),
            Fault::ScrollPlayer(reason)
        );
    }
    let mut hud = hud_frame();
    hud.stock_at_start.equipped.insert(types::Item::GrappleBeam);
    assert_eq!(
        refused(&mut game, &inputs(types::Buttons::default()), &hud),
        Fault::HudInput(UnproducedInput::GrappleBeam)
    );
    check(&game, Closed, at(0, 240), 0);
    let _ = advance(&mut game, Run::Runs);
    check(&game, Open, at(0, 246), 0);
}

#[test]
fn a_large_inside_sample_is_refused_before_it_can_alias_room_cells() {
    let mut snapshot = RoomAdmission::into_room(install(start(), &WITH_TOUCH)).unwrap();
    let RoomSnapshot { room, .. } = &mut snapshot;
    room.samus.movement.place(at(4096, 355));
    let mut game = admission(&WITH_TOUCH).admit(snapshot).unwrap();
    let reason = refused(&mut game, &inputs(types::Buttons::default()), &hud_frame());
    let cell = types::GridCell::new(256, 23).unwrap();
    let span = types::Span {
        first: cell,
        way: types::SpanWay::Right,
        length: types::SpanLength::new(1).unwrap(),
    };
    assert_eq!(
        reason,
        Fault::Player(player::Unplayed::Refused(player::movement::Refused {
            question: player::movement::Question::Span { span, cell },
            reason: tilemap::MotionRefusal::OutsideInsidePoint(cell),
        })),
        "unexpected refusal"
    );
}

#[test]
fn a_passage_refuses_a_grid_smaller_than_its_destination_before_replacing_the_room() {
    let installed = RoomAdmission::into_room(install(start(), &WITH_TOUCH)).unwrap();
    let id = installed.room.passage.room.id;
    let snapshot = with_building_doors(installed);
    let entry = admission(&WITH_TOUCH);
    let prepared = smaller_grid(entry.content().clone(), id);
    let inconsistent = RoomAdmission::new(prepared, entry.rules().clone()).unwrap();
    let mut live = inconsistent.admit(snapshot).unwrap();
    let source = live.save().unwrap();
    assert_eq!(
        live.restore_from(&source).err(),
        None,
        "source is restorable"
    );
    assert_eq!(
        refused(&mut live, &inputs(types::Buttons::default()), &hud_frame()),
        Fault::CameraTurn,
    );
    assert_eq!(live.restore_from(&source).err(), None, "source restores");
}

fn with_building_doors(installed: RoomSnapshot) -> RoomSnapshot {
    let room = installed.room;
    let passage = room.passage;
    RoomSnapshot {
        room: State {
            passage: passage::State {
                doors: doors_at(rooms::doors::Phase::BUILDING),
                ..passage
            },
            ..room
        },
        ..installed
    }
}

fn smaller_grid(content: super::Content, id: rooms::loader::RoomId) -> super::Content {
    let mut plans = content.loader.into_plans();
    let plan = plans.rooms.remove(&id).unwrap();
    let usual = plan.usual;
    let _ = plans.rooms.insert(
        id,
        RoomPlan {
            usual: VersionPlan {
                cells: GridExtent {
                    width: 16,
                    cells: 256,
                }
                .air(),
                placements: Vec::new(),
                ..usual
            },
            ..plan
        },
    );
    let mut prepared = super::Content {
        loader: plans.prepare(),
        ..content
    };
    prepared
        .rooms
        .tilesets
        .sets
        .push(data::assets::tilesets::Tileset {
            sheet: data::assets::art::TileSheet(Vec::from_iter(std::iter::repeat_n(
                Tile(std::array::repeat(std::array::repeat(1))),
                192,
            ))),
            ..data::assets::tilesets::Tileset::default()
        });
    prepared
}
