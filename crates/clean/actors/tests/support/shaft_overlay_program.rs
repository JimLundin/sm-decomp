use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::clock::ActorClock;
use actors::door::phase::Phase;
use actors::door::{DoorProgram, DoorVariant, Visibility};
use actors::passage_fade::FadeSteps;
use actors::population::TurnInputs;
use actors::population::roster::{
    ActorTurn, FrameStart, HeadActor, SamusPresence, StationActor, StationActors, StationProgress,
};
use actors::population::rules::Rules;
use actors::population::stage::{ColourSet, DoorOwner, Stage};
use actors::shaft::lights::LightsInputs;
use actors::shaft::look::AlternatingLook;
use actors::shaft::overlay::{
    BurstPoint, BurstWait, OverlayFigure, OverlayProgram, OverlaySpriteUpload, OverlayTurn,
    RumbleParticle, RumbleTurns, ShaftOverlay, ShaftOverlayPhase,
};
use actors::shaft::picture::{
    DrawView, FigureId, FigureRequest, PreScrollView, ScreenPoint, ShaftPictureOrder,
};
use actors::shaft::{ActorPictures, ShaftDrawViews, ShownOverlay, VentDrawing};
use actors::{
    ActorFamily, Population, PopulationAnswer, PopulationEntry, PopulationFrame, ScopedFrameStart,
    SupplementaryActors, answer_population, take_population_turn,
};
use collision::DoorContact;
use serde::Deserialize;
use shared_random::RandomNumber;
use types::program::{At, Cursor, Frames, StepIndex, Times};
use types::quake::ActorShake;
use types::{Pair, Px, Side};

use super::figure_vectors::VENT_STYLE;
use super::population::{PALETTE_OWNERS, colour_sets};
use crate::{point, ridley_content, stand_in_content};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum SpriteUpload {
    None,
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum FadeWork {
    Steady,
    Fading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RotationStart {
    Idle,
    Starts,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OverlayProgramVector {
    pub id: String,
    pub entries: Vec<String>,
    program: AuthoredShow,
    anchor: [u16; 2],
    case: OverlayCase,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum OverlayCase {
    Trace {
        before: Option<OverlayRow>,
        steps: vector_file::NonEmpty<OverlayRow>,
    },
    Reject(vector_file::NonEmpty<OverlayRow>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum FigureName {
    Whole,
    Offset,
}

impl FigureName {
    const fn id(self) -> FigureId {
        match self {
            Self::Whole => FigureId(7),
            Self::Offset => FigureId(31),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredShow {
    figure: FigureName,
    hold: Frames,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "at", deny_unknown_fields)]
enum PictureRow {
    Before {
        row: usize,
        hold: u16,
        repeat: Option<Times>,
    },
    On {
        row: usize,
        hold: u16,
        repeat: Option<Times>,
    },
    Retired,
}

struct RawCursor {
    at: At,
    hold_ticks: u16,
    counter: Option<Times>,
}

impl PictureRow {
    fn saved(self) -> Result<Option<Cursor>, u16> {
        match self {
            Self::Before { row, hold, repeat } => RawCursor {
                at: At::Before(StepIndex(row)),
                hold_ticks: hold,
                counter: repeat,
            }
            .cursor()
            .map(Some),
            Self::On { row, hold, repeat } => RawCursor {
                at: At::On(StepIndex(row)),
                hold_ticks: hold,
                counter: repeat,
            }
            .cursor()
            .map(Some),
            Self::Retired => Ok(None),
        }
    }
}

impl RawCursor {
    fn cursor(self) -> Result<Cursor, u16> {
        Ok(Cursor {
            at: self.at,
            hold: Frames::new(self.hold_ticks).ok_or(self.hold_ticks)?,
            counter: self.counter,
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
enum PhaseName {
    Opening,
    Rumbling,
    Hidden,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Operation {
    Place,
    Hold,
    Turn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DoorName {
    LeftDoor,
    ShaftDoor,
}

impl DoorName {
    const fn family(self) -> ActorFamily {
        match self {
            Self::LeftDoor => ActorFamily::Door(Side::Left),
            Self::ShaftDoor => ActorFamily::ShaftDoor,
        }
    }

    const fn variant(self) -> DoorVariant {
        match self {
            Self::LeftDoor => DoorVariant::DoorLeft,
            Self::ShaftDoor => DoorVariant::ShaftDoor,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShownFigure {
    figure: FigureName,
    origin: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverlayRow {
    op: Option<Operation>,
    stage: Option<Stage>,
    placed_door: Option<DoorName>,
    phase: PhaseName,
    remaining: Option<RumbleTurns>,
    wait: Option<BurstWait>,
    point: Option<usize>,
    clock: u16,
    picture: PictureRow,
    upload: Option<SpriteUpload>,
    colours: Option<ColourSet>,
    door: Option<DoorName>,
    shown: Option<ShownFigure>,
    finished: Option<u16>,
    fading: Option<FadeWork>,
    drawn: Option<u16>,
    platform: Option<u8>,
    beacon: Option<u16>,
    particle: Option<ParticleName>,
    centre: Option<[u16; 2]>,
    sound_limit: Option<u8>,
    draws: Option<usize>,
    rotation: Option<RotationStart>,
}

#[derive(Clone, Copy, Deserialize)]
enum ParticleName {
    Smoke,
    SmallExplosion,
}

impl ParticleName {
    const fn particle(self) -> RumbleParticle {
        match self {
            Self::Smoke => RumbleParticle::Smoke,
            Self::SmallExplosion => RumbleParticle::SmallExplosion,
        }
    }
}

const BURST_POINTS: [BurstPoint; 4] = [
    BurstPoint::First,
    BurstPoint::Second,
    BurstPoint::Third,
    BurstPoint::Fourth,
];

impl OverlayRow {
    fn saved(&self, anchor: Pair<Px>) -> Result<ShaftOverlay, u16> {
        let phase = match self.phase {
            PhaseName::Opening => ShaftOverlayPhase::Opening,
            PhaseName::Hidden => ShaftOverlayPhase::Hidden,
            PhaseName::Rumbling => ShaftOverlayPhase::Rumbling {
                remaining: self.remaining.unwrap(),
                wait: self.wait.unwrap(),
                point: BURST_POINTS
                    .get(self.point.unwrap())
                    .copied()
                    .expect("a rumble names one of four burst points"),
            },
        };
        Ok(ShaftOverlay {
            clock: ActorClock {
                count: self.clock,
                shake: 0,
            },
            anchor,
            phase,
            picture: self.picture.saved()?,
        })
    }

    fn check_turn(&self, observation: Option<TurnObservation>) {
        let turn = observation.as_ref().map(|observed| observed.turn);
        let draws = observation.map(|observed| observed.draws).unwrap_or(0);
        let lights = turn.and_then(|current| current.lights);
        assert_eq!(
            lights
                .and_then(|shown| shown.platform)
                .map(|look| match look {
                    AlternatingLook::First => 0,
                    AlternatingLook::Second => 1,
                }),
            self.platform
        );
        assert_eq!(
            lights
                .and_then(|shown| shown.beacon)
                .map(|types::program::StepIndex(step)| u16::try_from(step).unwrap()),
            self.beacon
        );
        let burst = turn.and_then(|current| current.burst);
        assert_eq!(
            burst.map(|effect| effect.particle),
            self.particle.map(ParticleName::particle)
        );
        assert_eq!(burst.map(|effect| effect.centre), self.centre.map(point));
        assert_eq!(
            burst.map(|effect| {
                let result = super::effects::resolve(effect.sound, sound::CueId::ShaftExplosion);
                assert_eq!(result.queue, sound::SoundGroup::Ambient);
                result.allowance.cues()
            }),
            self.sound_limit
        );
        assert_eq!(draws, self.draws.unwrap_or(0));
        assert_eq!(
            turn.and_then(|current| current.start_rotation).is_some(),
            self.rotation == Some(RotationStart::Starts)
        );
    }

    fn check_figure(&self, figure: Option<OverlayFigure>) {
        let projected = self.shown.as_ref().map(|shown| OverlayFigure {
            figure: shown.figure.id(),
            anchor: point(shown.origin),
        });
        assert_eq!(figure, projected);
    }
}

#[derive(Debug, PartialEq, Eq)]
struct TurnObservation {
    turn: OverlayTurn,
    draws: usize,
}

#[derive(Debug, PartialEq)]
struct Turned {
    observation: TurnObservation,
    actors: StationActors,
}

struct OverlayTrace {
    door_program: DoorProgram,
    program: OverlayProgram,
    anchor: Pair<Px>,
}

impl OverlayProgramVector {
    pub(crate) fn check(&self) {
        let program = OverlayProgram::new(self.program.figure.id(), self.program.hold);
        let anchor = point(self.anchor);
        match &self.case {
            OverlayCase::Trace { before, steps } => {
                let trace = OverlayTrace {
                    door_program: crate::door_fixture::reference(),
                    program,
                    anchor,
                };
                trace.check(&self.id, before.as_ref(), steps);
            }
            OverlayCase::Reject(rows) => check_rejections(rows, &program, anchor),
        }
    }
}

impl OverlayTrace {
    fn admitted_before(&self, prior: &OverlayRow, id: &str) -> StationActors {
        let saved = round_trip(&roster(prior.saved(self.anchor).unwrap()));
        assert_eq!(
            Some(&saved).filter(|kept| kept.is_overlay_admitted(&self.program)),
            Some(&saved),
            "{id}: before"
        );
        saved
    }

    fn check(
        &self,
        id: &str,
        before: Option<&OverlayRow>,
        steps: &vector_file::NonEmpty<OverlayRow>,
    ) {
        let mut actors = before.map(|prior| self.admitted_before(prior, id));
        for (index, row) in steps.iter().enumerate() {
            let observation = step(row, &mut actors, self);
            let current = actors.as_ref().unwrap();
            let &overlay = current.overlay().unwrap();
            assert_eq!(
                overlay,
                row.saved(self.anchor).unwrap(),
                "{id}: cut {index}"
            );
            row.check_figure(overlay.figure(&self.program));
            row.check_turn(observation);
            let doors: Vec<DoorVariant> = current.doors().map(|door| door.variant).collect();
            assert_eq!(
                doors,
                row.door
                    .map(DoorName::variant)
                    .into_iter()
                    .collect::<Vec<_>>()
            );
        }
    }
}

fn check_rejections(
    rows: &vector_file::NonEmpty<OverlayRow>,
    program: &OverlayProgram,
    anchor: Pair<Px>,
) {
    for row in rows {
        check_rejected(row, program, anchor);
    }
}

fn check_rejected(row: &OverlayRow, program: &OverlayProgram, anchor: Pair<Px>) {
    match row.saved(anchor) {
        Ok(overlay) => {
            let saved = round_trip(&roster(overlay));
            assert_eq!(
                Some(&saved).filter(|kept| kept.is_overlay_admitted(program)),
                None,
                "{overlay:?}"
            );
        }
        Err(hold) => assert_eq!(hold, 0),
    }
}

fn step(
    row: &OverlayRow,
    actors: &mut Option<StationActors>,
    trace: &OverlayTrace,
) -> Option<TurnObservation> {
    match row.op.unwrap() {
        Operation::Place => {
            let placed = place(row, trace);
            let saved = round_trip(&placed);
            assert_eq!(
                Some(&saved).filter(|kept| kept.is_overlay_admitted(&trace.program)),
                Some(&saved)
            );
            let _ = actors.replace(placed);
            None
        }
        Operation::Hold => None,
        Operation::Turn => {
            let live = actors.as_ref().unwrap();
            let restored = round_trip(live);
            assert_eq!(
                Some(&restored).filter(|kept| kept.is_overlay_admitted(&trace.program)),
                Some(&restored)
            );
            let actual = turn(row, live, trace);
            let replay = turn(row, &restored, trace);
            assert_eq!(actual, replay);
            let _ = actors.replace(actual.actors);
            Some(actual.observation)
        }
    }
}

fn roster(overlay: ShaftOverlay) -> StationActors {
    StationActors::new(Vec::from([StationActor::Head(Box::new(
        HeadActor::Overlay(overlay),
    ))]))
    .unwrap()
}

fn round_trip(actors: &StationActors) -> StationActors {
    toml::from_str(&toml::to_string(actors).unwrap()).unwrap()
}

fn place(row: &OverlayRow, trace: &OverlayTrace) -> StationActors {
    let anchor = trace.anchor;
    let mut population = Population {
        entries: ::std::vec::Vec::from([PopulationEntry {
            family: ActorFamily::ShaftOverlay,
            place: anchor,
        }]),
        random: RandomNumber(0),
    };
    if let Some(door) = row.placed_door {
        population.entries.push(PopulationEntry {
            family: door.family(),
            place: point([49, 89]),
        });
    }
    let sets = colour_sets();
    let PopulationAnswer { placement, reply } =
        answer_population(&population, progress(row), &sets, &trace.door_program).unwrap();
    let overlay = placement.shaft_placement;
    assert_eq!(
        overlay.map(|shown| shown.upload),
        if row.upload == Some(SpriteUpload::Upload) {
            Some(OverlaySpriteUpload::Queued)
        } else {
            None
        }
    );
    assert_eq!(overlay.map(|shown| shown.door_colours.colours), row.colours);
    let first_colour = reply.colours.first().expect("missing door-colour reply");
    assert_eq!(first_colour.over, sets.owners.of(DoorOwner::Doors));
    assert_eq!(first_colour.colours, sets.doors[row.colours.unwrap()].0);
    assert_ne!(placement.actors.overlay(), None);
    if row.placed_door.is_some() {
        check_placed_door(&placement.actors, row, trace);
    }
    placement.actors
}

fn check_placed_door(actors: &StationActors, row: &OverlayRow, trace: &OverlayTrace) {
    let doors = &trace.door_program;
    let &placed = actors.doors().next().unwrap();
    let rules = Rules::default();
    assert_eq!(placed.presentation(doors).unwrap().phase, Phase::Placed);
    assert_eq!(
        placed.shot_contact(&rules, doors),
        Some(DoorContact::WithoutFigure)
    );
    let initial_actors = turn(row, actors, trace).actors;
    let &door = initial_actors.doors().next().unwrap();
    let show = door.presentation(doors).unwrap();
    match row.placed_door.unwrap() {
        DoorName::LeftDoor => {
            assert_eq!(show.phase, Phase::Starting);
            assert_eq!(initial_actors.blocking(&rules, doors), []);
            assert_eq!(
                door.shot_contact(&rules, doors),
                Some(DoorContact::Passable)
            );
        }
        DoorName::ShaftDoor => {
            assert_eq!(show.phase, Phase::Wall);
            assert_eq!(show.visibility, Visibility::Hidden);
            let [wall]: [types::Hitbox; 1] =
                initial_actors.blocking(&rules, doors).try_into().unwrap();
            assert_eq!(wall.centre, door.position);
            assert_eq!(
                door.shot_contact(&rules, doors),
                Some(DoorContact::Box(wall))
            );
        }
    }
}

fn progress(row: &OverlayRow) -> StationProgress {
    StationProgress {
        stage: row.stage.unwrap_or(Stage::Calm),
        ridley: RidleyOutcome::Undefeated,
    }
}

fn turn(row: &OverlayRow, actors: &StationActors, trace: &OverlayTrace) -> Turned {
    let anchor = trace.anchor;
    let program = &trace.program;
    let start = FrameStart {
        samus: anchor,
        presence: SamusPresence::InTheRoom,
        progress: progress(row),
        shake_frames_left: 0,
        random: 0,
    };
    let frame = take_turn(row, actors, start, trace);
    let drawn: Vec<u16> = frame
        .station
        .turns
        .iter()
        .filter_map(ActorTurn::drew)
        .collect();
    assert_eq!(drawn, row.drawn.into_iter().collect::<Vec<_>>());
    assert_eq!(frame.station.random, row.drawn.unwrap_or(start.random));
    assert_eq!(frame.station.hit, None);
    assert_eq!(frame.blocking.len(), actors.doors().count());
    let offer = frame.overlay.unwrap();
    assert_eq!(
        offer.figure,
        frame.actors.overlay().unwrap().figure(program)
    );
    let shown = ShownTurn {
        offer,
        anchor,
        turns: frame.station.turns,
    };
    Turned {
        observation: TurnObservation {
            turn: offer,
            draws: drawn.len(),
        },
        actors: shown.checked(row, frame.actors),
    }
}

fn take_turn(
    row: &OverlayRow,
    actors: &StationActors,
    start: FrameStart,
    trace: &OverlayTrace,
) -> PopulationFrame {
    let vent_content = crate::vent_fixture::vent_content();
    let inputs = TurnInputs {
        ridley: None,
        ridley_content: &ridley_content(&stand_in_content()),
        door_program: &trace.door_program,
        vent_content: &vent_content,
        overlay_program: &trace.program,
        owners: PALETTE_OWNERS,
        warning: None,
        lights: Some(LightsInputs {
            beacon: &crate::beacon(),
            stage: start.progress.stage,
            finished_frames: row.finished.unwrap_or(0),
            fade_steps_taken: match row.fading {
                Some(FadeWork::Fading) => FadeSteps::new(1).unwrap(),
                Some(FadeWork::Steady) | None => FadeSteps::NONE,
            },
        }),
        camera: trace.anchor,
        contact: None,
        view: None,
        drawn: row.drawn.unwrap_or(0),
        rules: Rules::default(),
    };
    take_population_turn(
        actors,
        &SupplementaryActors::empty(),
        ScopedFrameStart::room(start),
        inputs,
    )
    .unwrap()
}

struct ShownTurn {
    offer: OverlayTurn,
    anchor: Pair<Px>,
    turns: Vec<ActorTurn>,
}

impl ShownTurn {
    fn checked(&self, row: &OverlayRow, mut actors: StationActors) -> StationActors {
        if matches!(row.op, Some(Operation::Turn)) {
            self.check(row, &mut actors);
        }
        actors
    }

    fn check(&self, row: &OverlayRow, actors: &mut StationActors) {
        let vent_content = crate::vent_fixture::vent_content();
        let views = ShaftDrawViews {
            before: PreScrollView(self.anchor.into()),
            draw: DrawView(point([0, 0]).into()),
            refresh: ActorShake::Unasked,
        };
        let picture = ActorPictures::resolve(
            actors,
            ShownOverlay {
                turn: self.offer,
                radius: 0,
            },
            &self.turns,
            &VentDrawing {
                views,
                content: &vent_content,
                style: VENT_STYLE,
            },
        )
        .unwrap();
        let expected = row.shown.as_ref().map(|shown| FigureRequest {
            figure: shown.figure.id(),
            origin: shown_origin(shown),
            order: ShaftPictureOrder::Overlay,
        });
        assert_eq!(picture.overlay, expected);
    }
}

const fn shown_origin(shown: &ShownFigure) -> ScreenPoint {
    let [x, y] = shown.origin;
    ScreenPoint {
        x: x.cast_signed(),
        y: y.cast_signed(),
    }
}

fn check_shaken_refused(program: &OverlayProgram, placed: ShaftOverlay) {
    let overlay = ShaftOverlay {
        clock: ActorClock {
            count: placed.clock.count,
            shake: 1,
        },
        ..placed
    };
    let shaken = round_trip(&roster(overlay));
    assert_eq!(
        Some(&shaken).filter(|kept| kept.is_overlay_admitted(program)),
        None
    );
}

#[test]
fn only_fresh_admission_requires_the_full_placement_clock() {
    let program = OverlayProgram::new(FigureId(7), Frames::ONE);
    let placed = actors::shaft::overlay::place_shaft_overlay(Stage::Calm, point([17, 89])).overlay;
    check_shaken_refused(&program, placed);
    let mut actors = round_trip(&roster(continued(placed)));
    assert_eq!(
        Some(&actors).filter(|saved| saved.is_overlay_admitted(&program)),
        Some(&actors)
    );
    let offer = actors::shaft::overlay::turn_shaft_overlay(
        actors.overlay_mut().unwrap(),
        LightsInputs {
            beacon: &crate::beacon(),
            stage: Stage::Calm,
            finished_frames: 0,
            fade_steps_taken: FadeSteps::NONE,
        },
        opening_random,
        actors::shaft::overlay::OverlayModel {
            program: &program,
            rules: Rules::default(),
        },
    );
    assert_ne!(offer.figure, None, "offer.figure must not be None");
    let restored = round_trip(&actors);
    assert_eq!(restored.overlay().unwrap().clock, ActorClock::PLACED);
    assert_eq!(
        Some(&restored).filter(|kept| kept.is_overlay_admitted(&program)),
        Some(&restored)
    );
}

fn continued(placed: ShaftOverlay) -> ShaftOverlay {
    ShaftOverlay {
        clock: ActorClock {
            count: u16::MAX,
            shake: 0,
        },
        picture: Some(Cursor {
            at: At::On(StepIndex(0)),
            hold: Frames::ONE,
            counter: None,
        }),
        ..placed
    }
}

fn opening_random() -> u16 {
    panic!("opening draws no random number")
}
