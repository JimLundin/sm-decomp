use actors::bosses::ridley::outcome::CeresDefeat;
use actors::colour::PaletteOwners;
use actors::population::placing::{PopulationColourSets, RidleyRoomColours};
use actors::population::roster::{RoomActor, StationActor, StationProgress};
use actors::population::stage::{ColourSet, Stage};
use actors::vent::{FirstPuffWait, VentPhase};
use actors::{Population, PopulationAnswer, PopulationPlacement, answer_population};
use enum_map::EnumMap;
use play::{LoadedPassageRoom, RoomSequences, passage_load_handoff};
use rooms::doors::{
    Arrival, ArrivalPlacement, Axis, ColourGroup, ContentsOpportunity, ContentsProgress, Door,
    Doors, EscapeContext, EscapeRoute, Exports, FrameOfPlay, Inputs, ItemVisibility, Passage,
    PassagePublication, PassageSounds, PassageTimer, PassageWork, PendingRoomLoad, Phase, Report,
    RoomMusic, Rules, Scene, StepParts, WorkFrames,
};
use rooms::loader::LoadCarry;
use serde::{Deserialize, Serialize};
use session::modes::WorkStart;
use shared_random::{RandomNumber, RandomSequence, advance_random_by};
use sound::{MusicHeard, MusicReply, MusicWaiting};
use types::{Heading, px};

use super::{
    ActorOwner, Before, ColourOwner, DoorwayId, FIRST_RANDOM, KindName, LoadTurn, LoaderContent,
    Pair, RoomEntry, RoomLoad, SeenColours, Vector, Wrapping, actor_place, content, doorway,
    load_cases, old_palette, owner, owner_sets, owners, placement_doors, room_music, run_of,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PopulationCuts {
    id: String,
    source: String,
    entries: Vec<String>,
    continues: Option<String>,
    rules: Option<RulesRecord>,
    load: Option<Load>,
    named_field_restore: Option<NamedFieldRestore>,
    cuts: vector_file::NonEmpty<Cut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRecord {
    slide: SlideRecord,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlideRecord {
    across: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Load {
    vector: Option<String>,
    phase: PhaseName,
    ready: PassageWork,
    way: Heading,
    before: Option<Before>,
    carried: Option<RandomNumber>,
    supplied: Option<RandomNumber>,
    work_begins: Option<WorkStart>,
    work_starts: u16,
    population_seed: RandomNumber,
    random: RandomNumber,
    pending_draws: u16,
    family_first_waits: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedFieldRestore {
    phase: PhaseName,
    n: u8,
    placed: ArrivalPlacement,
    slide_frames: u16,
    contents: ContentsProgress,
    random: RandomNumber,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    phase: PhaseName,
    n: Option<u8>,
    work_begins: WorkStart,
    ready: PassageWork,
    contents: ContentsProgress,
    restore_before: Option<Restore>,
    after: AfterCut,
}

#[derive(Deserialize)]
enum Restore {
    Restore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AfterCut {
    phase: PhaseName,
    n: u8,
    slide_frames: Option<u16>,
    population_seed: Option<RandomNumber>,
    random: RandomNumber,
    pending_draws: u16,
    opportunities: Vec<ContentsOpportunity>,
    spent: u16,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum PhaseName {
    Building,
    SettingOff,
    Arriving,
    Landing,
}

impl PhaseName {
    fn check(self, stage: &Passage, n: Option<u8>, id: &str) {
        let phase = stage.phase;
        let observed = ObservedPhase::of(phase);
        assert_eq!(
            observed.map(|seen| seen.name),
            Some(self),
            "{id}: expected {self:?}, got {phase:?}"
        );
        assert_eq!(observed.and_then(|seen| seen.n), n, "{id}: {self:?} work");
    }
}

#[derive(Clone, Copy)]
struct ObservedPhase {
    name: PhaseName,
    n: Option<u8>,
}

impl ObservedPhase {
    const fn of(phase: Phase) -> Option<Self> {
        match phase {
            Phase::BUILDING => Some(Self::without_work(PhaseName::Building)),
            Phase::BeforeTheSlide(WorkFrames::HIGHEST) => {
                Some(Self::without_work(PhaseName::SettingOff))
            }
            Phase::Arriving { n: frame, .. } => {
                Some(Self::working(PhaseName::Arriving, frame.get()))
            }
            Phase::Landing(frame) => Some(Self::working(PhaseName::Landing, frame.get())),
            Phase::BeforeTheSlide(_)
            | Phase::Brightening(_)
            | Phase::Darkening(_)
            | Phase::Music { .. }
            | Phase::Quieting { .. }
            | Phase::Squaring => None,
        }
    }

    const fn without_work(name: PhaseName) -> Self {
        Self { name, n: None }
    }

    const fn working(name: PhaseName, n: u8) -> Self {
        Self { name, n: Some(n) }
    }
}

impl PopulationCuts {
    fn rules(&self) -> Rules {
        let reference = Rules::default();
        let Some(record) = &self.rules else {
            return reference;
        };
        Rules {
            slide_length: reference.slide_length.map(|axis, fallback| match axis {
                Axis::Across => record.slide.across,
                Axis::DownUp => fallback,
            }),
            ..reference
        }
    }

    fn begin_load(&self, load: &Load, vectors: &[Vector], content: &LoaderContent) -> LivePassage {
        assert_eq!(
            load.vector, self.continues,
            "{}: load continuation",
            self.id
        );
        assert_ne!(
            load.before.is_some(),
            load.vector.is_some(),
            "{}: expected one load request",
            self.id
        );
        let before = match &load.before {
            Some(before) => before,
            None => {
                let id = load.vector.as_ref().expect("a load names its vector");
                &vectors.iter().find(|row| &row.id == id).unwrap().before
            }
        };
        load.begin(self, before, content)
    }

    fn start(&self, vectors: &[Vector], content: &LoaderContent) -> LivePassage {
        assert_ne!(
            self.load.is_some(),
            self.named_field_restore.is_some(),
            "{}: expected one passage start",
            self.id
        );
        match &self.load {
            Some(load) => self.begin_load(load, vectors, content),
            None => self
                .named_field_restore
                .as_ref()
                .expect("a passage start restores")
                .restore(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    doors: Doors,
    random: RandomSequence,
}

struct LivePassage {
    checkpoint: Checkpoint,
    scene: Scene,
    music: RoomMusic,
    placement_seed: Option<RandomNumber>,
}

impl LivePassage {
    fn new(doors: Doors, number: RandomNumber) -> Self {
        let her = Pair {
            x: px(Wrapping(0xEC)),
            y: px(Wrapping(0x94)),
        };
        Self {
            checkpoint: Checkpoint {
                doors,
                random: RandomSequence { number },
            },
            scene: Scene {
                her,
                seen: Pair {
                    x: Wrapping(0xEC),
                    y: Wrapping(0x94),
                },
                camera: Pair {
                    x: px(Wrapping(0)),
                    y: px(Wrapping(0)),
                },
                palettes: render::Palettes {
                    current: old_palette(),
                    target: old_palette(),
                },
            },
            music: room_music("None", "None"),
            placement_seed: None,
        }
    }

    fn passage(&self) -> &Passage {
        let passage = match &self.checkpoint.doors {
            Doors::Passing(passage) => Some(passage),
            Doors::Play => None,
        };
        passage.expect("expected a live passage")
    }

    fn restore(&mut self) {
        let saved = toml::to_string(&self.checkpoint).unwrap();
        self.checkpoint = toml::from_str(&saved).unwrap();
    }

    fn cut(mut self, input: &Cut, rules: &Rules, id: &str) -> Self {
        if input.restore_before.is_some() {
            self.restore();
        }
        input.phase.check(self.passage(), input.n, id);
        let next = self.stepped(input, rules, id);
        input.after.check_passage(&next, id);
        next
    }

    fn stepped(self, input: &Cut, rules: &Rules, id: &str) -> Self {
        let Self {
            checkpoint: Checkpoint { doors, random },
            scene,
            music,
            placement_seed,
        } = self;
        let sequences = RoomSequences {
            carried: random,
            supplied: None,
        }
        .opening(input.work_begins);
        let StepParts {
            doors: next_doors,
            scene: next_scene,
            report,
        } = step(
            PassagePopulationTurn::cut(doors, scene, input),
            &music,
            rules,
        )
        .into_parts()
        .unwrap();
        assert_eq!(report.load, None, "{id}: only Building asks for a load");
        let carried = input
            .after
            .check_draws(Drawn { sequences, report }, placement_seed, id);
        Self {
            checkpoint: Checkpoint {
                doors: next_doors,
                random: carried,
            },
            scene: next_scene,
            music,
            placement_seed,
        }
    }
}

struct Drawn {
    sequences: RandomSequence,
    report: Report,
}

impl AfterCut {
    fn check_draws(
        &self,
        drawn: Drawn,
        placement_seed: Option<RandomNumber>,
        id: &str,
    ) -> RandomSequence {
        let Drawn {
            mut sequences,
            report,
        } = drawn;
        let prepared_seed =
            placement_seed.filter(|_| report.contents.contains(&ContentsOpportunity::Population));
        assert_eq!(report.contents, self.opportunities, "{id}: opportunities");
        assert_eq!(
            self.population_seed, prepared_seed,
            "{id}: a prepared population has a seed at its placement cut"
        );
        if let Some(seed) = self.population_seed {
            assert_eq!(sequences.number, seed, "{id}: number at placement");
            assert_eq!(placement_seed, Some(seed), "{id}: family's placement seed");
        }
        advance_random_by(&mut sequences, report.population_draws);
        assert_eq!(sequences.number, self.random, "{id}: carried number");
        assert_eq!(report.population_draws, self.spent, "{id}: spent draws");
        sequences
    }

    fn check_passage(&self, live: &LivePassage, id: &str) {
        let passage = live.passage();
        self.phase.check(passage, Some(self.n), id);
        assert_eq!(
            passage.pending_draws, self.pending_draws,
            "{id}: pending draws"
        );
        if let Some(slide_frames) = self.slide_frames {
            assert_eq!(passage.slide_frames, slide_frames, "{id}: slide frames");
        }
    }
}

struct PassagePopulationTurn {
    doors: Doors,
    scene: Scene,
    ready: PassageWork,
    contents: ContentsProgress,
}

impl PassagePopulationTurn {
    const fn cut(doors: Doors, scene: Scene, input: &Cut) -> Self {
        Self {
            doors,
            scene,
            ready: input.ready,
            contents: input.contents,
        }
    }
}

fn step(
    PassagePopulationTurn {
        doors,
        scene,
        ready,
        contents,
    }: PassagePopulationTurn,
    room_music: &RoomMusic,
    rules: &Rules,
) -> Exports {
    let reply = MusicReply {
        waiting: MusicWaiting::Ready,
        set: None,
        track: MusicHeard::Silence,
    };
    let input = Inputs {
        play: FrameOfPlay {
            reached: &[],
            door_cells: &[],
            here_dark: ItemVisibility::Visible,
        },
        turn_ready: ready,
        publishes: PassagePublication::Held,
        sounds_sent: PassageSounds::Sent,
        timer_running: PassageTimer::Dormant,
        doorway: None,
        groups: std::array::repeat(ColourGroup::Other),
        music_reply: &reply,
        room_music,
        contents,
        escape: EscapeContext::NoEscape,
    };
    doors.step(scene, &input, rules)
}

fn arriving(doorway: DoorwayId, way: Heading) -> Passage {
    Passage {
        arrival: Some(Arrival {
            way,
            view: Pair {
                x: Wrapping(0x100),
                y: Wrapping(0),
            },
            speed: None,
            spawn: None,
            escape_route: EscapeRoute::Elsewhere,
        }),
        ..Passage::through(Door {
            doorway,
            items_dark: ItemVisibility::Visible,
        })
    }
}

impl NamedFieldRestore {
    fn restore(&self) -> LivePassage {
        assert_eq!(self.phase, PhaseName::Arriving);
        let passage = Passage {
            phase: Phase::Arriving {
                placed: self.placed,
                n: WorkFrames::new(self.n).unwrap(),
            },
            contents: self.contents,
            slide_frames: self.slide_frames,
            ..arriving(doorway("IntoShaft"), Heading::Right)
        };
        let mut live = LivePassage::new(Doors::Passing(passage), self.random);
        live.restore();
        assert_eq!(live.passage().pending_draws, 0);
        assert_eq!(live.passage().contents, self.contents);
        assert_eq!(live.checkpoint.random.number, self.random);
        live
    }
}

const fn door_colours(set: ColourSet) -> SeenColours {
    match set {
        ColourSet::Calm | ColourSet::Escape => SeenColours::BLACK,
    }
}

fn colour_sets() -> PopulationColourSets {
    let actor_owner = |name| {
        let actor = match owner(name) {
            ColourOwner::Actor(owner) => Some(owner),
            ColourOwner::Tiles
            | ColourOwner::Beam
            | ColourOwner::Suit
            | ColourOwner::Flashing
            | ColourOwner::Common => None,
        };
        actor.expect("a population colour owner")
    };
    PopulationColourSets {
        doors: EnumMap::from_fn(door_colours),
        ridley_room: RidleyRoomColours {
            baby: SeenColours::BLACK,
            his_door: SeenColours::BLACK,
        },
        owners: PaletteOwners {
            doors: actor_owner("DroneOwner"),
            his_door: ActorOwner(0),
            baby: ActorOwner(0),
            ridley: ActorOwner(0),
            ridley_species: ActorOwner(0),
            flyby: ActorOwner(0),
            wall_tiles: ActorOwner(0),
        },
    }
}

#[derive(Debug, PartialEq, Eq)]
struct VentWait {
    position: Pair<types::Px>,
    phase: VentPhase,
}

fn check_waits(placed: &PopulationPlacement, expected: &[u8], id: &str) {
    let vents: Vec<VentWait> = placed
        .actors
        .occupied()
        .into_iter()
        .filter_map(|(_, actor)| match actor {
            StationActor::Room(RoomActor::Vent(vent)) => Some(VentWait {
                position: vent.position,
                phase: vent.phase,
            }),
            StationActor::Head(_) | StationActor::Room(_) => None,
        })
        .collect();
    let expected_rows: Vec<VentWait> = expected
        .iter()
        .copied()
        .enumerate()
        .map(|(index, wait)| VentWait {
            position: actor_place(index),
            phase: VentPhase::Placed(FirstPuffWait::new(wait).expect("a first puff wait")),
        })
        .collect();
    assert_eq!(
        vents, expected_rows,
        "{id}: each new vent is still placed, with its wait in allocation order"
    );
}

impl Load {
    fn begin(
        &self,
        case: &PopulationCuts,
        before: &Before,
        content: &LoaderContent,
    ) -> LivePassage {
        let id = case.id.as_str();
        let rules = &case.rules();
        assert_eq!(before.kind, KindName::Passage, "{id}: a passage load");
        let requested = doorway(before.doorway.as_deref().unwrap());
        let live = self.live(requested, id);
        let carried = LoadCarry {
            random: self.opening(&live),
            palettes: live.scene.palettes.clone(),
        };
        let mut exports = self.asked(live, rules);
        self.check_asked(&exports.report, requested, id);
        let loaded = load_room(exports.room_load(), content, before, &carried);
        self.check_loaded(&loaded, id);
        self.install(exports, loaded, id)
    }

    fn live(&self, requested: DoorwayId, id: &str) -> LivePassage {
        let passage = Passage {
            phase: Phase::BUILDING,
            ..arriving(requested, self.way)
        };
        let live = LivePassage::new(
            Doors::Passing(passage),
            match self.carried {
                Some(carried) => carried,
                None => RandomNumber(FIRST_RANDOM),
            },
        );
        self.phase.check(live.passage(), None, id);
        live
    }

    fn opening(&self, live: &LivePassage) -> RandomSequence {
        RoomSequences {
            carried: live.checkpoint.random,
            supplied: self.supplied.map(|number| RandomSequence { number }),
        }
        .opening(self.work_begins.unwrap_or(WorkStart::Continues))
    }

    fn asked(&self, live: LivePassage, rules: &Rules) -> Exports {
        step(
            PassagePopulationTurn {
                doors: live.checkpoint.doors,
                scene: live.scene,
                ready: self.ready,
                contents: ContentsProgress::BeforeSet,
            },
            &live.music,
            rules,
        )
    }

    fn check_asked(&self, report: &Report, requested: DoorwayId, id: &str) {
        assert_eq!(report.load, Some(requested), "{id}: the load request");
        assert_eq!(report.population_draws, 0, "{id}: draws due at the load");
        assert_eq!(
            Phase::POPULATION_WORK_STARTS.get(),
            self.work_starts,
            "{id}: work starts from Building to Population"
        );
    }

    fn check_loaded(&self, loaded: &LoadedRoom, id: &str) {
        let arrival = &loaded.built.arrival;
        let completion = arrival.completion.as_ref().unwrap();
        assert_eq!(
            completion.pending_draws, self.pending_draws,
            "{id}: offered draws"
        );
        assert_eq!(
            arrival.random.number, self.random,
            "{id}: shared number after the load"
        );
        assert_eq!(
            arrival.population.random, self.population_seed,
            "{id}: seed recorded on arrival"
        );
        check_waits(&loaded.population.placed, &self.family_first_waits, id);
        assert_eq!(
            loaded.population.family_seed, self.population_seed,
            "{id}: seed supplied to Actors"
        );
    }

    fn install(&self, exports: Exports, loaded: LoadedRoom, id: &str) -> LivePassage {
        let LoadedRoom {
            built,
            population: PlacedPopulation { family_seed, .. },
        } = loaded;
        let arrival = built.arrival;
        let StepParts {
            doors,
            scene: held_scene,
            ..
        } = exports.into_parts().unwrap();
        let installed = LivePassage {
            checkpoint: Checkpoint {
                doors,
                random: arrival.random,
            },
            scene: Scene {
                palettes: arrival.palettes,
                ..held_scene
            },
            music: built.music,
            placement_seed: Some(family_seed),
        };
        assert_eq!(
            installed.passage().pending_draws,
            self.pending_draws,
            "{id}: installed draws"
        );
        assert_eq!(
            installed.passage().contents,
            ContentsProgress::BeforeSet,
            "{id}: installed progress"
        );
        installed
    }
}

struct PlacedPopulation {
    placed: PopulationPlacement,
    family_seed: RandomNumber,
}

impl PlacedPopulation {
    fn answer(population: &Population, station: StationProgress) -> Option<PopulationAnswer<Self>> {
        let PopulationAnswer {
            placement: placed,
            reply,
        } = answer_population(
            population,
            station,
            &colour_sets(),
            &placement_doors::program(),
        )?;
        let placement = Self {
            placed,
            family_seed: population.random,
        };
        Some(PopulationAnswer { placement, reply })
    }
}

struct LoadedRoom {
    built: RoomEntry,
    population: PlacedPopulation,
}

fn load_room(
    ask: Option<PendingRoomLoad<'_>>,
    content: &LoaderContent,
    before: &Before,
    carried: &LoadCarry,
) -> LoadedRoom {
    let run = run_of(before);
    let ridley = CeresDefeat::MainBoss.outcome(&run.defeated);
    let station = StationProgress {
        stage: Stage::Calm,
        ridley,
    };
    let held = owners();
    passage_load_handoff(ask, |doorway| {
        let turn = LoadTurn {
            load: RoomLoad::Passage {
                doorway,
                work_starts: Phase::POPULATION_WORK_STARTS,
            },
            content,
            owner_sets: &owner_sets(),
            run: &run,
        };
        let resolved = turn.resolve(
            carried,
            rooms::ceres_setup::haze_colour(ridley),
            |population| PlacedPopulation::answer(population, station),
        )?;
        let room = resolved.expect("a passage installs a whole room");
        let population = room.placed;
        let built = RoomEntry::build(room.parts, Some(&held.blocks.screens), held.view);
        Ok::<LoadedPassageRoom<LoadedRoom>, rooms::RoomLoadRefusal>(LoadedPassageRoom {
            completion: built.arrival.completion.clone(),
            output: LoadedRoom { built, population },
        })
    })
    .unwrap()
    .expect("the matching completion releases the room")
}

#[test]
fn population_draws_belong_to_the_reported_placement_cut() {
    let rows = load_cases();
    let content = content();
    assert_ne!(rows.population_cuts.len(), 0, "the file holds no cases");
    for row in rows.population_cuts {
        vector_file::check_source(&row.id, &row.source).expect("the case source is recognized");
        assert_ne!(row.entries.len(), 0, "{}", row.id);
        let rules = row.rules();
        let id = &row.id;
        let start = row.start(&rows.vector, &content);
        let _ = row
            .cuts
            .iter()
            .enumerate()
            .fold(start, |live, (cut, input)| {
                live.cut(input, &rules, &format!("{id} cut {cut}"))
            });
    }
}
