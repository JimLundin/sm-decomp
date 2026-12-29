#![cfg(test)]

use core::{fmt, num};
use enum_map::{Enum, EnumMap};
use std::collections::BTreeMap;

use render::{Colour, RowColours};
use scenes::flashback::{
    Art, Brain, BrainPhase, BurstPlace, BurstSize, ClipImage, ContactLine, ContactRules, DrawRank,
    Effects, EncounterContent, EncounterState, EncounterTurn, FightCue, FightDrawing, FlashBeats,
    FlashContents, FlashRow, FlashbackBurst, HitThreshold, ImagePalette, PairSchedule,
    PendingStart, PriorHits, ReturnDissolve, Ring, RingKnockback, RingPair, RingPath,
    RoomBackgroundY, RoomPlay, Rules, ShakeBeats, ShakeHold, ShakeTravel, ShotCandidate, ShotId,
    ShotKind, beat, pictures,
};
use serde::Deserialize;
use types::program::{At, Cursor, Frames, StepIndex};
use types::{Fixed, Pair, Parity, Px, Side};

mod flashback_programs;

use flashback_programs::{PicturePrograms, ProgramTrace, reference_content};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: vector_file::NonEmpty<Vector>,
    picture_programs: PicturePrograms,
    picture_program: vector_file::NonEmpty<ProgramTrace>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    rules: Option<RulesDoc>,
    steps: Option<vector_file::NonEmpty<InputsDoc>>,
    before: Option<StateDoc>,
    inputs: Option<InputsDoc>,
    expect: ExpectDoc,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesDoc {
    contact: Option<ContactDoc>,
    shake_travel: Option<u8>,
    shake_hold: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactDoc {
    limit: Option<u8>,
    hits: Option<u8>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
struct InputsDoc {
    beat: Option<EncounterBeat>,
    start_at: Option<i16>,
    parity: Option<Parity>,
    dissolve: Option<ReturnDissolve>,
    samus_x: Option<u16>,
    shots: Option<Vec<ShotDoc>>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
enum EncounterBeat {
    Advances,
    Held,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ShotDoc {
    id: u8,
    kind: ShotKind,
    x: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(untagged)]
enum Maybe<T> {
    Word(String),
    Value(T),
}

fn none<T>() -> Maybe<T> {
    Maybe::Word("none".to_owned())
}

fn maybe<T>(value: Option<T>) -> Maybe<T> {
    let Some(provided) = value else {
        return none();
    };
    Maybe::Value(provided)
}

#[derive(Deserialize, Debug, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
struct StateDoc {
    pending_start: Option<PendingStart>,
    brain: Option<Maybe<BrainDoc>>,
    offset: Option<i16>,
    pair: Option<Maybe<PairDoc>>,
    rings: Option<BTreeMap<String, RingDoc>>,
    bursts: Option<BTreeMap<String, BurstDoc>>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct BrainDoc {
    phase: String,
    progress: Option<u16>,
    flash: u8,
    step: usize,
    hold: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct PairDoc {
    which: String,
    hold: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct RingDoc {
    x: Fixed,
    y: Fixed,
    step: usize,
    hold: u16,
    rank: DrawRank,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct BurstDoc {
    x: Px,
    y: Px,
    step: i8,
    hold: u16,
    rank: DrawRank,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectDoc {
    state: Option<StateDoc>,
    output: Option<OutputDoc>,
}

#[derive(Deserialize, PartialEq, Eq)]
struct DrawDoc {
    name: String,
    x: Px,
    y: Px,
    image: ClipImage,
    palette: u8,
}

impl fmt::Debug for DrawDoc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.name)
            .field(&self.x)
            .field(&self.y)
            .field(&self.image)
            .field(&self.palette)
            .finish()
    }
}

#[derive(Deserialize, PartialEq, Eq)]
struct BurstArtDoc {
    name: String,
    family: String,
    image: ClipImage,
}

impl fmt::Debug for BurstArtDoc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.name)
            .field(&self.family)
            .field(&self.image)
            .finish()
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
struct FlashRowDoc {
    sprite: Option<u8>,
    source: Option<String>,
    fill: Option<[u16; 3]>,
    colours: Option<usize>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct OutputDoc<Cue = CueExpectation> {
    draw: Option<Vec<DrawDoc>>,
    impact: Option<Maybe<u8>>,
    palette: Option<String>,
    flash_row: Option<FlashRowDoc>,
    burst_art: Option<Vec<BurstArtDoc>>,
    cue: Option<Cue>,
    page_two: Option<PageTwo>,
    ring_hit: Option<Maybe<RingHitDoc>>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum CueExpectation {
    CuePageTwo,
    NoPageTwo,
    HideSamus,
    NoHideSamus,
}

impl CueExpectation {
    fn is_satisfied_by(self, cue: Option<FightCue>) -> bool {
        match self {
            Self::CuePageTwo => cue == Some(FightCue::CuePageTwo),
            Self::NoPageTwo => cue != Some(FightCue::CuePageTwo),
            Self::HideSamus => cue == Some(FightCue::HideSamus),
            Self::NoHideSamus => cue != Some(FightCue::HideSamus),
        }
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum PageTwo {
    CuePageTwo,
    NoPageTwo,
}

impl PageTwo {
    fn from_cue(cue: Option<FightCue>) -> Self {
        if cue == Some(FightCue::CuePageTwo) {
            Self::CuePageTwo
        } else {
            Self::NoPageTwo
        }
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct RingHitDoc {
    direction: String,
    invincible: u8,
    knockback: u8,
}

const fn ring_name(key: RingPath) -> &'static str {
    match key {
        RingPath::FirstToward => "first_toward",
        RingPath::FirstAcross => "first_across",
        RingPath::SecondToward => "second_toward",
        RingPath::SecondAcross => "second_across",
    }
}

const fn burst_name(key: BurstPlace) -> &'static str {
    match key {
        BurstPlace::Near => "small_near",
        BurstPlace::Low => "small_low",
        BurstPlace::High => "small_high",
        BurstPlace::Centre => "large_center",
        BurstPlace::UpperRight => "large_upper_right",
        BurstPlace::LowerLeft => "large_lower_left",
        BurstPlace::UpperLeft => "large_upper_left",
        BurstPlace::LowerRight => "large_lower_right",
    }
}

fn by_name<K: Enum + Copy>(name: &str, name_of: impl Fn(K) -> &'static str) -> K {
    let key = EnumMap::<K, ()>::default()
        .into_iter()
        .map(|(key, ())| key)
        .find(|&key| name_of(key) == name);
    assert_ne!(key.map(&name_of), None, "unknown name {name}");
    key.expect("a known name")
}

fn hold(beats: u16) -> Frames {
    Frames::new(beats).expect("a live hold")
}

fn rules_of(doc: Option<&RulesDoc>) -> Rules {
    let Some(document) = doc else {
        return Rules::REFERENCE;
    };
    let Rules {
        contact:
            ContactRules {
                limit: ContactLine(reference_limit),
                hits: reference_hits,
            },
        shake_travel: reference_travel,
        shake_hold: reference_hold,
    } = Rules::REFERENCE;
    let contact = document.contact.as_ref();
    let limit = contact
        .and_then(|given| given.limit)
        .unwrap_or(reference_limit);
    let hits = contact
        .and_then(|given| given.hits)
        .map(|hits| HitThreshold::new(hits).expect("a hit threshold"));
    let shake_travel = document
        .shake_travel
        .map(|travel| ShakeTravel::new(travel).expect("a shake travel"));
    let shake_hold = document
        .shake_hold
        .map(|beats| ShakeHold::new(beats).expect("a shake hold"));
    Rules {
        contact: ContactRules {
            limit: ContactLine(limit),
            hits: hits.unwrap_or(reference_hits),
        },
        shake_travel: shake_travel.unwrap_or(reference_travel),
        shake_hold: shake_hold.unwrap_or(reference_hold),
    }
}

fn brain_of(doc: &BrainDoc) -> Brain {
    let progress = doc.progress.unwrap_or(0);
    let found = match doc.phase.as_str() {
        "endures" => Some(BrainPhase::Endures {
            hits: PriorHits(u8::try_from(progress).expect("hits fit a byte")),
        }),
        "shaking" => Some(BrainPhase::Shaking {
            elapsed: ShakeBeats(progress),
        }),
        "returning" => Some(BrainPhase::Returning),
        _ => None,
    };
    assert_ne!(found, None, "unknown phase {}", doc.phase);
    let phase = found.expect("unknown phase");
    Brain {
        phase,
        flash: FlashBeats::new(doc.flash).expect("a flash"),
        breath: cursor(doc.step, doc.hold),
    }
}

fn pair_of(doc: &PairDoc) -> PairSchedule {
    let found = match doc.which.as_str() {
        "first" => Some(RingPair::First),
        "second" => Some(RingPair::Second),
        _ => None,
    };
    assert_ne!(found, None, "unknown pair {}", doc.which);
    let pair = found.expect("unknown pair");
    PairSchedule {
        pair,
        hold: hold(doc.hold),
    }
}

fn cursor(step: usize, beats: u16) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold: hold(beats),
        counter: None,
    }
}

fn step_of(cursor: Cursor) -> usize {
    let (At::On(StepIndex(step)) | At::Before(StepIndex(step))) = cursor.at;
    assert_eq!(
        cursor.at,
        At::On(StepIndex(step)),
        "a clip stands before step {step}"
    );
    step
}

fn burst_cursor(step: i8, beats: u16) -> Cursor {
    if step == -1 {
        Cursor {
            at: At::Before(StepIndex(0)),
            hold: hold(beats),
            counter: None,
        }
    } else {
        cursor(usize::try_from(step).expect("a burst step from -1"), beats)
    }
}

fn burst_step_of(cursor: Cursor) -> i8 {
    match cursor.at {
        At::Before(StepIndex(0)) => -1,
        At::Before(_) | At::On(_) => i8::try_from(step_of(cursor)).expect("a small step"),
    }
}

fn state_of(doc: &StateDoc) -> EncounterState {
    let mut state = EncounterState {
        start: doc.pending_start.unwrap_or(PendingStart::Clear),
        brain: match &doc.brain {
            Some(Maybe::Value(brain)) => Some(brain_of(brain)),
            _ => None,
        },
        next_pair: match &doc.pair {
            Some(Maybe::Value(pair)) => Some(pair_of(pair)),
            _ => None,
        },
        ..EncounterState::before_encounter(RoomBackgroundY(doc.offset.unwrap_or(0)))
    };
    for (name, ring) in doc.rings.iter().flatten() {
        state.rings[by_name(name, ring_name)] = Some(Ring {
            position: Pair {
                x: ring.x,
                y: ring.y,
            },
            clip: cursor(ring.step, ring.hold),
            rank: ring.rank,
        });
    }
    for (name, burst) in doc.bursts.iter().flatten() {
        state.bursts[by_name(name, burst_name)] = Some(FlashbackBurst {
            at: Pair {
                x: burst.x,
                y: burst.y,
            },
            clip: burst_cursor(burst.step, burst.hold),
            rank: burst.rank,
        });
    }
    state
}

fn brain_phase_name(phase: BrainPhase) -> String {
    match phase {
        BrainPhase::Endures { .. } => "endures",
        BrainPhase::Shaking { .. } => "shaking",
        BrainPhase::Returning => "returning",
    }
    .to_owned()
}

fn brain_phase_progress(phase: BrainPhase) -> Option<u16> {
    match phase {
        BrainPhase::Endures {
            hits: PriorHits(hits),
        } => Some(u16::from(hits)),
        BrainPhase::Shaking {
            elapsed: ShakeBeats(elapsed),
        } => Some(elapsed),
        BrainPhase::Returning => None,
    }
}

fn brain_doc(brain: &Brain) -> BrainDoc {
    BrainDoc {
        phase: brain_phase_name(brain.phase),
        progress: brain_phase_progress(brain.phase),
        flash: brain.flash.get(),
        step: step_of(brain.breath),
        hold: brain.breath.hold.get(),
    }
}

impl RingDoc {
    fn observe(ring: Ring) -> Self {
        Self {
            x: ring.position.x,
            y: ring.position.y,
            step: step_of(ring.clip),
            hold: ring.clip.hold.get(),
            rank: ring.rank,
        }
    }
}

impl BurstDoc {
    fn observe(burst: FlashbackBurst) -> Self {
        let step = burst_step_of(burst.clip);
        Self {
            x: burst.at.x,
            y: burst.at.y,
            step,
            hold: burst.clip.hold.get(),
            rank: burst.rank,
        }
    }
}

fn doc_of(state: &EncounterState) -> StateDoc {
    let RoomBackgroundY(offset) = state.background_y;
    let pair = state.next_pair.map(|schedule| PairDoc {
        which: match schedule.pair {
            RingPair::First => "first",
            RingPair::Second => "second",
        }
        .to_owned(),
        hold: schedule.hold.get(),
    });
    let rings = state
        .rings
        .iter()
        .filter_map(|(path, ring)| {
            ring.map(RingDoc::observe)
                .map(|doc| (ring_name(path).to_owned(), doc))
        })
        .collect();
    let bursts = state
        .bursts
        .iter()
        .filter_map(|(place, burst)| {
            burst
                .map(BurstDoc::observe)
                .map(|doc| (burst_name(place).to_owned(), doc))
        })
        .collect();
    StateDoc {
        pending_start: Some(state.start),
        brain: Some(maybe(state.brain.as_ref().map(brain_doc))),
        offset: Some(offset),
        pair: Some(maybe(pair)),
        rings: Some(rings),
        bursts: Some(bursts),
    }
}

fn draw_doc(drawing: FightDrawing) -> DrawDoc {
    let ImagePalette(palette) = drawing.palette;
    let name = match drawing.art {
        Art::MotherBrain => "brain".to_owned(),
        Art::Ring(path) => ring_name(path).to_owned(),
        Art::FlashbackBurst { place, .. } => burst_name(place).to_owned(),
    };
    DrawDoc {
        name,
        x: drawing.at.x,
        y: drawing.at.y,
        image: drawing.image,
        palette,
    }
}

fn knockback_doc(knockback: RingKnockback) -> RingHitDoc {
    RingHitDoc {
        direction: match knockback.direction {
            Side::Left => "left",
            Side::Right => "right",
        }
        .to_owned(),
        invincible: knockback.invincible_beats,
        knockback: knockback.knockback_beats,
    }
}

fn normal_palette() -> RowColours {
    RowColours(std::array::from_fn(|index| {
        let channel = u16::try_from(index).expect("row index fits in a channel");
        Colour::from_channels([channel, 21, 3])
    }))
}

fn flash_row_doc(write: FlashRow) -> FlashRowDoc {
    let ImagePalette(sprite) = write.sprite;
    let row = write.row_colours();
    let RowColours(entries) = &row;
    let description = FlashRowDoc {
        sprite: Some(sprite),
        colours: Some(entries.len()),
        ..FlashRowDoc::default()
    };
    match write.colours {
        FlashContents::Fill(colour) => {
            assert_eq!(entries.iter().position(|&entry| entry != colour), None);
            FlashRowDoc {
                fill: Some(colour.channels()),
                ..description
            }
        }
        FlashContents::Normal(imported) => {
            assert_eq!(imported, normal_palette());
            assert_eq!(row, normal_palette());
            FlashRowDoc {
                source: Some("normal".to_owned()),
                ..description
            }
        }
    }
}

fn burst_art_doc(drawing: FightDrawing) -> Option<BurstArtDoc> {
    let Art::FlashbackBurst { place, size } = drawing.art else {
        return None;
    };
    let family = match size {
        BurstSize::Small => "Small",
        BurstSize::Large => "Large",
    };
    Some(BurstArtDoc {
        name: burst_name(place).to_owned(),
        family: family.to_owned(),
        image: drawing.image,
    })
}

fn output_doc(
    effects: Option<Effects>,
    state: &EncounterState,
    content: &EncounterContent,
) -> OutputDoc<FightCue> {
    let write = effects.and_then(|output| output.palette);
    let palette = match write.map(|update| update.colours) {
        None => "none",
        Some(FlashContents::Fill(_)) => "white",
        Some(FlashContents::Normal(_)) => "base",
    };
    let intro = effects.and_then(|output| output.intro);
    let drawings = pictures(state, content);
    OutputDoc {
        burst_art: Some(drawings.iter().copied().filter_map(burst_art_doc).collect()),
        draw: Some(drawings.into_iter().map(draw_doc).collect()),
        flash_row: Some(write.map(flash_row_doc).unwrap_or_default()),
        impact: Some(maybe(
            effects.and_then(|output| output.missile_impact.map(|ShotId(shot)| shot)),
        )),
        palette: Some(palette.to_owned()),
        cue: intro,
        page_two: Some(PageTwo::from_cue(intro)),
        ring_hit: Some(maybe(
            effects.and_then(|output| output.ring_knockback.map(knockback_doc)),
        )),
    }
}

fn shot_of(doc: &ShotDoc) -> ShotCandidate {
    ShotCandidate {
        id: ShotId(doc.id),
        kind: doc.kind,
        x: num::Wrapping(doc.x),
    }
}

struct Playback {
    state: EncounterState,
    effects: Option<Effects>,
}

impl Playback {
    fn step(self, rules: Rules, inputs: &InputsDoc, content: &EncounterContent) -> Self {
        let Self { mut state, .. } = self;
        let effects = run_step(&mut state, rules, inputs, content);
        Self { state, effects }
    }

    fn batch<'a>(
        self,
        steps: impl IntoIterator<Item = &'a InputsDoc>,
        rules: Rules,
        content: &EncounterContent,
    ) -> Self {
        steps
            .into_iter()
            .fold(self, |run, inputs| run.step(rules, inputs, content))
    }
}

fn run_step(
    state: &mut EncounterState,
    rules: Rules,
    inputs: &InputsDoc,
    content: &EncounterContent,
) -> Option<Effects> {
    if let Some(offset) = inputs.start_at {
        state.admit_start(RoomBackgroundY(offset));
    }
    if inputs.beat == Some(EncounterBeat::Held) {
        None
    } else {
        Some(played_beat(state, rules, inputs, content))
    }
}

fn played_beat(
    state: &mut EncounterState,
    rules: Rules,
    inputs: &InputsDoc,
    content: &EncounterContent,
) -> Effects {
    let parity = inputs.parity.unwrap_or(Parity::Even);
    let dissolve = inputs.dissolve.unwrap_or(ReturnDissolve::Continuing);
    let play = RoomPlay {
        samus_x: num::Wrapping(inputs.samus_x.unwrap_or(155)),
        shots: inputs.shots.iter().flatten().map(shot_of).collect(),
    };
    beat(
        state,
        rules,
        EncounterTurn {
            parity,
            dissolve,
            play: &play,
        },
        content,
    )
}

#[derive(Default)]
struct Mismatches {
    found: Vec<String>,
}

impl Mismatches {
    fn compare<T: PartialEq + core::fmt::Debug>(
        &mut self,
        field: &str,
        expected: Option<&T>,
        actual: Option<&T>,
    ) {
        if let Some(wanted) = expected
            && Some(wanted) != actual
        {
            self.found
                .push(format!("{field}: expected {wanted:?}, got {actual:?}"));
        }
    }
}

fn expected_brain(expected: &StateDoc) -> Option<Maybe<BrainDoc>> {
    let mut brain = expected.brain.clone();
    if let Some(Maybe::Value(doc)) = &mut brain
        && matches!(doc.phase.as_str(), "endures" | "shaking")
    {
        let _ = doc.progress.get_or_insert(0);
    }
    brain
}

impl Mismatches {
    fn state(&mut self, expected: &StateDoc, actual: &StateDoc) {
        self.compare(
            "brain",
            expected_brain(expected).as_ref(),
            actual.brain.as_ref(),
        );
        self.compare(
            "pending_start",
            expected.pending_start.as_ref(),
            actual.pending_start.as_ref(),
        );
        self.compare("offset", expected.offset.as_ref(), actual.offset.as_ref());
        self.compare("pair", expected.pair.as_ref(), actual.pair.as_ref());
        self.compare("rings", expected.rings.as_ref(), actual.rings.as_ref());
        self.compare("bursts", expected.bursts.as_ref(), actual.bursts.as_ref());
    }

    fn output(&mut self, expected: &OutputDoc, actual: &OutputDoc<FightCue>) {
        self.compare("draw", expected.draw.as_ref(), actual.draw.as_ref());
        self.compare("impact", expected.impact.as_ref(), actual.impact.as_ref());
        self.compare(
            "palette",
            expected.palette.as_ref(),
            actual.palette.as_ref(),
        );
        self.compare(
            "flash_row",
            expected.flash_row.as_ref(),
            actual.flash_row.as_ref(),
        );
        self.compare(
            "burst_art",
            expected.burst_art.as_ref(),
            actual.burst_art.as_ref(),
        );
        self.compare(
            "page_two",
            expected.page_two.as_ref(),
            actual.page_two.as_ref(),
        );
        self.compare(
            "ring_hit",
            expected.ring_hit.as_ref(),
            actual.ring_hit.as_ref(),
        );
        let cue = actual.cue;
        if let Some(expected_cue) = expected.cue
            && !expected_cue.is_satisfied_by(cue)
        {
            self.found
                .push(format!("cue: expected {expected_cue:?}, got {cue:?}"));
        }
    }
}

fn check(vector: &Vector, content: &EncounterContent) -> Result<(), String> {
    vector_file::check_source(&vector.id, &vector.source).expect("the case source is recognized");
    let rules = rules_of(vector.rules.as_ref());
    let unstated = StateDoc::default();
    let initial = Playback {
        state: state_of(vector.before.as_ref().unwrap_or(&unstated)),
        effects: None,
    };
    let empty = InputsDoc::default();
    match (&vector.steps, &vector.inputs) {
        (Some(steps), None) => played(vector, initial.batch(steps, rules, content), content),
        (None, inputs) => played(
            vector,
            initial.step(rules, inputs.as_ref().unwrap_or(&empty), content),
            content,
        ),
        (Some(_), Some(_)) => Err(format!("{}: inputs given twice", vector.id)),
    }
}

fn played(
    vector: &Vector,
    Playback { state, effects }: Playback,
    content: &EncounterContent,
) -> Result<(), String> {
    let mut mismatches = Mismatches::default();
    if let Some(expected) = &vector.expect.state {
        mismatches.state(expected, &doc_of(&state));
    }
    if let Some(expected) = &vector.expect.output {
        mismatches.output(expected, &output_doc(effects, &state, content));
    }
    vector_file::case_result(&vector.id, &mismatches.found)
}

fn vectors() -> VectorFile {
    vector_file::load("screens-flashback").expect("the vector file reads")
}

#[test]
fn every_vector_passes() {
    let content = reference_content();
    let _ = vector_file::check_cases(
        vectors()
            .vector
            .iter()
            .map(|vector| check(vector, &content)),
    )
    .expect("every vector case passes");
}

fn initial_playback() -> Playback {
    Playback {
        state: EncounterState::before_encounter(RoomBackgroundY(0)),
        effects: None,
    }
}

fn check_empty_batch(rules: Rules, content: &EncounterContent) {
    let empty = initial_playback().batch(&[], rules, content);
    assert_eq!(empty.state.start, PendingStart::Clear);
    assert_eq!(empty.state.background_y, RoomBackgroundY(0));
    assert_eq!(empty.state.brain, None);
    assert_eq!(empty.effects, None);
}

fn check_forward_batch(steps: &[InputsDoc], rules: Rules, content: &EncounterContent) {
    let forward = initial_playback().batch(steps, rules, content);
    assert_eq!(forward.state.start, PendingStart::Clear);
    assert_eq!(forward.state.background_y, RoomBackgroundY(8));
    assert_ne!(
        forward.state.brain, None,
        "forward.state.brain must not be None"
    );
    assert_eq!(
        forward.effects,
        Some(Effects {
            missile_impact: None,
            ring_knockback: None,
            palette: None,
            intro: None,
        })
    );
}

#[test]
fn playback_batch_keeps_order_and_clears_held_effects() {
    let content = reference_content();
    let rules = rules_of(None);
    let held = InputsDoc {
        beat: Some(EncounterBeat::Held),
        start_at: Some(8),
        ..InputsDoc::default()
    };
    let advance = InputsDoc {
        beat: Some(EncounterBeat::Advances),
        ..InputsDoc::default()
    };
    let start = InputsDoc {
        start_at: Some(8),
        ..advance.clone()
    };

    check_empty_batch(rules, &content);

    check_forward_batch(&[held.clone(), advance], rules, &content);

    let reverse = initial_playback().batch(&[start, held], rules, &content);
    assert_eq!(reverse.state.start, PendingStart::Pending);
    assert_eq!(reverse.state.background_y, RoomBackgroundY(8));
    assert_ne!(
        reverse.state.brain, None,
        "reverse.state.brain must not be None"
    );
    assert_eq!(reverse.effects, None);
}
