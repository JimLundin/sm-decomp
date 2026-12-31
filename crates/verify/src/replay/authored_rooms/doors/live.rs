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

#[derive(Clone, PartialEq, Eq)]
struct PassageOwners {
    progress: Progress,
    clock: frame::State,
    video: RoomVideo,
}

impl PassageOwners {
    fn commit(&mut self, next: Self) {
        *self = next;
    }

    fn starting(clock: frame::State) -> Self {
        Self {
            video: RoomVideo::default(),
            clock,
            progress: Progress::default(),
        }
    }
}

impl Scenario {
    fn fresh(&self) -> played::State {
        let content = self.admitted.content();
        let source = self.source.clone();
        let passage = source.passage;
        played::State {
            passage: played::passage::State {
                room: load(&content.rooms, &content.door_program).unwrap(),
                ..passage
            },
            ..source
        }
    }

    fn enter(state: played::State, approach: &Approach, motion: &Motion) -> played::State {
        let samus = approach.samus(motion);
        let player::State {
            last_draw_jump,
            drawn_controls,
            travelled,
            ..
        } = state.samus;
        let mut entered = played::State {
            samus: player::State {
                movement: samus,
                figure: player::appearance::Figure {
                    pose: samus.pose,
                    sprite: player::pose::Sprite::Plain,
                },
                appearance: player::appearance::Appearance::initialized(state.health.energy.whole),
                last_draw_jump,
                drawn_controls,
                travelled,
            },
            ..state
        };
        let [x, y] = approach.position;
        let [_, half_height] = approach.radius;
        let below = y
            .checked_add(half_height)
            .and_then(|edge| edge.checked_add(1))
            .unwrap();
        if below.is_multiple_of(16) {
            replace(
                &mut entered.passage.room.blocks.cells,
                cell([x / 16, below / 16]),
                types::room_cell::CellKind::Solid,
            );
        }
        entered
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
            hud: self.hud,
        };
        let output = production
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap();
        let played = output
            .scene
            .and_then(SceneOutputs::into_played)
            .expect("authored room cut returned a different scene");
        let RoomSnapshot {
            room: next,
            video: next_video,
            clock: next_clock,
            progress: next_progress,
            ..
        } = RoomAdmission::into_room(production).unwrap();
        state.commit(next);
        owners.commit(PassageOwners {
            video: *next_video,
            clock: next_clock,
            progress: next_progress,
        });
        played.room
    }

    fn restore(&self, state: &played::State) -> played::State {
        let receiver = state.clone();
        let content = self.admitted.content();
        let mut fresh = played::State {
            palette: self.source.palette.clone(),
            passage: played::passage::State {
                room: load(&content.rooms, &content.door_program).unwrap(),
                doors: Doors::Play,
                station: self.source.passage.station,
                map_room: self.source.passage.map_room,
            },
            samus: self.source.samus,
            camera: self.source.camera,
            ..receiver
        };
        fresh
            .restore_passage(&state.passage_checkpoint().unwrap())
            .unwrap();
        assert!(
            fresh.passage.room.blocks.cells == state.passage.room.blocks.cells,
            "checkpoint restores live room geometry"
        );
        assert!(&fresh == state, "checkpoint restores the passage and Samus");
        fresh
    }

    fn observe(&self, case: &DoorCase, state: &mut played::State, expected: &Transition) {
        let mut owners = PassageOwners::starting(self.clock);
        let output = self.step(state, &mut owners);
        let touches: Vec<types::Touch> = output.movement.unwrap().reached_touches();
        case.check_reach(&touches, expected);
        match expected.doorway {
            None => assert_eq!(state.passage.doors, Doors::Play),
            Some(exit) => {
                assert_eq!(state.passage.held(), Some(types::DoorwayId(exit)));

                let turns = self.until_placement(state, &mut owners, 0);
                assert_ne!(turns, 1024, "played passage did not offer placement");
                let before = PlacementOrigin::of(state);
                self.same_turn(
                    state,
                    &mut owners,
                    "restored turn produces the same placement",
                );
                let wanted = case.check_placement(state, &before, expected);
                self.same_turn(
                    state,
                    &mut owners,
                    "restored turn continues from the placed body",
                );
                assert_eq!(
                    super::ahead(
                        expected.travel.unwrap(),
                        wanted,
                        state.samus.movement.position
                    ),
                    core::cmp::Ordering::Less
                );
            }
        }
    }

    fn until_placement(
        &self,
        state: &mut played::State,
        owners: &mut PassageOwners,
        turns: u16,
    ) -> u16 {
        if turns >= 1024 || is_offering_placement(state) {
            turns
        } else {
            let _ = self.step(state, owners);
            self.until_placement(state, owners, turns.saturating_add(1))
        }
    }

    fn same_turn(&self, state: &mut played::State, owners: &mut PassageOwners, message: &str) {
        let mut restored = self.restore(state);
        let mut restored_owners = owners.clone();
        let output = self.step(state, owners);
        let restored_output = self.step(&mut restored, &mut restored_owners);
        assert!(
            output == restored_output && restored.eq(state) && restored_owners.eq(owners),
            "{message}"
        );
    }
}

fn is_offering_placement(current: &played::State) -> bool {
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
}

struct PlacementOrigin {
    seen: types::Position,
    view: types::Position,
}

impl PlacementOrigin {
    fn of(state: &played::State) -> Self {
        Self {
            seen: state.camera.seen(),
            view: state.camera.position(),
        }
    }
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

    fn check_reach(&self, touches: &[types::Touch], expected: &Transition) {
        let reached = Vec::from_iter(
            touches
                .iter()
                .filter(|touch| touch.way == types::Way::Move(Heading::Right))
                .map(|touch| [touch.cell.x, touch.cell.y])
                .filter(|&point| is_watched_point(self, point)),
        );
        assert_eq!(
            reached, expected.reached,
            "played {} reach order",
            expected.approach
        );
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
            Heading::Left => Some([252, 0]),
            Heading::Up => Some([0, 251]),
            Heading::Down | Heading::Right => None,
        };
        assert_eq!(
            Some([view.x.pixel().0, view.y.pixel().0]),
            expected_view,
            "the authored passage has a left or up arrival"
        );
        check_seen(live.camera.seen(), wanted, before.seen);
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

fn check_seen(seen: types::Position, wanted: types::Position, before: types::Position) {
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
            x: before.x.sub(),
            y: before.y.sub()
        }
    );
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
    let scenario = authored_scenario(case, crate::replay::played::authored_play());
    let origin = scenario.fresh();
    check(&scenario, &origin, &case.contacts);
    let start = LiveProgress {
        scenario,
        origin,
        saved: None,
    };
    let _ = case
        .stage
        .iter()
        .fold(start, |progress, stage| progress.stage(case, stage));
}

fn authored_scenario(case: &DoorCase, play: crate::replay::played::AuthoredPlay) -> Scenario {
    let crate::replay::played::AuthoredPlay {
        mut seed,
        clock,
        content,
        rules,
        seed_input,
        hud,
    } = play;
    seed.station.actors.leave();
    assert_quiet_arrival(&seed);
    let passage = seed.passage;
    let source = played::State {
        passage: played::passage::State {
            doors: Doors::Play,
            ..passage
        },
        ..seed
    };
    let input = Inputs {
        held: button::RIGHT,
        pressed: button::RIGHT,
        physical: Some(frame::PhysicalControls {
            sample: player::controls::ControllerSample {
                held: types::set_of([types::ControllerButton::Right]),
                pressed: types::set_of([types::ControllerButton::Right]),
            },
            bindings: types::save_files::default_controls(),
        }),
        ..seed_input
    };
    let admitted = RoomAdmission::new(case.content(content, None), rules).unwrap();
    Scenario {
        source,
        clock,
        admitted,
        input,
        hud,
    }
}

fn assert_quiet_arrival(seed: &played::State) {
    assert_eq!(seed.station.actors.vents().next(), None);
    assert_eq!(seed.station.actors.warning(), None);
    assert_eq!(
        seed.arrival.room_preparation(),
        types::RoomPreparation::Ready
    );
    assert_eq!(seed.station.escape_shaft, None);
    assert_eq!(seed.station.actors.last_ridley(), None);
}

struct LiveProgress {
    scenario: Scenario,
    origin: played::State,
    saved: Option<played::passage::PassageCheckpoint>,
}

impl LiveProgress {
    fn stage(self, case: &DoorCase, stage: &super::Stage) -> Self {
        let progress = self
            .redirected(case, stage.redirect.as_ref())
            .sealed(stage.seal, types::room_cell::CellKind::Solid)
            .saved(stage)
            .restored(stage)
            .sealed(stage.unseal, types::room_cell::CellKind::Door);
        if let Some(contacts) = &stage.contacts {
            check(&progress.scenario, &progress.origin, contacts);
        }
        for expected in &stage.transition {
            progress.scenario.approach(case, &progress.origin, expected);
        }
        progress
    }

    fn redirected(self, case: &DoorCase, redirect: Option<&Redirect>) -> Self {
        match redirect {
            Some(target) => {
                let previous = self.scenario;
                let admitted = &previous.admitted;
                let redirected = case.content(admitted.content().clone(), Some(target));
                let scenario = Scenario {
                    admitted: RoomAdmission::new(redirected, admitted.rules().clone()).unwrap(),
                    ..previous
                };
                let origin = scenario.fresh();
                Self {
                    scenario,
                    origin,
                    ..self
                }
            }
            None => self,
        }
    }

    fn sealed(mut self, seal: Option<[u16; 2]>, kind: types::room_cell::CellKind) -> Self {
        if let Some(at) = seal {
            replace(&mut self.origin.passage.room.blocks.cells, cell(at), kind);
        }
        self
    }

    fn saved(self, stage: &super::Stage) -> Self {
        let saved = match stage.save {
            Some(_) => Some(self.origin.passage_checkpoint().unwrap()),
            None => self.saved,
        };
        Self { saved, ..self }
    }

    fn restored(self, stage: &super::Stage) -> Self {
        match stage.restore {
            Some(_) => {
                let mut fresh = self.scenario.fresh();
                let contacts = &stage.fresh.as_ref().unwrap().contacts;
                check(&self.scenario, &fresh, contacts);
                fresh.restore_passage(self.saved.as_ref().unwrap()).unwrap();
                Self {
                    origin: fresh,
                    ..self
                }
            }
            None => self,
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
        let approach = case
            .approaches
            .iter()
            .find(|a| a.name == expected.approach)
            .unwrap();
        let mut live = Self::enter(origin.clone(), approach, &case.movement);
        let mut restored = self.restore(&live);
        self.observe(case, &mut live, expected);
        self.observe(case, &mut restored, expected);
        assert!(
            live == restored,
            "freshly restored approach follows the same door transition"
        );
    }
}
