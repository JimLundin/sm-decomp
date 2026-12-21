use core::num::Wrapping;
use scenes::flashback::{
    Art, Brain, BrainPhase, BurstPlace, ClipImage, DrawRank, Effects, EncounterContent,
    EncounterState, FightCue, FightDrawing, FlashBeats, FlashbackBurst, PairSchedule, PendingStart,
    PriorHits, Ring, RingLook, RingMotion, RingPath, RoomBackgroundY, Rules, admits, pictures,
};
use std::collections::BTreeMap;

use enum_map::{Enum, EnumMap};
use serde::de::value::StringDeserializer;
use serde::{Deserialize, Deserializer};
use types::program::clip::{Clip, START, show};
use types::program::{At, Cursor, Frames, Program, Row, Step, StepIndex, Times};
use types::{Pair, Parts};

use super::{
    DrawDoc, InputsDoc, RING_NAMES, StateDoc, burst_step_of, by_name, cursor, draw_doc, hold,
    normal_palette, run_step, state_of, step_of, vectors,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PicturePrograms {
    brain: Vec<(ClipImage, Frames)>,
    ring: Vec<(ClipImage, Frames, RingMotion)>,
    first_moving: usize,
    small: Vec<(BurstImage, Frames)>,
    large: Vec<(BurstImage, Frames)>,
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

fn looping<T: Row>(
    rows: impl IntoIterator<Item = (T, Frames)>,
    loops_to: usize,
) -> Program<Clip<T>> {
    Program(
        rows.into_iter()
            .map(|(image, frames)| show(image, frames))
            .chain([Step::Goto(StepIndex(loops_to))])
            .collect(),
    )
}

impl PicturePrograms {
    fn content(self) -> EncounterContent {
        EncounterContent {
            normal_palette: normal_palette(),
            brain: looping(self.brain, 0),
            ring: looping(
                self.ring
                    .into_iter()
                    .map(|(image, hold, motion)| (RingLook { image, motion }, hold)),
                self.first_moving,
            ),
            small_burst: looping(
                self.small
                    .into_iter()
                    .map(|(image, frames)| (image.image(), frames)),
                0,
            ),
            large_burst: looping(
                self.large
                    .into_iter()
                    .map(|(image, frames)| (image.image(), frames)),
                0,
            ),
        }
    }
}

pub(super) fn reference_content() -> EncounterContent {
    let breath = [1, 2, 3, 2].map(|image| (ClipImage(image), hold(16)));
    let form = [1, 2, 3].map(|image| (ClipImage(image), hold(10), RingMotion::Forming));
    let move_ring = [2, 1, 2, 3].map(|image| (ClipImage(image), hold(10), RingMotion::Moving));
    let burst = |frames| {
        (1..=6)
            .map(move |image| (BurstImage::Drawing(ClipImage(image)), hold(frames)))
            .chain([(BurstImage::Blank(EmptyPicture::Blank), hold(16))])
            .collect()
    };
    PicturePrograms {
        brain: breath.into(),
        ring: form.into_iter().chain(move_ring).collect(),
        first_moving: form.len(),
        small: burst(3),
        large: burst(6),
    }
    .content()
}

type BrainShow = (usize, Frames, ClipImage);
type RingShow = (usize, Frames, ClipImage, u16, u16, u16, u16);
type BurstShow = (i8, Frames, BurstImage);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProgramTrace {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    restore_after: usize,
    before: StateDoc,
    steps: Vec<InputsDoc>,
    brain: Option<Vec<BrainShow>>,
    ring_name: Option<String>,
    ring: Option<Vec<RingShow>>,
    small_low: Option<Vec<BurstShow>>,
    large_center: Option<Vec<BurstShow>>,
    draw: Option<Vec<Vec<DrawDoc>>>,
    #[serde(default)]
    cue_on: Vec<usize>,
    #[serde(default)]
    hide_on: Vec<usize>,
}

#[derive(Debug, PartialEq, Eq)]
struct Cut {
    state: EncounterState,
    effects: Option<Effects>,
    drawings: Vec<FightDrawing>,
}

fn run(mut state: EncounterState, steps: &[InputsDoc], content: &EncounterContent) -> Vec<Cut> {
    steps
        .iter()
        .map(|inputs| {
            let effects = run_step(&mut state, Rules::REFERENCE, inputs, content);
            Cut {
                drawings: pictures(&state, content),
                state: state.clone(),
                effects,
            }
        })
        .collect()
}

impl Cut {
    fn brain(&self) -> Option<BrainShow> {
        let brain = self.state.brain?;
        let drawing = self
            .drawings
            .iter()
            .find(|drawing| drawing.art == Art::MotherBrain)?;
        Some((step_of(brain.breath), brain.breath.hold, drawing.image))
    }

    fn ring(&self, path: RingPath) -> Option<RingShow> {
        let ring = self.state.rings[path]?;
        let drawing = self
            .drawings
            .iter()
            .find(|drawing| drawing.art == Art::Ring(path))?;
        let (x, fraction_x) = ring.position.x.words();
        let (y, fraction_y) = ring.position.y.words();
        assert_eq!((drawing.at.x.0, drawing.at.y.0), (x, y));
        Some((
            step_of(ring.clip),
            ring.clip.hold,
            drawing.image,
            x,
            fraction_x,
            y,
            fraction_y,
        ))
    }

    fn burst(&self, place: BurstPlace) -> Option<BurstShow> {
        let burst = self.state.bursts[place]?;
        let drawing = self.drawings.iter().find(
            |drawing| matches!(drawing.art, Art::FlashbackBurst { place: at, .. } if at == place),
        );
        let Some(drawing) = drawing else {
            return Some((
                burst_step_of(burst.clip),
                burst.clip.hold,
                BurstImage::Blank(EmptyPicture::Blank),
            ));
        };
        assert_eq!(drawing.at, burst.at);
        Some((
            burst_step_of(burst.clip),
            burst.clip.hold,
            BurstImage::Drawing(drawing.image),
        ))
    }
}

impl ProgramTrace {
    fn check_rows<T: PartialEq + core::fmt::Debug>(
        &self,
        cuts: &[Cut],
        expected: Option<&[T]>,
        observe: impl Fn(&Cut) -> Option<T>,
    ) {
        let Some(expected) = expected else {
            return;
        };
        assert_eq!(expected.len(), cuts.len(), "{}", self.id);
        for (index, (cut, row)) in cuts.iter().zip(expected).enumerate() {
            assert_eq!(observe(cut).as_ref(), Some(row), "{} cut {index}", self.id);
        }
    }

    fn check_observations(&self, cuts: &[Cut]) {
        self.check_rows(cuts, self.brain.as_deref(), Cut::brain);
        match (&self.ring_name, &self.ring) {
            (Some(name), Some(rows)) => {
                let path = by_name(&RING_NAMES, name);
                self.check_rows(cuts, Some(rows), |cut| cut.ring(path));
            }
            (None, None) => {}
            _ => panic!("{}: a ring trace needs both a path and rows", self.id),
        }
        self.check_rows(cuts, self.small_low.as_deref(), |cut| {
            cut.burst(BurstPlace::Low)
        });
        self.check_rows(cuts, self.large_center.as_deref(), |cut| {
            cut.burst(BurstPlace::Centre)
        });
        self.check_rows(cuts, self.draw.as_deref(), |cut| {
            Some(cut.drawings.iter().copied().map(draw_doc).collect())
        });
    }

    fn check_held(&self, before: &EncounterState, cuts: &[Cut]) {
        let previous = core::iter::once(before).chain(cuts.iter().map(|cut| &cut.state));
        let held = self
            .steps
            .iter()
            .zip(cuts)
            .zip(previous)
            .enumerate()
            .filter(|(_, ((inputs, _), _))| inputs.beat == Some(super::EncounterBeat::Held));
        for (index, ((_, cut), _)) in held.clone() {
            assert_eq!(cut.effects, None, "{} held cut {index}", self.id);
        }
        let no_setup = held.filter(|(_, ((inputs, _), _))| inputs.start_at.is_none());
        for (index, ((_, cut), prior)) in no_setup {
            assert_eq!(&cut.state, prior, "{} held state at cut {index}", self.id);
        }
    }

    fn check_offers(&self, cuts: &[Cut]) {
        let offered_on = |cue| {
            cuts.iter()
                .enumerate()
                .filter(|(_, cut)| cut.effects.and_then(|effects| effects.intro) == Some(cue))
                .map(|(index, _)| index)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            offered_on(FightCue::CuePageTwo),
            self.cue_on,
            "{} page cues",
            self.id
        );
        assert_eq!(
            offered_on(FightCue::HideSamus),
            self.hide_on,
            "{} hide offers",
            self.id
        );
    }

    fn check(&self, content: &EncounterContent) {
        assert_eq!(self.source, "constructed", "{}", self.id);
        let start = state_of(&self.before);
        let cuts = run(start.clone(), &self.steps, content);
        self.check_observations(&cuts);
        self.check_held(&start, &cuts);
        self.check_offers(&cuts);

        let after = self.restore_after.saturating_add(1);
        let (prefix, suffix) = cuts
            .split_at_checked(after)
            .expect("the restore cut exists");
        assert!(!suffix.is_empty(), "{} needs cuts after restore", self.id);
        let checkpoint = &prefix.last().unwrap().state;
        let saved = toml::to_string(checkpoint).expect("the encounter state saves");
        let TomlCheckpoint(restored) =
            toml::from_str(&saved).expect("the encounter state restores");
        assert_eq!(&restored, checkpoint, "{} saved state", self.id);
        assert!(admits(&restored, content), "{} admits checkpoint", self.id);
        let restored_cuts = run(restored, &self.steps[prefix.len()..], content);
        assert_eq!(restored_cuts, suffix, "{} restored suffix", self.id);
    }
}

#[derive(Deserialize)]
#[serde(transparent)]
struct TomlCheckpoint(
    #[serde(deserialize_with = "EncounterCheckpoint::deserialize")] EncounterState,
);

#[derive(Deserialize)]
#[serde(remote = "EncounterState", deny_unknown_fields)]
struct EncounterCheckpoint {
    start: PendingStart,
    background_y: RoomBackgroundY,
    brain: Option<Brain>,
    next_pair: Option<PairSchedule>,
    #[serde(deserialize_with = "toml_places")]
    rings: EnumMap<RingPath, Option<Ring>>,
    #[serde(deserialize_with = "toml_places")]
    bursts: EnumMap<BurstPlace, Option<FlashbackBurst>>,
}

fn toml_places<'de, D, K, T>(deserializer: D) -> Result<EnumMap<K, Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    K: Enum + Deserialize<'de>,
    T: Deserialize<'de>,
{
    let occupied = BTreeMap::<String, T>::deserialize(deserializer)?;
    let mut places = EnumMap::default();
    for (name, picture) in occupied {
        let place = K::deserialize(StringDeserializer::<D::Error>::new(name))?;
        places[place] = Some(picture);
    }
    Ok(places)
}

#[test]
fn picture_programs_run_and_restore() {
    let file = vectors();
    let content = file.picture_programs.content();
    for trace in file.picture_program {
        trace.check(&content);
    }
}

#[test]
fn active_brain_and_rings_require_shows_within_their_holds() {
    let content = vectors().picture_programs.content();
    let mut state = EncounterState::before_encounter(RoomBackgroundY(0));
    assert!(admits(&state, &content));
    let admitted_brain: Vec<_> = [cursor(0, 2), cursor(0, 3), cursor(2, 1), START]
        .into_iter()
        .filter(|&breath| {
            state.brain = Some(Brain {
                phase: BrainPhase::Endures {
                    hits: PriorHits::NONE,
                },
                flash: FlashBeats::NONE,
                breath,
            });
            admits(&state, &content)
        })
        .collect();
    assert_eq!(admitted_brain, [cursor(0, 2)], "brain cursors");

    state.brain = None;
    let admitted_ring: Vec<_> = [cursor(1, 3), cursor(1, 4), cursor(4, 1), START]
        .into_iter()
        .filter(|&clip| {
            state.rings[RingPath::FirstToward] = Some(Ring {
                position: Pair {
                    x: Wrapping(0),
                    y: Wrapping(0),
                },
                clip,
                rank: DrawRank::FOREMOST,
            });
            admits(&state, &content)
        })
        .collect();
    assert_eq!(admitted_ring, [cursor(1, 3)], "ring cursors");
}

#[test]
fn burst_cursors_use_their_places_delay_and_program() {
    let content = vectors().picture_programs.content();
    let waiting = |beats| Cursor {
        hold: hold(beats),
        ..START
    };
    let admitted: Vec<_> = [
        (BurstPlace::Low, waiting(8)),
        (BurstPlace::Near, waiting(8)),
        (BurstPlace::Low, waiting(9)),
        (BurstPlace::Low, cursor(0, 2)),
        (BurstPlace::Low, cursor(0, 3)),
        (BurstPlace::Centre, cursor(0, 3)),
        (BurstPlace::Centre, cursor(1, 2)),
        (BurstPlace::Centre, cursor(1, 3)),
        (BurstPlace::Centre, cursor(2, 1)),
        (
            BurstPlace::Low,
            Cursor {
                at: At::Before(StepIndex(1)),
                ..START
            },
        ),
        (
            BurstPlace::Low,
            Cursor {
                counter: Times::new(1),
                ..START
            },
        ),
    ]
    .into_iter()
    .filter(|&(place, clip)| {
        let mut state = EncounterState::before_encounter(RoomBackgroundY(0));
        state.bursts[place] = Some(FlashbackBurst {
            at: Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
            clip,
            rank: DrawRank::FOREMOST,
        });
        admits(&state, &content)
    })
    .collect();
    assert_eq!(
        admitted,
        [
            (BurstPlace::Low, waiting(8)),
            (BurstPlace::Low, cursor(0, 2)),
            (BurstPlace::Centre, cursor(0, 3)),
            (BurstPlace::Centre, cursor(1, 2)),
        ]
    );
}
