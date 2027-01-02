#![cfg(test)]

mod live;

use super::geometry;
use super::movement::{self, Button, JumpPress, MovementTurn, Pad};
use core::num::Wrapping;
use data::assets::{Rooms, world};
use game::production::{played::passage, room_loading, world::MovementWorld};
use player::pose::{Action, Body};
use rooms::loader::RoomId;
use serde::Deserialize;
use types::DoorwayId;
use types::{Cell, Facing, Fixed, Heading, Pair, Parts, Position, Touch};
use vector_file::NonEmpty;

#[derive(Deserialize)]
pub(crate) struct DoorCase {
    id: String,
    size: [u16; 2],
    version: HallVersion,
    placements: Vec<Placement>,
    arrivals: Vec<Arrival>,
    approaches: Vec<Approach>,
    movement: Motion,
    contacts: NonEmpty<Contact>,
    stage: NonEmpty<Stage>,
}

#[derive(Deserialize)]
struct Motion {
    speed_x: Fixed,
    facing: Facing,
    pad: Vec<Button>,
    #[serde(default)]
    pressed: Vec<Button>,
    jump_pressed: JumpPress,
}

#[derive(Deserialize)]
struct Placement {
    key: usize,
    version: HallVersion,
    footprint: Vec<[u16; 2]>,
    exit: Exit,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Exit {
    To(u16),
    NoPassage(PassageOutcome),
}

impl Exit {
    fn door(&self) -> world::Door {
        match self {
            &Self::To(id) => world::Door::To(DoorwayId(id)),
            Self::NoPassage(PassageOutcome::NoPassage) => world::Door::Nowhere,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum HallVersion {
    HallOpen,
    HallClosed,
}

#[derive(Deserialize)]
struct Arrival {
    doorway: u16,
    room: String,
    position: [u16; 2],
    way: Heading,
}

#[derive(Deserialize)]
struct Approach {
    name: String,
    position: [u16; 2],
    body: Body,
    action: Action,
    radius: [u16; 2],
}

#[derive(Deserialize)]
enum CheckpointSave {
    Saved,
}

#[derive(Deserialize)]
enum CheckpointRestore {
    Requested,
}

#[derive(Deserialize)]
struct Stage {
    redirect: Option<Redirect>,
    seal: Option<[u16; 2]>,
    save: Option<CheckpointSave>,
    restore: Option<CheckpointRestore>,
    unseal: Option<[u16; 2]>,
    fresh: Option<Fresh>,
    contacts: Option<NonEmpty<Contact>>,
    transition: NonEmpty<Transition>,
}

#[derive(Deserialize)]
struct Fresh {
    contacts: NonEmpty<Contact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contact {
    at: [u16; 2],
    block: Material,
    exit: Option<DoorwayId>,
}

#[derive(Clone, Copy, Deserialize)]
enum Material {
    Air,
    Solid,
}

#[derive(Deserialize)]
struct Redirect {
    key: usize,
    exit: u16,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum PassageOutcome {
    NoPassage,
}

#[derive(Deserialize)]
struct Transition {
    approach: String,
    reached: Vec<[u16; 2]>,
    doorway: Option<u16>,
    room: Option<String>,
    position: Option<[u16; 2]>,
    travel: Option<Heading>,
    passage: Option<PassageOutcome>,
}

fn position([x, y]: [u16; 2]) -> Position {
    Pair {
        x: types::fixed(Wrapping(x), 0),
        y: types::fixed(Wrapping(y), 0),
    }
}

fn cell([x, y]: [u16; 2]) -> Cell {
    Cell { x, y }
}

fn check_reversed_contacts(
    scene: &rooms::doors::Scene,
    &input: &rooms::doors::Inputs<'_>,
    rules: &rooms::doors::Rules,
) {
    let reached: Vec<Touch> = input.play.reached.iter().copied().rev().collect();
    let play = input.play;
    let door_inputs = rooms::doors::Inputs {
        play: rooms::doors::FrameOfPlay {
            reached: &reached,
            ..play
        },
        ..input
    };
    let output = rooms::doors::Doors::Play.step(scene.clone(), &door_inputs, rules);
    assert_eq!(
        output.doors().doorway(),
        Some(types::DoorwayId(73)),
        "reversed reaches must still start a passage"
    );
}

impl DoorCase {
    fn rooms(&self, rooms: Rooms, redirect: Option<&Redirect>) -> Rooms {
        let [w, h] = self.size;
        let base = super::authored_room(&rooms, w, h);
        let conditional = base
            .conditional
            .iter()
            .cloned()
            .chain([world::Conditional {
                condition: world::Condition::EnteredBy(super::ENTRY),
                version: base.default.clone(),
            }])
            .collect();
        let source = world::Room {
            conditional,
            doors: self.placed_doors(redirect),
            ..base
        };
        let targets = (0..self.arrivals.len())
            .map(|i| world::RoomRow {
                key: arrival_room(i),
                value: world::Room {
                    name: format!("arrival {i}"),
                    conditional: Vec::new(),
                    doors: Vec::new(),
                    default: source.default.clone(),
                    ..source
                },
            })
            .collect();
        let exits = self
            .arrivals
            .iter()
            .enumerate()
            .map(|(i, a)| a.doorway(arrival_room(i)))
            .collect();
        super::install(rooms, source, targets, exits)
    }

    fn placed_doors(&self, redirect: Option<&Redirect>) -> Vec<world::PlacedDoor> {
        use HallVersion::{HallClosed, HallOpen};
        let n = self
            .placements
            .iter()
            .map(|p| p.key)
            .max()
            .unwrap()
            .checked_add(1)
            .unwrap();
        let versions = match self.version {
            HallOpen => [HallOpen, HallClosed],
            HallClosed => [HallClosed, HallOpen],
        };
        (0..n)
            .map(|key| self.placed_door(key, versions, redirect))
            .collect()
    }

    fn placed_door(
        &self,
        key: usize,
        versions: [HallVersion; 2],
        redirect: Option<&Redirect>,
    ) -> world::PlacedDoor {
        let placements = self.placements.iter().filter(|p| p.key == key);
        let exit = redirect
            .filter(|r| r.key == key)
            .map(|r| world::Door::To(DoorwayId(r.exit)))
            .or_else(|| placements.clone().next_back().map(|p| p.exit.door()))
            .unwrap_or(world::Door::Nowhere);
        world::PlacedDoor {
            exit,
            footprint: placements.flat_map(|p| p.cells(versions)).collect(),
        }
    }

    fn check_contacts(rooms: &Rooms, live: &passage::Room, expected: &NonEmpty<Contact>) {
        use types::{Block, GridCell, Span, World};
        let marked = room_loading::door_cells(
            &super::loader(rooms).unwrap(),
            live.id,
            &live.blocks.cells,
            &live.content,
        )
        .unwrap();
        for &Contact {
            at: [x, y],
            block: material,
            exit,
        } in expected
        {
            let at = GridCell::new(x, y).unwrap();
            let block = geometry(live)
                .room()
                .span_cell(Span::one(at), 0)
                .unwrap()
                .block;
            assert_eq!(
                block,
                match material {
                    Material::Air => Block::Air,
                    Material::Solid => Block::Solid,
                }
            );
            let through = marked
                .iter()
                .find(|d| d.cell == Cell { x, y })
                .and_then(|d| match d.leads {
                    rooms::doors::Leads::Doorway { doorway, .. } => Some(doorway),
                    rooms::doors::Leads::Nowhere => None,
                });
            assert_eq!(through, exit);
        }
    }

    fn is_placed_at(&self, point: [u16; 2]) -> bool {
        self.placements
            .iter()
            .any(|p| p.version == self.version && p.footprint.contains(&point))
    }

    fn observe(
        &self,
        progress: &Progress,
        program: &actors::door::DoorProgram,
        expected: &Transition,
    ) -> Vec<rooms::doors::Exports> {
        let Progress { rooms, live, .. } = progress;
        let approach = self
            .approaches
            .iter()
            .find(|a| a.name == expected.approach)
            .unwrap();
        let MovementTurn { samus, reached } = approach.travel(&geometry(live), &self.movement);
        self.check_touches(&reached, expected, &approach.name);
        let marked = marked_doors(progress);
        let inputs = played_inputs(&reached, &marked, progress);
        let scene = start_scene(samus.position);
        let rules = rooms::doors::Rules::default();
        let start = rooms::doors::Doors::Play.step(scene.clone(), &inputs, &rules);
        let Some(id) = expected.doorway else {
            return no_passage(expected, start);
        };
        let through = types::DoorwayId(id);
        assert_eq!(start.doors().doorway(), Some(through), "no passage");
        if approach.name == "Both" {
            check_reversed_contacts(&scene, &inputs, &rules);
        }
        let arrival = room_loading::arrival(&rooms.world, through).unwrap();
        assert_eq!(Some(arrival.way), expected.travel);
        let passage = rooms::doors::Inputs {
            doorway: Some(arrival),
            ..inputs
        };
        let step = PassageStep {
            inputs: &passage,
            rules: &rules,
        };
        let walk = Walk::through(rooms, program, start, step);
        self.follow(walk, expected, step)
    }

    fn check_touches(&self, reached: &[Touch], expected: &Transition, approach: &str) {
        let contacts: Vec<&Touch> = reached
            .iter()
            .filter(|touch| self.is_placed_at([touch.cell.x, touch.cell.y]))
            .collect();
        let positions = Vec::from_iter(contacts.iter().map(|touch| [touch.cell.x, touch.cell.y]));
        assert_eq!(positions, expected.reached, "{approach}");
        assert_eq!(
            contacts
                .iter()
                .position(|touch| touch.way != types::Way::Move(Heading::Right)),
            None,
            "every contact moves right"
        );
    }

    fn follow(
        &self,
        walk: Walk,
        expected: &Transition,
        step: PassageStep<'_>,
    ) -> Vec<rooms::doors::Exports> {
        let Walk {
            walked,
            cut,
            room: RoomId(room),
        } = walk;
        let target = usize::from(room);
        let arrival = self
            .arrivals
            .get(target)
            .expect("the loaded room has an authored arrival");
        assert_eq!(Some(&arrival.room), expected.room.as_ref());
        check_spawn(&cut.scene, expected);
        let next = step.next(&cut);
        assert_eq!(
            ahead(expected.travel.unwrap(), cut.scene.samus, next.scene.samus),
            core::cmp::Ordering::Less
        );
        walked.into_iter().chain([cut, next]).collect()
    }
}

struct Walk {
    walked: Vec<rooms::doors::Exports>,
    cut: rooms::doors::Exports,
    room: RoomId,
}

impl Walk {
    fn through(
        rooms: &Rooms,
        program: &actors::door::DoorProgram,
        start: rooms::doors::Exports,
        step: PassageStep<'_>,
    ) -> Self {
        let walked: Vec<rooms::doors::Exports> = core::iter::successors(Some(start), |cut| {
            Some(cut)
                .filter(|&current| !is_placing(current))
                .map(|current| step.next(current))
        })
        .take(1025)
        .collect();
        assert_ne!(walked.len(), 1025, "passage did not place Samus");
        let cut = step.next(walked.last().unwrap());
        let loads: Vec<RoomId> = walked
            .iter()
            .skip(1)
            .chain([&cut])
            .filter_map(|walk| walk.report.load)
            .map(|id| super::load_through(rooms, program, id).unwrap().id)
            .collect();
        let &room = loads.last().unwrap();
        Self { walked, cut, room }
    }
}

fn check_spawn(scene: &rooms::doors::Scene, expected: &Transition) {
    let spawn = position(expected.position.unwrap());
    assert_eq!(scene.samus, spawn);
    assert_eq!(
        scene.seen,
        Pair {
            x: spawn.x.pixel(),
            y: spawn.y.pixel()
        }
    );
}

fn ahead(travel: Heading, from: Position, to: Position) -> core::cmp::Ordering {
    match travel {
        Heading::Left => to.x.cmp(&from.x),
        Heading::Up => to.y.cmp(&from.y),
        Heading::Right => from.x.cmp(&to.x),
        Heading::Down => from.y.cmp(&to.y),
    }
}

fn marked_doors(Progress { rooms, live, .. }: &Progress) -> Vec<rooms::doors::DoorCell> {
    room_loading::door_cells(
        &super::loader(rooms).unwrap(),
        live.id,
        &live.blocks.cells,
        &live.content,
    )
    .unwrap()
}

fn played_inputs<'a>(
    reached: &'a [Touch],
    marked: &'a [rooms::doors::DoorCell],
    Progress { rooms, live, .. }: &'a Progress,
) -> rooms::doors::Inputs<'a> {
    rooms::doors::Inputs {
        play: rooms::doors::FrameOfPlay {
            reached,
            door_cells: marked,
            here_dark: room_loading::items_dark(&rooms.world, live.id).unwrap(),
        },
        turn_ready: rooms::doors::PassageWork::Ready,
        contents: rooms::doors::ContentsProgress::BeforeSet,
        publishes: rooms::doors::PassagePublication::Publishes,
        sounds_sent: rooms::doors::PassageSounds::Sent,
        timer_running: rooms::doors::PassageTimer::Dormant,
        doorway: None,
        escape: rooms::doors::EscapeContext::NoEscape,
        groups: [rooms::doors::ColourGroup::Other; render::PALETTE_SLOTS],
        music_reply: &crate::replay::music_request::READY_IN_SILENCE,
        room_music: &live.music,
    }
}

#[derive(Clone, Copy)]
struct PassageStep<'a> {
    inputs: &'a rooms::doors::Inputs<'a>,
    rules: &'a rooms::doors::Rules,
}

impl PassageStep<'_> {
    fn next(self, cut: &rooms::doors::Exports) -> rooms::doors::Exports {
        cut.doors()
            .clone()
            .step(cut.scene.clone(), self.inputs, self.rules)
    }
}

fn start_scene(samus: Position) -> rooms::doors::Scene {
    rooms::doors::Scene {
        samus,
        seen: Pair {
            x: samus.x.pixel(),
            y: samus.y.pixel(),
        },
        camera: position([0, 0]),
        palettes: render::Palettes {
            current: render::Palette::BLACK,
            target: render::Palette::BLACK,
        },
    }
}

fn is_placing(cut: &rooms::doors::Exports) -> bool {
    matches!(
        cut.doors(),
        rooms::doors::Doors::Passing(rooms::doors::Passage {
            phase: rooms::doors::Phase::Arriving {
                placed: rooms::doors::ArrivalPlacement::Pending,
                ..
            },
            ..
        })
    )
}

fn arrival_room(index: usize) -> RoomId {
    RoomId(u16::try_from(index).unwrap())
}

impl Placement {
    fn cells(&self, versions: [HallVersion; 2]) -> Vec<world::DoorCellPlacement> {
        let version = versions
            .iter()
            .position(|&hall| hall == self.version)
            .unwrap();
        self.footprint
            .iter()
            .map(|&at| world::DoorCellPlacement {
                cell: cell(at),
                version,
                flag: types::room_cell::RoomMarkFlag::Clear,
            })
            .collect()
    }
}

impl Arrival {
    fn doorway(&self, id: RoomId) -> world::DoorwayRow {
        let door = super::doorway(DoorwayId(self.doorway), id, self.way);
        world::DoorwayRow {
            value: world::Doorway {
                arrival: world::Arrival {
                    spawn: Some(position(self.position)),
                    ..door.value.arrival
                },
                ..door.value
            },
            ..door
        }
    }
}

impl Approach {
    fn travel(&self, world: &MovementWorld, motion: &Motion) -> MovementTurn {
        let samus = self.samus(motion);
        let [x, y] = self.radius.map(Wrapping);
        let mut grounded = world.clone();
        grounded.set_enemies(Vec::from([self.support()]));
        movement::advance(
            samus,
            movement::PoseChange {
                radius: Pair { x, y },
                next: None,
            },
            motion.pad(),
            &grounded,
        )
    }

    fn samus(&self, motion: &Motion) -> player::movement::Samus {
        let start = player::movement::Samus::appears(position(self.position), motion.facing).samus;
        let start_pose = start.pose;
        let pose = player::pose::Pose {
            body: self.body,
            action: self.action,
            ..start_pose
        };
        let choices = player::movement::Choices::starting_in(pose);
        let way = if motion.speed_x.is_negative() {
            types::Side::Left
        } else {
            types::Side::Right
        };
        let start_run = start.run;
        player::movement::Samus {
            pose,
            choices,
            run: player::movement::Run {
                way,
                speed: motion.speed_x.size(),
                ..start_run
            },
            ..start
        }
    }

    fn support(&self) -> types::Hitbox {
        let [x, y] = self.position.map(Wrapping);
        let [half_width, half_height] = self.radius.map(Wrapping);
        let thickness = Wrapping(1);
        types::Hitbox {
            centre: Pair {
                x,
                y: y + half_height + thickness,
            },
            radius: Pair {
                x: half_width,
                y: thickness,
            },
        }
    }
}

fn replace(cells: &mut tilemap::RoomCells, point: Cell, kind: types::room_cell::CellKind) {
    let cell = cells.get(point).unwrap().clone();
    let _ = cells.replace(point, types::room_cell::RoomCell { kind, ..cell });
}

struct Progress {
    rooms: Rooms,
    live: passage::Room,
    checkpoint: Option<passage::RoomCheckpoint>,
    saved_cuts: Option<Vec<Vec<rooms::doors::Exports>>>,
}

impl Progress {
    fn stage(self, case: &DoorCase, program: &actors::door::DoorProgram, stage: &Stage) -> Self {
        self.redirected(case, program, stage.redirect.as_ref())
            .sealed(stage.seal, types::room_cell::CellKind::Solid)
            .saved(stage)
            .restored(program, stage)
            .sealed(stage.unseal, types::room_cell::CellKind::Door)
            .observed(case, program, stage)
    }

    fn redirected(
        self,
        case: &DoorCase,
        program: &actors::door::DoorProgram,
        redirect: Option<&Redirect>,
    ) -> Self {
        match redirect {
            Some(target) => {
                let rooms = case.rooms(self.rooms, Some(target));
                let live = super::load(&rooms, program).unwrap();
                Self {
                    rooms,
                    live,
                    ..self
                }
            }
            None => self,
        }
    }

    fn sealed(mut self, seal: Option<[u16; 2]>, kind: types::room_cell::CellKind) -> Self {
        if let Some(at) = seal {
            replace(&mut self.live.blocks.cells, cell(at), kind);
        }
        self
    }

    fn saved(self, stage: &Stage) -> Self {
        let checkpoint = match stage.save {
            Some(_) => Some(self.live.checkpoint().unwrap()),
            None => self.checkpoint,
        };
        Self { checkpoint, ..self }
    }

    fn restored(self, program: &actors::door::DoorProgram, stage: &Stage) -> Self {
        match stage.restore {
            Some(_) => {
                let mut fresh = super::load(&self.rooms, program).unwrap();
                let contacts = &stage.fresh.as_ref().unwrap().contacts;
                DoorCase::check_contacts(&self.rooms, &fresh, contacts);
                assert!(
                    fresh.blocks.cells != self.live.blocks.cells,
                    "a fresh load differs from the live room"
                );
                fresh.restore(self.checkpoint.as_ref().unwrap()).unwrap();
                assert!(
                    fresh.blocks.cells == self.live.blocks.cells,
                    "the checkpoint restores the live room"
                );
                Self {
                    live: fresh,
                    ..self
                }
            }
            None => self,
        }
    }

    fn observed(self, case: &DoorCase, program: &actors::door::DoorProgram, stage: &Stage) -> Self {
        if let Some(contacts) = &stage.contacts {
            DoorCase::check_contacts(&self.rooms, &self.live, contacts);
        }
        let cuts: Vec<Vec<rooms::doors::Exports>> = stage
            .transition
            .iter()
            .map(|expected| case.observe(&self, program, expected))
            .collect();
        if stage.restore.is_some() {
            assert_eq!(self.saved_cuts.as_ref(), Some(&cuts));
        }
        let saved_cuts = match stage.save {
            Some(_) => Some(cuts),
            None => self.saved_cuts,
        };
        Self { saved_cuts, ..self }
    }
}

pub(crate) fn run(case: &DoorCase) {
    let assets = super::assets();
    let program = &assets.looks.door_program;
    let rooms = case.rooms(assets.rooms, None);
    let live = super::load(&rooms, program).unwrap();
    DoorCase::check_contacts(&rooms, &live, &case.contacts);
    let start = Progress {
        rooms,
        live,
        checkpoint: None,
        saved_cuts: None,
    };
    let _ = case
        .stage
        .iter()
        .fold(start, |state, stage| state.stage(case, program, stage));
}

pub(crate) fn run_live(case: &DoorCase) {
    live::run(case);
}

impl Motion {
    fn pad(&self) -> Pad<'_> {
        Pad {
            held: &self.pad,
            pressed: &self.pressed,
            jump_pressed: self.jump_pressed,
        }
    }
}

impl DoorCase {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
}

fn no_passage(expected: &Transition, start: rooms::doors::Exports) -> Vec<rooms::doors::Exports> {
    assert_eq!(expected.passage, Some(PassageOutcome::NoPassage));
    assert_eq!(start.doors(), &rooms::doors::Doors::Play);
    Vec::from([start])
}
