#![cfg(test)]

use super::{Approach, DoorCase, Motion, Redirect, Transition, cell, position, replace};
use crate::replay::authored_rooms::{load, loader};
use game::production::RoomSnapshot;
use game::production::played::room_video::RoomVideo;
use game::production::played::{self, Inputs, frame};
use game::production::{RoomAdmission, SceneFrame, SceneOutputs};
use rooms::doors::{Doors, Passage, Phase};
use session::progress::Progress;
use types::{Heading, Pair, Parts, button};

struct Scenario {
    source: played::State,
    clock: frame::State,
    admitted: RoomAdmission,
    input: Inputs,
    hud: played::HudFrame,
}

struct PassageOwners {
    progress: Progress,
    clock: frame::State,
    video: RoomVideo,
}

impl PassageOwners {
    fn is_same_as(&self, live: &Self) -> bool {
        self.video == live.video && self.clock == live.clock && self.progress == live.progress
    }
}

impl Scenario {
    fn fresh(&self) -> played::State {
        let mut state = self.source.clone();
        let content = self.admitted.content();
        state.passage.room = load(&content.rooms, &content.door_program).unwrap();
        state
    }

    fn enter(state: &mut played::State, approach: &Approach, motion: &Motion) {
        let samus = approach.samus(motion);
        let player::State {
            last_draw_jump,
            travelled,
            ..
        } = state.samus;
        state.samus = player::State {
            movement: samus,
            figure: player::appearance::Figure {
                pose: samus.pose,
                sprite: player::pose::Sprite::Plain,
            },
            appearance: player::appearance::Appearance::initialized(state.health.energy.whole),
            last_draw_jump,
            travelled,
        };
        let [x, y] = approach.position;
        let [_, half_height] = approach.radius;
        let below = y
            .checked_add(half_height)
            .and_then(|edge| edge.checked_add(1))
            .unwrap();
        if below.is_multiple_of(16) {
            replace(
                &mut state.passage.room.blocks.cells,
                cell([x / 16, below / 16]),
                types::room_cell::CellKind::Solid,
            );
        }
    }

    fn step(&self, state: &mut played::State, owners: &mut PassageOwners) -> played::Outputs {
        let mut production = self
            .admitted
            .admit(RoomSnapshot {
                room: state.clone(),
                video: Box::new(owners.video.clone()),
                cartridge: None,
                clock: owners.clock,
                progress: owners.progress.clone(),
            })
            .unwrap();
        let frame = played::Frame {
            inputs: &self.input,
            passing: &passing(),
            hud: &self.hud,
        };
        let output = production
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap();
        let Some(SceneOutputs::Played(played)) = output.scene else {
            panic!("authored room cut returned a different scene");
        };
        let RoomSnapshot {
            room: next,
            video: next_video,
            clock: next_clock,
            progress: next_progress,
            ..
        } = RoomAdmission::into_room(production).unwrap();
        (*state, owners.video, owners.clock, owners.progress) =
            (next, *next_video, next_clock, next_progress);
        played.room
    }

    fn restore(&self, state: &played::State) -> played::State {
        let receiver = state.clone();
        let content = self.admitted.content();
        let mut fresh = played::State {
            passage: played::passage::State {
                room: load(&content.rooms, &content.door_program).unwrap(),
                doors: Doors::Play,
                station: self.source.passage.station,
                map_room: self.source.passage.map_room,
            },
            samus: self.source.samus.clone(),
            camera: self.source.camera,
            ..receiver
        };
        fresh.palette.clone_from(&self.source.palette);
        fresh
            .restore_passage(&state.passage_checkpoint().unwrap())
            .unwrap();
        assert!(
            fresh.passage.room.blocks.cells == state.passage.room.blocks.cells,
            "checkpoint restores live room geometry"
        );
        assert!(fresh == *state, "checkpoint restores the passage and Samus");
        fresh
    }

    fn observe(&self, case: &DoorCase, state: &mut played::State, expected: &Transition) {
        let mut owners = PassageOwners {
            video: RoomVideo::default(),
            clock: self.clock,
            progress: Progress::default(),
        };
        let output = self.step(state, &mut owners);
        let movement = output.movement.unwrap();
        let reached = Vec::from_iter(
            movement
                .reached_touches()
                .filter(|touch| touch.way == types::Way::Move(Heading::Right))
                .map(|touch| [touch.cell.x, touch.cell.y])
                .filter(|&point| is_watched_point(case, point)),
        );
        assert_eq!(
            reached, expected.reached,
            "played {} reach order",
            expected.approach
        );
        let Some(exit) = expected.doorway else {
            assert_eq!(state.passage.doors, Doors::Play);
            return;
        };
        assert_eq!(state.passage.held(), Some(types::DoorwayId(exit)));

        let scope = |current: &played::State| {
            matches!(
                current.passage.doors,
                Doors::Passing(Passage {
                    phase: Phase::Arriving {
                        placed: rooms::doors::ArrivalPlacement::Pending,
                        ..
                    },
                    ..
                })
            )
        };
        let mut turns = 0_u16;
        while turns < 1024 && !scope(state) {
            let _ = self.step(state, &mut owners);
            turns = turns.saturating_add(1);
        }
        assert_ne!(turns, 1024, "played passage did not offer placement");
        let before = PlacementOrigin {
            seen: state.camera.seen(),
            view: state.camera.position(),
        };
        let mut restored = self.restore(state);
        let mut restored_owners = PassageOwners {
            video: owners.video.clone(),
            clock: owners.clock,
            progress: owners.progress.clone(),
        };
        let same_output =
            self.step(state, &mut owners) == self.step(&mut restored, &mut restored_owners);
        let same_state = restored == *state && restored_owners.is_same_as(&owners);
        assert!(
            same_output && same_state,
            "restored turn produces the same placement"
        );
        let wanted = case.check_placement(state, &before, expected);
        let mut placed = self.restore(state);
        let mut placed_owners = PassageOwners {
            video: owners.video.clone(),
            clock: owners.clock,
            progress: owners.progress.clone(),
        };
        let matching_output =
            self.step(state, &mut owners) == self.step(&mut placed, &mut placed_owners);
        let matching_state = placed == *state && placed_owners.is_same_as(&owners);
        assert!(
            matching_output && matching_state,
            "restored turn continues from the placed body"
        );
        let moved = state.samus.movement.position;
        match expected.travel.unwrap() {
            Heading::Left => assert!(moved.x < wanted.x),
            Heading::Right => assert!(moved.x > wanted.x),
            Heading::Up => assert!(moved.y < wanted.y),
            Heading::Down => assert!(moved.y > wanted.y),
        }
    }
}

struct PlacementOrigin {
    seen: types::Position,
    view: types::Position,
}

impl DoorCase {
    fn content(&self, seed: played::Content, redirect: Option<&Redirect>) -> played::Content {
        let rooms = self.rooms(seed.rooms, redirect);
        played::Content {
            loader: loader(&rooms).unwrap(),
            rooms,
            ..seed
        }
    }

    fn check_placement(
        &self,
        live: &played::State,
        before: &PlacementOrigin,
        expected: &Transition,
    ) -> types::Position {
        let wanted = position(expected.position.unwrap());
        assert_eq!(live.samus.movement.position, wanted);
        let view = live.camera.position();
        assert_eq!(view, before.view);
        let expected_view = match expected.travel.unwrap() {
            Heading::Left => [252, 0],
            Heading::Up => [0, 251],
            Heading::Down | Heading::Right => {
                panic!("the authored passage has a left or up arrival")
            }
        };
        assert_eq!([view.x.pixel().0, view.y.pixel().0], expected_view);
        let seen = live.camera.seen();
        assert_eq!(
            Pair {
                x: seen.x.pixel(),
                y: seen.y.pixel()
            },
            Pair {
                x: wanted.x.pixel(),
                y: wanted.y.pixel()
            }
        );
        assert_eq!(
            Pair {
                x: seen.x.sub(),
                y: seen.y.sub()
            },
            Pair {
                x: before.seen.x.sub(),
                y: before.seen.y.sub()
            }
        );
        let index = self
            .arrivals
            .iter()
            .position(|arrival| Some(&arrival.room) == expected.room.as_ref())
            .unwrap();
        assert_eq!(
            live.passage.room.id,
            rooms::loader::RoomId(u16::try_from(index).unwrap())
        );
        assert_eq!(
            live.passage.room.entered_through,
            expected.doorway.map(types::DoorwayId)
        );
        wanted
    }
}

fn is_watched_point(case: &DoorCase, point: [u16; 2]) -> bool {
    case.placements
        .iter()
        .any(|placement| placement.version == case.version && placement.footprint.contains(&point))
}

fn passing() -> played::passage::Passing {
    use played::{ShaftBackground, arrival, passage};
    passage::Passing {
        timing: passage::Timing {
            work_begun: passage::WorkStart::Began,
            work_done: rooms::doors::PassageWork::Ready,
            publishes: rooms::doors::PassagePublication::Publishes,
            shaft_slide_latch: rooms::doors::PassagePublication::Publishes,
        },
        admitted: passage::Admitted {
            blocks: tilemap::Run::Runs,
            contents: rooms::doors::ContentsProgress::BeforeSet,
            enemy_tiles: passage::EnemyTileTransfer::Waiting,
            shaft_background: ShaftBackground::Pending,
            audio: passage::PassageAudio {
                service: passage::RoomSoundService::All(sound::EffectService::Withheld),
                sounds_sent: rooms::doors::PassageSounds::Sent,
                music: crate::replay::music_request::READY_IN_SILENCE,
            },
            start: arrival::Readiness::NotYet,
        },
    }
}

pub(crate) fn run(case: &DoorCase) {
    let (mut source, clock, content, rules, seed_input, hud) =
        crate::replay::played::authored_play();
    source.station.actors.leave();
    assert_eq!(source.station.actors.vents().next(), None);
    assert_eq!(source.station.actors.warning(), None);
    assert!(!source.arrival.preparing());
    assert_eq!(source.station.escape_shaft, None);
    assert_eq!(source.station.actors.last_ridley(), None);
    source.passage.doors = Doors::Play;
    let input = Inputs {
        held: button::RIGHT,
        pressed: button::RIGHT,
        ..seed_input
    };
    let admitted = RoomAdmission::new(case.content(content, None), rules).unwrap();
    let mut scenario = Scenario {
        source,
        clock,
        admitted,
        input,
        hud,
    };
    let mut origin = scenario.fresh();
    let mut saved = None;
    check(&scenario, &origin, &case.contacts);

    for stage in &case.stage {
        if let Some(redirect) = &stage.redirect {
            let redirected = case.content(scenario.admitted.content().clone(), Some(redirect));
            scenario.admitted =
                RoomAdmission::new(redirected, scenario.admitted.rules().clone()).unwrap();
            origin = scenario.fresh();
        }
        if let Some(at) = stage.seal {
            replace(
                &mut origin.passage.room.blocks.cells,
                cell(at),
                types::room_cell::CellKind::Solid,
            );
        }
        if stage.save.is_some() {
            saved = Some(origin.passage_checkpoint().unwrap());
        }
        if stage.restore.is_some() {
            let mut fresh = scenario.fresh();
            check(&scenario, &fresh, &stage.fresh.as_ref().unwrap().contacts);
            fresh.restore_passage(saved.as_ref().unwrap()).unwrap();
            origin = fresh;
        }
        if let Some(at) = stage.unseal {
            replace(
                &mut origin.passage.room.blocks.cells,
                cell(at),
                types::room_cell::CellKind::Door,
            );
        }
        if let Some(contacts) = &stage.contacts {
            check(&scenario, &origin, contacts);
        }
        for expected in &stage.transition {
            scenario.approach(case, &origin, expected);
        }
    }
}

fn check(
    scenario: &Scenario,
    live: &played::State,
    contacts: &vector_file::NonEmpty<super::Contact>,
) {
    DoorCase::check_contacts(
        &scenario.admitted.content().rooms,
        &live.passage.room,
        contacts,
    );
}

impl Scenario {
    fn approach(&self, case: &DoorCase, origin: &played::State, expected: &Transition) {
        let mut live = origin.clone();
        let approach = case
            .approaches
            .iter()
            .find(|a| a.name == expected.approach)
            .unwrap();
        Self::enter(&mut live, approach, &case.motion);
        let mut restored = self.restore(&live);
        self.observe(case, &mut live, expected);
        self.observe(case, &mut restored, expected);
        assert!(
            live == restored,
            "freshly restored approach follows the same door transition"
        );
    }
}
