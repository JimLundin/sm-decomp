use core::fmt;
use core::num::Wrapping;
use scenes::flashback::{
    Art, Brain, BrainPhase, BurstPlace, ClipImage, DrawRank, Effects, EncounterContent,
    EncounterState, FightCue, FightDrawing, FlashBeats, FlashbackBurst, PairSchedule, PendingStart,
    PriorHits, Ring, RingLook, RingMotion, RingPath, RoomBackgroundY, Rules, can_admit, pictures,
};
use std::collections::HashMap;
use std::hash::Hash;

use enum_map::{Enum, EnumMap};
use serde::Deserialize;
use types::program::clip::{Clip, START, show};
use types::program::{At, Cursor, Frames, Program, Row, Step, StepIndex, Times};
use types::{Pair, Parts};

use super::{
    DrawDoc, InputsDoc, StateDoc, burst_step_of, cursor, draw_doc, hold, normal_palette, run_step,
    state_of, step_of, vectors,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PicturePrograms {
    brain: Vec<ShowRow<ClipImage>>,
    ring: Vec<RingRow>,
    first_moving: usize,
    small: Vec<ShowRow<BurstImage>>,
    large: Vec<ShowRow<BurstImage>>,
}

#[derive(Deserialize)]
struct ShowRow<T> {
    image: T,
    hold: Frames,
}

#[derive(Deserialize)]
struct RingRow {
    image: ClipImage,
    hold: Frames,
    motion: RingMotion,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
enum BurstImage {
    Drawing(ClipImage),
    Blank(EmptyPicture),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum EmptyPicture {
    Blank,
}

impl BurstImage {
    fn image(self) -> Option<ClipImage> {
        match self {
            Self::Drawing(image) => Some(image),
            Self::Blank(EmptyPicture::Blank) => None,
        }
    }
}

fn looping<T: Row>(rows: Vec<Step<Clip<T>>>, loops_to: usize) -> Program<Clip<T>> {
    Program(
        rows.into_iter()
            .chain([Step::Goto(StepIndex(loops_to))])
            .collect(),
    )
}

fn burst_program(rows: Vec<ShowRow<BurstImage>>) -> Program<Clip<Option<ClipImage>>> {
    looping(
        rows.into_iter()
            .map(|row| show(row.image.image(), row.hold))
            .collect(),
        0,
    )
}

impl PicturePrograms {
    fn content(self) -> EncounterContent {
        EncounterContent {
            normal_palette: normal_palette(),
            brain: looping(
                self.brain
                    .into_iter()
                    .map(|row| show(row.image, row.hold))
                    .collect(),
                0,
            ),
            ring: looping(
                self.ring
                    .into_iter()
                    .map(
                        |RingRow {
                             image,
                             hold,
                             motion,
                         }| show(RingLook { image, motion }, hold),
                    )
                    .collect(),
                self.first_moving,
            ),
            small_burst: burst_program(self.small),
            large_burst: burst_program(self.large),
        }
    }
}

pub(crate) fn reference_content() -> EncounterContent {
    let breath = [1, 2, 3, 2].map(|image| show(ClipImage(image), hold(16)));
    let form = [1, 2, 3].map(|image| RingLook {
        image: ClipImage(image),
        motion: RingMotion::Forming,
    });
    let move_ring = [2, 1, 2, 3].map(|image| RingLook {
        image: ClipImage(image),
        motion: RingMotion::Moving,
    });
    let first_moving = form.len();
    let burst = |frames| {
        looping(
            (1..=6)
                .map(move |image| show(Some(ClipImage(image)), hold(frames)))
                .chain([show(None, hold(16))])
                .collect(),
            0,
        )
    };
    EncounterContent {
        normal_palette: normal_palette(),
        brain: looping(breath.into(), 0),
        ring: looping(
            form.into_iter()
                .chain(move_ring)
                .map(|look| show(look, hold(10)))
                .collect(),
            first_moving,
        ),
        small_burst: burst(3),
        large_burst: burst(6),
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
struct BrainShow {
    step: usize,
    hold: Frames,
    image: ClipImage,
}

impl fmt::Debug for BrainShow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.step)
            .field(&self.hold)
            .field(&self.image)
            .finish()
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
struct BurstShow {
    step: i8,
    hold: Frames,
    image: BurstImage,
}

impl fmt::Debug for BurstShow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.step)
            .field(&self.hold)
            .field(&self.image)
            .finish()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgramTrace {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    restore_after: usize,
    before: StateDoc,
    steps: vector_file::NonEmpty<Opportunity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opportunity {
    inputs: InputsDoc,
    expect: Picture,
    cue: Option<FightCue>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Picture {
    Brain(BrainShow),
    Ring {
        path: RingPath,
        show: RingObservation,
    },
    Bursts {
        small_low: BurstShow,
        large_center: BurstShow,
        brain: Option<BrainShow>,
    },
    Draw(Vec<DrawDoc>),
}

#[derive(Deserialize, PartialEq, Eq)]
struct RingObservation {
    step: usize,
    hold: Frames,
    image: ClipImage,
    x: u16,
    fraction_x: u16,
    y: u16,
    fraction_y: u16,
}

impl fmt::Debug for RingObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.step)
            .field(&self.hold)
            .field(&self.image)
            .field(&self.x)
            .field(&self.fraction_x)
            .field(&self.y)
            .field(&self.fraction_y)
            .finish()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Cut {
    state: EncounterState,
    effects: Option<Effects>,
    drawings: Vec<FightDrawing>,
}

impl Cut {
    fn brain(&self) -> Option<BrainShow> {
        let brain = self.state.brain?;
        let drawing = self
            .drawings
            .iter()
            .find(|drawing| drawing.art == Art::MotherBrain)?;
        Some(BrainShow {
            step: step_of(brain.breath),
            hold: brain.breath.hold,
            image: drawing.image,
        })
    }

    fn check_brain(&self, expected: Option<BrainShow>, label: &str) {
        if let Some(show) = expected {
            assert_eq!(self.brain(), Some(show), "{label} brain");
        }
    }

    fn ring(&self, path: RingPath) -> Option<RingObservation> {
        let ring = self.state.rings[path]?;
        let drawing = self
            .drawings
            .iter()
            .find(|drawing| drawing.art == Art::Ring(path))?;
        let types::FixedWords {
            pixel: x,
            sub: fraction_x,
        } = ring.position.x.words();
        let types::FixedWords {
            pixel: y,
            sub: fraction_y,
        } = ring.position.y.words();
        assert_eq!((drawing.at.x.0, drawing.at.y.0), (x, y));
        Some(RingObservation {
            step: step_of(ring.clip),
            hold: ring.clip.hold,
            image: drawing.image,
            x,
            fraction_x,
            y,
            fraction_y,
        })
    }

    fn burst(&self, place: BurstPlace) -> Option<BurstShow> {
        let burst = self.state.bursts[place]?;
        let drawing = self.drawings.iter().find(
            |drawing| matches!(drawing.art, Art::FlashbackBurst { place: at, .. } if at == place),
        );
        let image = match drawing {
            Some(visible) => {
                assert_eq!(visible.at, burst.at);
                BurstImage::Drawing(visible.image)
            }
            None => BurstImage::Blank(EmptyPicture::Blank),
        };
        Some(BurstShow {
            step: burst_step_of(burst.clip),
            hold: burst.clip.hold,
            image,
        })
    }
}

impl Picture {
    fn check(&self, cut: &Cut, label: &str) {
        match self {
            Self::Brain(show) => assert_eq!(cut.brain().as_ref(), Some(show), "{label} brain"),
            Self::Ring { path, show } => {
                assert_eq!(cut.ring(*path).as_ref(), Some(show), "{label} ring");
            }
            Self::Bursts {
                small_low,
                large_center,
                brain,
            } => {
                assert_eq!(
                    cut.burst(BurstPlace::Low).as_ref(),
                    Some(small_low),
                    "{label} low"
                );
                assert_eq!(
                    cut.burst(BurstPlace::Centre).as_ref(),
                    Some(large_center),
                    "{label} centre"
                );
                cut.check_brain(brain.as_ref().copied(), label);
            }
            Self::Draw(expected) => {
                let actual = Vec::from_iter(cut.drawings.iter().copied().map(draw_doc));
                assert_eq!(&actual, expected, "{label} drawings");
            }
        }
    }
}

impl Opportunity {
    fn cut(&self, state: &mut EncounterState, content: &EncounterContent, label: &str) -> Cut {
        let before = state.clone();
        let effects = run_step(state, Rules::REFERENCE, &self.inputs, content);
        let cut = Cut {
            drawings: pictures(state, content),
            state: state.clone(),
            effects,
        };
        self.check(&cut, &before, label);
        cut
    }

    fn check(&self, cut: &Cut, before: &EncounterState, label: &str) {
        self.expect.check(cut, label);
        assert_eq!(
            cut.effects.and_then(|effects| effects.intro),
            self.cue,
            "{label} cue"
        );
        if self.inputs.beat == Some(super::EncounterBeat::Held) {
            self.check_held(cut, before, label);
        }
    }

    fn check_held(&self, cut: &Cut, before: &EncounterState, label: &str) {
        assert_eq!(cut.effects, None, "{label} held effects");
        if self.inputs.start_at.is_none() {
            assert_eq!(&cut.state, before, "{label} held state");
        }
    }
}

impl ProgramTrace {
    fn run(&self, mut state: EncounterState, content: &EncounterContent, after: usize) -> Vec<Cut> {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        self.steps
            .iter()
            .skip(after)
            .enumerate()
            .map(|(index, step)| step.cut(&mut state, content, &format!("{} cut {index}", self.id)))
            .collect()
    }

    fn check(&self, content: &EncounterContent) {
        assert_eq!(self.source, "constructed", "{}", self.id);
        let cuts = self.run(state_of(&self.before), content, 0);
        let after = self.restore_after.saturating_add(1);
        let (prefix, suffix) = cuts
            .split_at_checked(after)
            .expect("the restore cut exists");
        assert_ne!(suffix.len(), 0, "{} needs cuts after restore", self.id);
        let checkpoint = &prefix.last().unwrap().state;
        let saved = toml::to_string(checkpoint).expect("the encounter state saves");
        let TomlCheckpoint(restored) =
            toml::from_str(&saved).expect("the encounter state restores");
        assert_eq!(&restored, checkpoint, "{} saved state", self.id);
        assert_eq!(
            Some(&restored).filter(|kept| can_admit(kept, content)),
            Some(&restored),
            "{} admits checkpoint",
            self.id
        );
        let restored_cuts = self.run(restored, content, prefix.len());
        assert_eq!(restored_cuts, suffix, "{} restored suffix", self.id);
    }
}

#[derive(Deserialize)]
#[serde(from = "EncounterCheckpoint")]
struct TomlCheckpoint(EncounterState);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EncounterCheckpoint {
    start: PendingStart,
    background_y: RoomBackgroundY,
    brain: Option<Brain>,
    next_pair: Option<PairSchedule>,
    rings: HashMap<RingPath, Ring>,
    bursts: HashMap<BurstPlace, FlashbackBurst>,
}

impl From<EncounterCheckpoint> for TomlCheckpoint {
    fn from(checkpoint: EncounterCheckpoint) -> Self {
        let EncounterCheckpoint {
            start,
            background_y,
            brain,
            next_pair,
            rings,
            bursts,
        } = checkpoint;
        Self(EncounterState {
            start,
            background_y,
            brain,
            next_pair,
            rings: occupied_places(rings),
            bursts: occupied_places(bursts),
        })
    }
}

fn occupied_places<K: Enum + Eq + Hash, T>(occupied: HashMap<K, T>) -> EnumMap<K, Option<T>> {
    occupied
        .into_iter()
        .map(|(place, picture)| (place, Some(picture)))
        .collect()
}

#[test]
fn each_picture_step_needs_an_input_and_an_observation() {
    let row = "inputs = {}\nexpect = { Draw = [] }";
    assert_eq!(
        toml::from_str::<Opportunity>(row).err(),
        None,
        "complete picture step"
    );
    for broken in [
        "inputs = {}",
        "expect = { Draw = [] }",
        "inputs = {}\nexpect = {}",
    ] {
        assert_ne!(
            toml::from_str::<Opportunity>(broken).err(),
            None,
            "invalid picture step"
        );
    }
}

#[test]
fn picture_programs_run_and_restore() {
    let file = vectors();
    let content = file.picture_programs.content();
    for trace in file.picture_program {
        trace.check(&content);
    }
}

fn with_brain(state: &EncounterState, breath: Cursor) -> EncounterState {
    let base = state.clone();
    EncounterState {
        brain: Some(Brain {
            phase: BrainPhase::Endures {
                hits: PriorHits::NONE,
            },
            flash: FlashBeats::NONE,
            breath,
        }),
        ..base
    }
}

fn with_first_ring(state: &EncounterState, clip: Cursor) -> EncounterState {
    let base = state.clone();
    let rings = base.rings.map(|path, _| match path {
        RingPath::FirstToward => Some(Ring {
            position: Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
            clip,
            rank: DrawRank::FOREMOST,
        }),
        RingPath::FirstAcross | RingPath::SecondToward | RingPath::SecondAcross => None,
    });
    EncounterState { rings, ..base }
}

fn burst_state(&BurstAdmissionCase { place, clip }: &BurstAdmissionCase) -> EncounterState {
    let state = EncounterState::before_encounter(RoomBackgroundY(0));
    let burst = FlashbackBurst {
        at: Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
        clip,
        rank: DrawRank::FOREMOST,
    };
    EncounterState {
        bursts: state
            .bursts
            .map(|at, slot| if at == place { Some(burst) } else { slot }),
        ..state
    }
}

#[test]
fn active_brain_and_rings_require_shows_within_their_holds() {
    let content = vectors().picture_programs.content();
    let state = EncounterState::before_encounter(RoomBackgroundY(0));
    assert_eq!(
        Some(&state).filter(|kept| can_admit(kept, &content)),
        Some(&state),
        "the scene admits its own state"
    );
    let admitted_brain: Vec<Cursor> = [cursor(0, 2), cursor(0, 3), cursor(2, 1), START]
        .into_iter()
        .filter(|&breath| can_admit(&with_brain(&state, breath), &content))
        .collect();
    assert_eq!(admitted_brain, [cursor(0, 2)], "brain cursors");

    let admitted_ring: Vec<Cursor> = [cursor(1, 3), cursor(1, 4), cursor(4, 1), START]
        .into_iter()
        .filter(|&clip| can_admit(&with_first_ring(&state, clip), &content))
        .collect();
    assert_eq!(admitted_ring, [cursor(1, 3)], "ring cursors");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BurstAdmissionCase {
    place: BurstPlace,
    clip: Cursor,
}

fn waiting_cursor(beats: u16) -> Cursor {
    Cursor {
        hold: hold(beats),
        ..START
    }
}

const fn burst_case(place: BurstPlace, clip: Cursor) -> BurstAdmissionCase {
    BurstAdmissionCase { place, clip }
}

fn burst_candidates() -> [BurstAdmissionCase; 11] {
    [
        burst_case(BurstPlace::Low, waiting_cursor(8)),
        burst_case(BurstPlace::Near, waiting_cursor(8)),
        burst_case(BurstPlace::Low, waiting_cursor(9)),
        burst_case(BurstPlace::Low, cursor(0, 2)),
        burst_case(BurstPlace::Low, cursor(0, 3)),
        burst_case(BurstPlace::Centre, cursor(0, 3)),
        burst_case(BurstPlace::Centre, cursor(1, 2)),
        burst_case(BurstPlace::Centre, cursor(1, 3)),
        burst_case(BurstPlace::Centre, cursor(2, 1)),
        BurstAdmissionCase {
            place: BurstPlace::Low,
            clip: Cursor {
                at: At::Before(StepIndex(1)),
                ..START
            },
        },
        BurstAdmissionCase {
            place: BurstPlace::Low,
            clip: Cursor {
                counter: Times::new(1),
                ..START
            },
        },
    ]
}

#[test]
fn burst_cursors_use_their_places_delay_and_program() {
    let content = vectors().picture_programs.content();
    let admitted = Vec::from_iter(
        burst_candidates()
            .into_iter()
            .filter(|case| can_admit(&burst_state(case), &content)),
    );
    assert_eq!(
        admitted,
        [
            burst_case(BurstPlace::Low, waiting_cursor(8)),
            burst_case(BurstPlace::Low, cursor(0, 2)),
            burst_case(BurstPlace::Centre, cursor(0, 3)),
            burst_case(BurstPlace::Centre, cursor(1, 2)),
        ]
    );
}
