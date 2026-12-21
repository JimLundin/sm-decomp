use super::{Approach, DoorCase, Motion, Transition, cell, position, replace};
use crate::replay::authored_rooms::{load, loader};
use game::production::played::room_video::RoomVideo;
use game::production::played::{self, Inputs, frame::State as FrameClock};
use game::production::{RoomAdmission, SceneFrame, SceneOutputs};
use rooms::doors::{Doors, Passage, Phase};
use session::progress::Progress;
use types::{Heading, Pair, Parts, button};

struct Scenario {
    source: played::State,
    clock: FrameClock,
    admitted: RoomAdmission,
    input: Inputs,
    hud: played::HudFrame,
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
        state.samus.movement = samus;
        state.samus.figure.pose = samus.pose;
        state.samus.figure.sprite = player::pose::Sprite::Plain;
        state.samus.appearance =
            player::appearance::Appearance::initialized(state.health.energy.whole);
        let [x, y] = approach.position;
        let below = y
            .checked_add(approach.radius[1])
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

    fn step(
        &self,
        state: &mut played::State,
        owners: (&mut RoomVideo, &mut FrameClock, &mut Progress),
    ) -> played::Outputs {
        let (video, clock, progress) = owners;
        let mut production = self
            .admitted
            .admit((
                state.clone(),
                Box::new(video.clone()),
                None,
                *clock,
                progress.clone(),
            ))
            .unwrap();
        let frame = played::Frame {
            inputs: &self.input,
            passing: &passing(),
            hud: &self.hud,
        };
        let output = production
            .advance(SceneFrame::Played(frame.into()).into())
            .unwrap();
        let Some(SceneOutputs::Played(output)) = output.scene else {
            panic!("authored room cut returned a different scene");
        };
        let (next, next_video, _, next_clock, next_progress) =
            RoomAdmission::into_room(production).unwrap();
        (*state, *video, *clock, *progress) = (next, *next_video, next_clock, next_progress);
        output.room
    }

    fn restore(&self, state: &played::State) -> played::State {
        let mut fresh = state.clone();
        let content = self.admitted.content();
        fresh.passage.room = load(&content.rooms, &content.door_program).unwrap();
        fresh.passage.doors = Doors::Play;
        fresh.passage.station = self.source.passage.station;
        fresh.passage.map_room = self.source.passage.map_room;
        fresh.samus = self.source.samus.clone();
        fresh.camera = self.source.camera;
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
        let mut room_video = RoomVideo::default();
        let mut clock = self.clock;
        let mut progress = Progress::default();
        let output = self.step(state, (&mut room_video, &mut clock, &mut progress));
        let movement = output.movement.unwrap();
        let reached: Vec<_> = movement
            .reached_touches()
            .filter(|touch| touch.way == types::Way::Move(Heading::Right))
            .map(|touch| [touch.cell.x, touch.cell.y])
            .filter(|point| watched_footprint(case, *point))
            .collect();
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

        let scope = |state: &played::State| {
            matches!(
                state.passage.doors,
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
            self.step(state, (&mut room_video, &mut clock, &mut progress));
            turns = turns.saturating_add(1);
        }
        assert_ne!(turns, 1024, "played passage did not offer placement");
        self.placement(
            case,
            (state, &mut room_video, &mut clock, &mut progress),
            expected,
        );
    }

    fn placement(
        &self,
        case: &DoorCase,
        (live, video, clock, progress): (
            &mut played::State,
            &mut RoomVideo,
            &mut FrameClock,
            &mut Progress,
        ),
        expected: &Transition,
    ) {
        let before = live.camera.seen();
        let view_at_placement = live.camera.position();
        let mut restored = self.restore(live);
        let mut restored_video = video.clone();
        let mut restored_clock = *clock;
        let mut restored_progress = progress.clone();
        let same_output = self.step(live, (video, clock, progress))
            == self.step(
                &mut restored,
                (
                    &mut restored_video,
                    &mut restored_clock,
                    &mut restored_progress,
                ),
            );
        let same_state = restored == *live
            && restored_video == *video
            && restored_clock == *clock
            && restored_progress == *progress;
        assert!(
            same_output && same_state,
            "restored turn produces the same placement"
        );
        let wanted = position(expected.position.unwrap());
        assert_eq!(live.samus.movement.position, wanted);
        let view = live.camera.position();
        assert_eq!(view, view_at_placement);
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
                x: before.x.sub(),
                y: before.y.sub()
            }
        );
        let index = case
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
        let mut placed = self.restore(live);
        let mut placed_video = video.clone();
        let mut placed_clock = *clock;
        let mut placed_progress = progress.clone();
        let same_output = self.step(live, (video, clock, progress))
            == self.step(
                &mut placed,
                (&mut placed_video, &mut placed_clock, &mut placed_progress),
            );
        let same_state = placed == *live
            && placed_video == *video
            && placed_clock == *clock
            && placed_progress == *progress;
        assert!(
            same_output && same_state,
            "restored turn continues from the placed body"
        );
        let moved = live.samus.movement.position;
        match expected.travel.unwrap() {
            Heading::Left => assert!(moved.x < wanted.x),
            Heading::Right => assert!(moved.x > wanted.x),
            Heading::Up => assert!(moved.y < wanted.y),
            Heading::Down => assert!(moved.y > wanted.y),
        }
    }
}

fn watched_footprint(case: &DoorCase, point: [u16; 2]) -> bool {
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
    let (mut source, clock, mut content, rules, mut input, hud) =
        crate::replay::played::authored_play();
    source.station.actors.leave();
    assert!(source.station.actors.vents().next().is_none());
    assert_eq!(source.station.actors.warning(), None);
    assert!(!source.arrival.preparing());
    assert!(source.station.escape_shaft.is_none());
    assert!(source.station.actors.last_ridley().is_none());
    source.passage.doors = Doors::Play;
    input.held = button::RIGHT;
    input.pressed = button::RIGHT;
    content.rooms = case.rooms(content.rooms, None);
    content.loader = loader(&content.rooms).unwrap();
    let admitted = RoomAdmission::new(content, rules).unwrap();
    let mut scenario = Scenario {
        source,
        clock,
        admitted,
        input,
        hud,
    };
    let mut origin = scenario.fresh();
    let mut saved = None;
    check(case, &scenario, &origin, &case.contacts);

    for stage in &case.stage {
        if let Some(redirect) = &stage.redirect {
            let mut content = scenario.admitted.content().clone();
            content.rooms = case.rooms(content.rooms, Some(redirect));
            content.loader = loader(&content.rooms).unwrap();
            scenario.admitted =
                RoomAdmission::new(content, scenario.admitted.rules().clone()).unwrap();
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
            check(
                case,
                &scenario,
                &fresh,
                &stage.fresh.as_ref().unwrap().contacts,
            );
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
            check(case, &scenario, &origin, contacts);
        }
        for expected in &stage.transition {
            scenario.approach(case, &origin, expected);
        }
    }
}

fn check(case: &DoorCase, scenario: &Scenario, live: &played::State, contacts: &[super::Contact]) {
    case.check_contacts(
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
        let same_state = live == restored;
        assert!(
            same_state,
            "freshly restored approach follows the same door transition"
        );
    }
}
