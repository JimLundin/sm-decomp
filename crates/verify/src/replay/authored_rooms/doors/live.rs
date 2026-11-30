use super::{Approach, DoorCase, Motion, Transition, cell, position, replace};
use crate::replay::authored_rooms::load;
use game::production::{connected::inputs::Inputs, played};
use types::{Heading, button};
use world_doors::{Doors, Passage, Phase};

struct Scenario {
    source: played::State,
    content: played::Content,
    rules: played::Rules,
    input: Inputs,
    hud: played::HudFrame,
}

impl Scenario {
    fn fresh(&self) -> played::State {
        let mut state = self.source.clone();
        state.passage.room = load(&self.content.rooms).unwrap();
        state
    }

    fn enter(&self, state: &mut played::State, approach: &Approach, motion: &Motion) {
        let samus = approach.samus(motion);
        state.samus.movement = samus;
        state.samus.figure.pose = samus.pose;
        state.samus.figure.sprite = types::Sprite::Plain;
        state.samus.appearance = samus_appearance::AppearanceState::initialized(self.input.energy);
        let [x, y] = approach.position;
        let below = y + approach.radius[1] + 1;
        if below.is_multiple_of(16) {
            replace(
                &mut state.passage.room.geometry,
                cell([x / 16, below / 16]),
                types::room_cell::CellKind::Solid,
            );
        }
    }

    fn step(&self, state: &mut played::State) -> played::Outputs {
        state
            .step(
                &self.input,
                &passing(),
                &self.hud,
                &self.content,
                &self.rules,
            )
            .unwrap()
    }

    fn restore(&self, state: &played::State) -> played::State {
        let mut fresh = state.clone();
        fresh.passage.room = load(&self.content.rooms).unwrap();
        fresh.passage.doors = Doors::Play;
        fresh.samus = self.source.samus.clone();
        fresh.camera = self.source.camera;
        fresh.palette = self.source.palette;
        fresh.restore_passage(&state.passage_checkpoint()).unwrap();
        assert!(fresh == *state);
        fresh
    }

    fn observe(&self, state: &mut played::State, expected: &Transition) {
        let output = self.step(state);
        let movement = output.movement.unwrap();
        for &point in &expected.reached {
            assert!(
                movement
                    .reached
                    .iter()
                    .any(|touch| touch.cell == cell(point)),
                "played {} reaches {point:?}",
                expected.approach
            );
        }
        let Some(exit) = expected.doorway else {
            assert_eq!(state.passage.doors, Doors::Play);
            return;
        };
        assert_eq!(state.passage.held(), Some(data::id::DoorwayId(exit)));

        let scope = |state: &played::State| {
            matches!(
                state.passage.doors,
                Doors::Passing(Passage {
                    phase: Phase::Arriving { placed: false, .. },
                    ..
                })
            )
        };
        for _ in 0..1024 {
            if scope(state) {
                self.placement(state, expected);
                return;
            }
            self.step(state);
        }
        panic!("played passage did not offer placement");
    }

    fn placement(&self, live: &mut played::State, expected: &Transition) {
        let mut restored = self.restore(live);
        assert!(self.step(live) == self.step(&mut restored));
        assert!(restored == *live);
        let wanted = position(expected.position.unwrap());
        assert_eq!(live.samus.movement.position, wanted);
        assert_eq!(live.camera.seen(), wanted);
        let mut placed = self.restore(live);
        assert!(self.step(live) == self.step(&mut placed));
        assert!(placed == *live);
        let moved = live.samus.movement.position;
        match expected.travel.unwrap() {
            Heading::Left => assert!(moved.x < wanted.x),
            Heading::Right => assert!(moved.x > wanted.x),
            Heading::Up => assert!(moved.y < wanted.y),
            Heading::Down => assert!(moved.y > wanted.y),
        }
    }
}

fn passing() -> played::passage::Passing {
    use played::{arrival, passage, room_tiles};
    passage::Passing {
        work_begun: true,
        work_done: true,
        publishes: true,
        actor_fetch: passage::ActorFetch::Place,
        enemy_tiles: passage::EnemyTileTransfer::Published,
        shaft_background: room_tiles::ShaftBackground::Pending,
        shaft_raster: passage::ShaftRaster::Pending,
        room_hdma: passage::RoomHdma::Hold,
        audio: passage::PassageAudio {
            shaft_reply: None,
            sounds_sent: true,
            music_ready: true,
        },
        random: None,
        start: arrival::Readiness::NotYet,
    }
}

pub(super) fn run(case: &DoorCase) {
    let (mut source, content, rules, mut input, hud) = crate::replay::played::authored_play();
    source.station.actors.head = None;
    source.station.actors.rest.clear();
    source.station.vents.clear();
    source.station.warning = None;
    assert!(!source.arrival.preparing());
    assert!(source.station.escape_shaft.is_none());
    assert!(source.station.ridley.is_none());
    source.passage.doors = Doors::Play;
    source.passage.awaiting_actors = false;
    input.held = button::RIGHT;
    input.pressed = button::RIGHT;
    let redirect = case
        .stage
        .iter()
        .find_map(|stage| stage.redirect.as_ref())
        .unwrap();
    let mut scenario = Scenario {
        source,
        content,
        rules,
        input,
        hud,
    };
    scenario.content.rooms = case.rooms(Some(redirect));
    let stage = case
        .stage
        .iter()
        .find(|stage| stage.seal.is_some())
        .unwrap();
    let at = cell(stage.seal.unwrap());
    for expected in &stage.transition {
        let mut fresh = scenario.fresh();
        replace(
            &mut fresh.passage.room.geometry,
            at,
            types::room_cell::CellKind::Solid,
        );
        let approach = case
            .approaches
            .iter()
            .find(|a| a.name == expected.approach)
            .unwrap();
        scenario.enter(&mut fresh, approach, &case.motion);
        let mut restored = scenario.restore(&fresh);
        scenario.observe(&mut fresh, expected);
        scenario.observe(&mut restored, expected);
        assert!(fresh == restored);
    }
}
