mod live;

use super::movement::{self, Pad};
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
    size: [u16; 2],
    version: HallVersion,
    placements: Vec<Placement>,
    arrivals: Vec<Arrival>,
    approaches: Vec<Approach>,
    #[serde(rename = "move")]
    motion: Motion,
    contacts: NonEmpty<Contact>,
    stage: NonEmpty<Stage>,
}

#[derive(Deserialize)]
struct Motion {
    speed_x: Fixed,
    facing: Facing,
    #[serde(flatten)]
    pad: Pad,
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
            Self::To(id) => world::Door::To(DoorwayId(*id)),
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
    input: &rooms::doors::Inputs<'_>,
    rules: &rooms::doors::Rules,
) {
    let reached: Vec<Touch> = input.play.reached.iter().copied().rev().collect();
    let door_inputs = rooms::doors::Inputs {
        play: rooms::doors::FrameOfPlay {
            reached: &reached,
            ..input.play
        },
        ..*input
    };
    let output = rooms::doors::Doors::Play.step(scene.clone(), &door_inputs, rules);
    let rooms::doors::Doors::Passing(passage) = output.doors() else {
        panic!("reversed reaches must still start a passage");
    };
    assert_eq!(passage.door.doorway, types::DoorwayId(73));
}

impl DoorCase {
    fn rooms(&self, mut rooms: Rooms, redirect: Option<&Redirect>) -> Rooms {
        use HallVersion::{HallClosed, HallOpen};
        let [w, h] = self.size;
        let mut source = super::authored_room(&rooms, w, h);
        source.conditional.push(world::Conditional {
            condition: world::Condition::EnteredBy(super::ENTRY),
            version: source.default.clone(),
        });
        let n = self
            .placements
            .iter()
            .map(|p| p.key)
            .max()
            .unwrap()
            .checked_add(1)
            .unwrap();
        source.doors = Vec::from_iter(std::iter::repeat_n(
            world::PlacedDoor {
                exit: world::Door::Nowhere,
                footprint: Vec::new(),
            },
            n,
        ));
        let versions = match self.version {
            HallOpen => [HallOpen, HallClosed],
            HallClosed => [HallClosed, HallOpen],
        };
        for p in &self.placements {
            let version = versions.iter().position(|&hall| hall == p.version).unwrap();
            let placed = &mut source.doors[p.key];
            placed.exit = p.exit.door();
            placed
                .footprint
                .extend(p.footprint.iter().map(|&at| world::DoorCellPlacement {
                    cell: cell(at),
                    version,
                    flag: types::room_cell::RoomMarkFlag::Clear,
                }));
        }
        if let Some(r) = redirect {
            source.doors[r.key].exit = world::Door::To(DoorwayId(r.exit));
        }
        let mut targets = Vec::new();
        let mut exits = Vec::new();
        for (i, a) in self.arrivals.iter().enumerate() {
            let id = RoomId(u16::try_from(i).unwrap());
            targets.push(world::Room {
                id,
                conditional: Vec::new(),
                doors: Vec::new(),
                default: source.default.clone(),
                ..source
            });
            let door = super::doorway(DoorwayId(a.doorway), id, a.way);
            exits.push(world::Doorway {
                arrival: world::Arrival {
                    spawn: Some(position(a.position)),
                    ..door.arrival
                },
                ..door
            });
        }
        super::install(&mut rooms, source, targets, exits);
        rooms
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
            let block = super::geometry(live).room().span(Span::one(at))()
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

    fn observe(
        &self,
        (rooms, program): (&Rooms, &actors::door::DoorProgram),
        live: &passage::Room,
        expected: &Transition,
    ) -> Vec<rooms::doors::Exports> {
        let approach = self
            .approaches
            .iter()
            .find(|a| a.name == expected.approach)
            .unwrap();
        let (samus, reached) = approach.travel(&super::geometry(live), &self.motion);
        let contacts: Vec<&Touch> = reached
            .iter()
            .filter(|touch| {
                let point = [touch.cell.x, touch.cell.y];
                self.placements
                    .iter()
                    .any(|p| p.version == self.version && p.footprint.contains(&point))
            })
            .collect();
        let positions: Vec<_> = contacts
            .iter()
            .map(|touch| [touch.cell.x, touch.cell.y])
            .collect();
        assert_eq!(positions, expected.reached, "{}", approach.name);
        assert!(
            contacts
                .iter()
                .all(|touch| touch.way == types::Way::Move(Heading::Right))
        );
        let marked = room_loading::door_cells(
            &super::loader(rooms).unwrap(),
            live.id,
            &live.blocks.cells,
            &live.content,
        )
        .unwrap();
        let play = rooms::doors::FrameOfPlay {
            reached: &reached,
            door_cells: &marked,
            here_dark: room_loading::items_dark(&rooms.world, live.id).unwrap(),
        };
        let inputs = rooms::doors::Inputs {
            play,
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
        };
        let black = [render::Colour::BLACK; render::PALETTE_SLOTS];
        let scene = rooms::doors::Scene {
            her: samus.position,
            seen: Pair {
                x: samus.position.x.pixel(),
                y: samus.position.y.pixel(),
            },
            camera: position([0, 0]),
            palettes: render::Palettes {
                current: render::Palette(black),
                target: render::Palette(black),
            },
        };
        let rules = rooms::doors::Rules::default();
        let start = rooms::doors::Doors::Play.step(scene.clone(), &inputs, &rules);
        let Some(id) = expected.doorway else {
            assert_eq!(expected.passage, Some(PassageOutcome::NoPassage));
            assert_eq!(start.doors(), &rooms::doors::Doors::Play);
            return Vec::from([start]);
        };
        let rooms::doors::Doors::Passing(going) = start.doors() else {
            panic!("no passage")
        };
        assert_eq!(going.door.doorway, types::DoorwayId(id));
        if approach.name == "Both" {
            check_reversed_contacts(&scene, &inputs, &rules);
        }
        let through = going.door.doorway;
        let arrival = room_loading::arrival(&rooms.world, through).unwrap();
        assert_eq!(Some(arrival.way), expected.travel);
        let passage = rooms::doors::Inputs {
            doorway: Some(arrival),
            ..inputs
        };
        self.follow((rooms, program, expected), start, |cut| {
            cut.doors()
                .clone()
                .step(cut.scene.clone(), &passage, &rules)
        })
    }

    fn follow(
        &self,
        (rooms, program, expected): (&Rooms, &actors::door::DoorProgram, &Transition),
        start: rooms::doors::Exports,
        step: impl Fn(&rooms::doors::Exports) -> rooms::doors::Exports,
    ) -> Vec<rooms::doors::Exports> {
        let mut cuts = Vec::from([start]);
        let mut built = None;
        let load = |id| super::load_through(rooms, program, id).unwrap().id;
        let placing = |cut: &rooms::doors::Exports| {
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
        };
        while cuts.len() <= 1024 && !placing(cuts.last().unwrap()) {
            let cut = step(cuts.last().unwrap());
            built = cut.report.load.map(load).or(built);
            cuts.push(cut);
        }
        assert!(cuts.len() <= 1024, "passage did not place Samus");
        let cut = step(cuts.last().unwrap());
        let loaded = cut.report.load.map(load).or(built);
        let target = usize::from(loaded.unwrap().0);
        assert_eq!(Some(&self.arrivals[target].room), expected.room.as_ref());
        let spawn = position(expected.position.unwrap());
        assert_eq!(cut.scene.her, spawn);
        assert_eq!(
            cut.scene.seen,
            Pair {
                x: spawn.x.pixel(),
                y: spawn.y.pixel()
            }
        );
        let next = step(&cut);
        let (a, b) = (cut.scene.her, next.scene.her);
        match expected.travel.unwrap() {
            Heading::Left => assert!(b.x < a.x),
            Heading::Up => assert!(b.y < a.y),
            Heading::Right => assert!(b.x > a.x),
            Heading::Down => assert!(b.y > a.y),
        }
        cuts.extend([cut, next]);
        cuts
    }
}

impl Approach {
    fn travel(
        &self,
        world: &MovementWorld,
        motion: &Motion,
    ) -> (player::movement::Samus, Vec<Touch>) {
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
            &motion.pad,
            &grounded,
        )
    }

    fn samus(&self, motion: &Motion) -> player::movement::Samus {
        let start = player::movement::Samus::appears(position(self.position), motion.facing).samus;
        let pose = player::pose::Pose {
            body: self.body,
            action: self.action,
            ..start.pose
        };
        let choices = player::movement::Choices::starting_in(pose);
        let way = if motion.speed_x.negative() {
            types::Side::Left
        } else {
            types::Side::Right
        };
        player::movement::Samus {
            pose,
            choices,
            run: player::movement::Run {
                way,
                speed: motion.speed_x.size(),
                ..start.run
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
    cells.get_mut(point).unwrap().kind = kind;
}

pub(crate) fn run(case: &DoorCase) {
    let assets = super::assets();
    let program = &assets.looks.door_program;
    let mut rooms = case.rooms(assets.rooms, None);
    let mut live = super::load(&rooms, program).unwrap();
    DoorCase::check_contacts(&rooms, &live, &case.contacts);
    let mut checkpoint = None;
    let mut saved_cuts = None;
    for stage in &case.stage {
        if let Some(redirect) = &stage.redirect {
            rooms = case.rooms(rooms, Some(redirect));
            live = super::load(&rooms, program).unwrap();
        }
        if let Some(at) = stage.seal {
            replace(
                &mut live.blocks.cells,
                cell(at),
                types::room_cell::CellKind::Solid,
            );
        }
        if stage.save.is_some() {
            checkpoint = Some(live.checkpoint().unwrap());
        }
        if stage.restore.is_some() {
            let mut fresh = super::load(&rooms, program).unwrap();
            DoorCase::check_contacts(&rooms, &fresh, &stage.fresh.as_ref().unwrap().contacts);
            assert_ne!(fresh.blocks.cells, live.blocks.cells);
            fresh.restore(checkpoint.as_ref().unwrap()).unwrap();
            assert_eq!(fresh.blocks.cells, live.blocks.cells);
            live = fresh;
        }
        if let Some(at) = stage.unseal {
            replace(
                &mut live.blocks.cells,
                cell(at),
                types::room_cell::CellKind::Door,
            );
        }
        if let Some(contacts) = &stage.contacts {
            DoorCase::check_contacts(&rooms, &live, contacts);
        }
        let cuts: Vec<Vec<rooms::doors::Exports>> = stage
            .transition
            .iter()
            .map(|expected| case.observe((&rooms, program), &live, expected))
            .collect();
        if stage.restore.is_some() {
            assert_eq!(saved_cuts.as_ref(), Some(&cuts));
        }
        if stage.save.is_some() {
            saved_cuts = Some(cuts);
        }
    }
}

pub(crate) fn run_live(case: &DoorCase) {
    live::run(case);
}
