#![cfg(test)]

mod light_vectors;

use core::fmt;
use core::num::Wrapping;

use effects::palette::Request;
use enum_map::EnumMap;
use light_vectors::{RulesRow, ScreenRow};
use render::Colour;
use render::SpriteSet;
use render::budget::{self, Draw, Pieces, Placement, Placing, SlotIndex};
use render::colour_effects::ColourEffectRef;
use render::light::{FadeCount, Level, ScreenLight};
use render::piece::PieceOffset;
use render::plane::{PlaneAngle, PlanePose, PlaneZoom, transform};
use render::sprite::{
    SpriteDecodedPlace, SpriteFigure, SpriteFrame, SpriteLook, SpritePicture, SpritePiece,
    SpritePieceIndex, SpritePriority, SpriteRequestIndex, SpriteRequestOutcome, SpriteSize,
};
use scenes::flight::state::{
    Drift, Drifter, DriftingSprite, FlightSprite, FlightSprites, FlightStage, Keystroke,
    LabelPlace, RushSpeed, Scene, SceneSetup, SceneTurn, SpriteColourRows, SpriteLooks,
    SpritePlacement, SpriteWrap, StarRush, TypedLetter, VortexLook, VortexSprite,
};
use scenes::flight::{
    Appearance, Completion, DrawnSprite, Flight, FlightPictureRequest, FlightReport, FlightView,
    PlaneOverflow, RandomDraws, Rules, State, hands_on,
};
use serde::Deserialize;
use serde::de::Error;
use sound::{MusicHeard, MusicReply, MusicRequest, MusicSet, MusicTrackSelection, MusicWaiting};
use types::program::clip::Clip;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex};
use types::{Fixed, Pair, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    entries: Vec<String>,
    entry: Option<FlightEntry>,
    rules: Option<RulesRow>,
    before: Option<StateRow>,
    inputs: Option<InputsRow>,
    after: StateRow,
    output: Option<OutputRow>,
}

#[derive(Deserialize, PartialEq, Eq)]
enum FlightEntry {
    FlightBegins,
    Frame,
}

#[derive(PartialEq, Debug, Deserialize, Clone, Copy)]
struct WordRow {
    whole: i16,
    fraction: u16,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StateRow {
    stage: FlightStage,
    angle: PlaneAngle,
    zoom: PlaneZoom,
    plane: [WordRow; 2],
    sprites: SpritesRow,
    flash: [u16; 3],
    level: Level,
    screen: ScreenRow,
    count: FadeCount,
    vortex_look: Option<VortexLook>,
    vortex_hold: Option<Frames>,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DrifterRow {
    x: i16,
    x_fraction: u16,
    y: i16,
    y_fraction: u16,
    drift: i32,
    wrap: SpriteWrap,
}

#[derive(PartialEq, Debug, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct RushRow {
    x: i16,
    x_fraction: u16,
    y: i16,
    y_fraction: u16,
    speed: i16,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct SpritesRow {
    rushing_stars: Option<RushRow>,
    station: Option<DrifterRow>,
    small_asteroids: Option<DrifterRow>,
    large_asteroids: Option<DrifterRow>,
    vortex: Option<DrifterRow>,
    distant_stars: Option<DrifterRow>,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputsRow {
    music: Option<MusicWaiting>,
    music_reply: Option<MusicReplyRow>,
    scene: Option<SceneRow>,
    sprite_slots: Option<SpriteSlots>,
}

#[derive(Clone, Copy, PartialEq, Debug, Deserialize)]
#[serde(try_from = "u16")]
struct SpriteSlots(budget::TableSize);

impl TryFrom<u16> for SpriteSlots {
    type Error = String;

    fn try_from(slots: u16) -> Result<Self, Self::Error> {
        budget::TableSize::new(slots)
            .map(Self)
            .ok_or_else(|| "invalid sprite table size".to_owned())
    }
}

#[derive(PartialEq, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneRow {
    ready: Option<ReadyRow>,
    turn: Option<TurnRow>,
    label: Option<Vec<StepRow>>,
    vortex: Option<[VortexRow; 3]>,
    looks: Option<LooksRow>,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum VortexRow {
    Show { picture: VortexLook, hold: Frames },
    Jump { goto: StepIndex },
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct LooksRow {
    rushing_stars: Option<Vec<PieceOffset>>,
    station: Option<Vec<PieceOffset>>,
    small_asteroids: Option<Vec<PieceOffset>>,
    large_asteroids: Option<Vec<PieceOffset>>,
    vortex: Option<Vec<PieceOffset>>,
    vortex_second: Option<Vec<PieceOffset>>,
    distant_stars: Option<Vec<PieceOffset>>,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadyRow {
    angle: PlaneAngle,
    zoom: PlaneZoom,
    plane: [i16; 2],
    stars: [i16; 2],
    speed: i16,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnRow {
    engine_accent: ColourEffectRef,
    navigation_light: ColourEffectRef,
    angle: PlaneAngle,
    plane: [i16; 2],
    sprites: TurnSpritesRow,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementRow {
    x: i16,
    y: i16,
    drift: i32,
    wrap: SpriteWrap,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct TurnSpritesRow {
    station: Option<PlacementRow>,
    small_asteroids: Option<PlacementRow>,
    large_asteroids: Option<PlacementRow>,
    vortex: Option<PlacementRow>,
    distant_stars: Option<PlacementRow>,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StepRow {
    letter: Option<char>,
    column: Option<u16>,
    row: Option<u16>,
    hold: Frames,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputRow {
    #[serde(default)]
    picture_requests: Vec<PictureRow>,
    transform: Option<[i16; 4]>,
    scroll: Option<[i16; 2]>,
    typed: Option<Vec<TypedRow>>,
    completion: Option<Completion>,
    hands_on: Option<HandsOnRow>,
    music: Option<Vec<MusicRequest>>,
    music_sample: Option<MusicSampleRow>,
    drawn: Option<Vec<DrawnRow>>,
    admitted: Option<Vec<AdmittedRow>>,
    written: Option<Vec<u16>>,
    capped: Option<Vec<u16>>,
    window_dropped: Option<Vec<usize>>,
    surviving_points: Option<Vec<PointRow>>,
    budget: Option<Vec<BudgetRow>>,
    random_draws: Option<u8>,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MusicReplyRow {
    waiting: MusicWaiting,
    set: Option<MusicSet>,
    track: HeardRow,
}

impl MusicReplyRow {
    fn reply(&self) -> MusicReply {
        MusicReply {
            waiting: self.waiting,
            set: self.set.clone(),
            track: match &self.track {
                HeardRow::Silence => MusicHeard::Silence,
                HeardRow::Track(track) => MusicHeard::Track(track.clone()),
            },
        }
    }
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum HeardRow {
    Silence,
    #[serde(untagged)]
    Track(MusicTrackSelection),
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(untagged)]
enum MusicSampleRow {
    Reply(MusicReplyRow),
    Nothing(NothingRow),
}

impl MusicSampleRow {
    fn reply(&self) -> Option<MusicReply> {
        match self {
            Self::Reply(reply) => Some(reply.reply()),
            Self::Nothing(NothingRow::None) => None,
        }
    }
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(untagged)]
enum HandsOnRow {
    Brightness(BrightnessRow),
    Nothing(NothingRow),
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BrightnessRow {
    level: Level,
    screen: ScreenRow,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum NothingRow {
    None,
}

impl HandsOnRow {
    const fn expected(&self) -> Option<ScreenLight> {
        match self {
            Self::Brightness(row) => Some(row.screen.at(row.level)),
            Self::Nothing(NothingRow::None) => None,
        }
    }
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnRow {
    kind: Appearance,
    x: i16,
    y: i16,
    pieces: Option<Vec<PieceRow>>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct AdmittedRow {
    kind: FlightSprite,
    request: usize,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(untagged)]
enum PieceRow {
    Shown([i16; 2]),
    Hidden(Parked),
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Parked {
    Hidden,
}

#[derive(PartialEq, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BudgetRow {
    placing: Placing,
    count: u16,
}

#[derive(Debug, PartialEq)]
struct PictureRow {
    request: FlightPictureRequest,
}

impl<'de> Deserialize<'de> for PictureRow {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged, deny_unknown_fields)]
        enum Notation {
            Label(String),
            #[serde(rename_all = "PascalCase")]
            Start {
                start_colour_effect: ColourEffectRef,
            },
        }

        let request = match Notation::deserialize(decoder)? {
            Notation::Label(label) => match label.as_str() {
                "InstallFlightArt" => Ok(FlightPictureRequest::InstallFlightArt),
                "ShowGunshipRear" => Ok(FlightPictureRequest::ShowGunshipRear),
                "ClearStationLabel" => Ok(FlightPictureRequest::ClearStationLabel),
                "StopColourEffects" => Ok(FlightPictureRequest::ColourEffect(Request::StopAll)),
                _ => Err(D::Error::custom(label)),
            }?,
            Notation::Start {
                start_colour_effect,
            } => FlightPictureRequest::ColourEffect(Request::Start(start_colour_effect)),
        };
        Ok(Self { request })
    }
}

fn check_picture_requests(vector: &Vector, report: &FlightReport) {
    let expected: Vec<_> = vector
        .output
        .iter()
        .flat_map(|output| &output.picture_requests)
        .map(|row| row.request)
        .collect();
    assert_eq!(report.picture_requests, expected, "{}", vector.id);
}

fn music_difference(output: Option<&OutputRow>, got: &[MusicRequest]) -> Option<String> {
    let wanted = output
        .and_then(|result| result.music.as_deref())
        .unwrap_or_default();
    if wanted == got {
        None
    } else {
        Some(format!("music: expected {wanted:?}, got {got:?}"))
    }
}

#[derive(PartialEq, Debug, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct TypedRow {
    letter: char,
    column: u16,
    row: u16,
}

fn part(whole: i16, fraction: u16) -> Fixed {
    fixed(Wrapping(whole.cast_unsigned()), fraction)
}

struct PositionWords {
    x: i16,
    x_fraction: u16,
    y: i16,
    y_fraction: u16,
}

impl PositionWords {
    fn fixed(self) -> Pair<Fixed> {
        Pair {
            x: part(self.x, self.x_fraction),
            y: part(self.y, self.y_fraction),
        }
    }
}

fn place([x, y]: [WordRow; 2]) -> Pair<Fixed> {
    PositionWords {
        x: x.whole,
        x_fraction: x.fraction,
        y: y.whole,
        y_fraction: y.fraction,
    }
    .fixed()
}

fn whole([x, y]: [i16; 2]) -> Pair<i16> {
    Pair { x, y }
}

fn drifting(
    &DrifterRow {
        x,
        x_fraction,
        y,
        y_fraction,
        drift,
        wrap,
    }: &DrifterRow,
) -> DriftingSprite {
    DriftingSprite {
        place: PositionWords {
            x,
            x_fraction,
            y,
            y_fraction,
        }
        .fixed(),
        drift: Drift(drift),
        wrap,
    }
}

fn on_show(step: StepIndex, hold: Frames) -> Cursor {
    Cursor {
        at: At::On(step),
        hold,
        counter: None,
    }
}

fn vortex_cursor(row: &StateRow) -> Result<Option<Cursor>, Frames> {
    match (row.vortex_look, row.vortex_hold) {
        (Some(look), hold) => Ok(Some(on_show(
            vortex_show(look),
            hold.unwrap_or(Frames::ONE),
        ))),
        (None, None) => Ok(None),
        (None, Some(hold)) => Err(hold),
    }
}

const fn vortex_show(look: VortexLook) -> StepIndex {
    match look {
        VortexLook::First => StepIndex(0),
        VortexLook::Second => StepIndex(1),
    }
}

fn sprites(row: &SpritesRow, vortex_cursor: Option<Cursor>) -> FlightSprites {
    assert_eq!(
        row.vortex.is_none(),
        vortex_cursor.is_none(),
        "a vortex_look is given exactly when the vortex is placed"
    );
    FlightSprites {
        rushing_stars: row.rushing_stars.map(|rush| StarRush {
            place: PositionWords {
                x: rush.x,
                x_fraction: rush.x_fraction,
                y: rush.y,
                y_fraction: rush.y_fraction,
            }
            .fixed(),
            speed: RushSpeed(rush.speed),
        }),
        drifting: EnumMap::from_fn(|kind| {
            let saved = match kind {
                Drifter::Station => &row.station,
                Drifter::SmallAsteroids => &row.small_asteroids,
                Drifter::LargeAsteroids => &row.large_asteroids,
                Drifter::DistantStars => &row.distant_stars,
            };
            saved.as_ref().map(drifting)
        }),
        vortex: match (row.vortex.as_ref(), vortex_cursor) {
            (Some(vortex), Some(cursor)) => Some(VortexSprite {
                motion: drifting(vortex),
                cursor: Some(cursor),
            }),
            _ => None,
        },
    }
}

fn state(row: &StateRow) -> State {
    State {
        stage: row.stage,
        pose: PlanePose {
            angle: row.angle,
            zoom: row.zoom,
            scroll: place(row.plane),
        },
        sprites: sprites(
            &row.sprites,
            vortex_cursor(row).expect("a saved vortex hold needs a look"),
        ),
        flash: Colour::from_channels(row.flash),
        brightness: row.screen.at(row.level),
        fade_count: row.count,
    }
}

fn placement(&PlacementRow { x, y, drift, wrap }: &PlacementRow) -> SpritePlacement {
    SpritePlacement {
        place: Pair { x, y },
        drift: Drift(drift),
        wrap,
    }
}

const UNUSED_LIGHT: ColourEffectRef = ColourEffectRef(0);

fn turn(row: Option<&TurnRow>) -> SceneTurn {
    let Some(entry) = row else {
        return SceneTurn {
            engine_accent: UNUSED_LIGHT,
            navigation_light: UNUSED_LIGHT,
            angle: PlaneAngle::SQUARE,
            plane: Pair { x: 0, y: 0 },
            sprites: EnumMap::default(),
            vortex: None,
        };
    };
    let sprites = &entry.sprites;
    SceneTurn {
        engine_accent: entry.engine_accent,
        navigation_light: entry.navigation_light,
        angle: entry.angle,
        plane: whole(entry.plane),
        sprites: EnumMap::from_fn(|kind| {
            let saved = match kind {
                Drifter::Station => &sprites.station,
                Drifter::SmallAsteroids => &sprites.small_asteroids,
                Drifter::LargeAsteroids => &sprites.large_asteroids,
                Drifter::DistantStars => &sprites.distant_stars,
            };
            saved.as_ref().map(placement)
        }),
        vortex: sprites.vortex.as_ref().map(placement),
    }
}

const fn stand_in_piece(offset: PieceOffset) -> SpritePiece {
    SpritePiece {
        offset,
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::FIRST,
            colour_row: SpriteSet::FIRST,
            priority: SpritePriority::BEHIND_ALL,
            flip: types::Flip::None,
        },
    }
}

fn look(row: Option<&Vec<PieceOffset>>) -> SpriteFigure {
    let Some(offsets) = row else {
        return SpriteFigure::EMPTY;
    };
    SpriteFigure::new(
        offsets.iter().copied().map(stand_in_piece).collect(),
        Vec::new(),
    )
    .unwrap()
}

const STAND_IN_COLOURS: SpriteColourRows = SpriteColourRows {
    rushing_stars: SpriteSet::FIRST,
    drifting: EnumMap::from_array([SpriteSet::FIRST; 4]),
    vortex: SpriteSet::FIRST,
};

fn looks(row: Option<&LooksRow>) -> SpriteLooks {
    SpriteLooks {
        rushing_stars: look(row.and_then(|source| source.rushing_stars.as_ref())),
        drifting: drifting_looks(row),
        vortex: vortex_looks(row),
    }
}

fn drifting_looks(row: Option<&LooksRow>) -> EnumMap<Drifter, SpriteFigure> {
    let station = look(row.and_then(|source| source.station.as_ref()));
    let small = look(row.and_then(|source| source.small_asteroids.as_ref()));
    let large = look(row.and_then(|source| source.large_asteroids.as_ref()));
    let distant = look(row.and_then(|source| source.distant_stars.as_ref()));
    EnumMap::from_array([station, small, large, distant])
}

fn vortex_looks(row: Option<&LooksRow>) -> EnumMap<VortexLook, SpriteFigure> {
    let first = look(row.and_then(|source| source.vortex.as_ref()));
    let second = look(row.and_then(|source| source.vortex_second.as_ref()));
    EnumMap::from_array([first, second])
}

fn label_step(row: &StepRow) -> Step<Clip<Keystroke>> {
    Step::Show {
        shows: keystroke(row).expect("a step's letter comes with its column and row"),
        hold: row.hold,
    }
}

const fn keystroke(row: &StepRow) -> Option<Keystroke> {
    match (row.letter, row.column, row.row) {
        (Some(letter), Some(column), Some(line)) => Some(Keystroke::Letter(TypedLetter {
            letter,
            place: LabelPlace { column, row: line },
        })),
        (None, None, None) => Some(Keystroke::Pause),
        _ => None,
    }
}

struct VortexHolds {
    first: Frames,
    second: Frames,
}

const VORTEX_DEFAULT_HOLDS: VortexHolds = VortexHolds {
    first: Frames::ONE,
    second: Frames::ONE,
};

fn vortex_program(rows: Option<&[VortexRow; 3]>) -> Program<Clip<VortexLook>> {
    let holds = vortex_holds(rows).expect("a vortex shows First, then Second, then jumps to First");
    Program(Vec::from([
        Step::Show {
            shows: VortexLook::First,
            hold: holds.first,
        },
        Step::Show {
            shows: VortexLook::Second,
            hold: holds.second,
        },
        Step::Goto(vortex_show(VortexLook::First)),
    ]))
}

const fn vortex_holds(rows: Option<&[VortexRow; 3]>) -> Option<VortexHolds> {
    match rows {
        None => Some(VORTEX_DEFAULT_HOLDS),
        Some(
            &[
                VortexRow::Show {
                    picture: VortexLook::First,
                    hold: first,
                },
                VortexRow::Show {
                    picture: VortexLook::Second,
                    hold: second,
                },
                VortexRow::Jump { goto: StepIndex(0) },
            ],
        ) => Some(VortexHolds { first, second }),
        Some(_) => None,
    }
}

const STAND_IN_SETUP: SceneSetup = SceneSetup {
    angle: PlaneAngle::SQUARE,
    zoom: PlaneZoom::NONE,
    plane: Pair { x: 0, y: 0 },
    stars: Pair { x: 0, y: 0 },
    speed: RushSpeed(0),
};

fn setup(ready: Option<&ReadyRow>) -> SceneSetup {
    let Some(setup) = ready else {
        return STAND_IN_SETUP;
    };
    SceneSetup {
        angle: setup.angle,
        zoom: setup.zoom,
        plane: whole(setup.plane),
        stars: whole(setup.stars),
        speed: RushSpeed(setup.speed),
    }
}

fn label(steps: Option<&Vec<StepRow>>) -> Program<Clip<Keystroke>> {
    let Some(sequence) = steps else {
        return Program(Vec::new());
    };
    Program(sequence.iter().map(label_step).chain([Step::End]).collect())
}

fn scene(row: Option<&SceneRow>) -> Scene {
    Scene {
        origin: Scene::SHIPPED_ORIGIN,
        setup: setup(row.and_then(|entry| entry.ready.as_ref())),
        turn: turn(row.and_then(|entry| entry.turn.as_ref())),
        label: label(row.and_then(|entry| entry.label.as_ref())),
        vortex: vortex_program(row.and_then(|entry| entry.vortex.as_ref())),
        looks: looks(row.and_then(|entry| entry.looks.as_ref())),
        colours: STAND_IN_COLOURS,
    }
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("screens-flight").expect("the vector file reads")
}

const fn queue_status(waiting: MusicWaiting) -> MusicReply {
    MusicReply {
        waiting,
        set: None,
        track: MusicHeard::Silence,
    }
}

fn run(vector: &Vector) -> Vec<String> {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let expected = state(&vector.after);
    if vector.entry == Some(FlightEntry::FlightBegins) {
        begins_differences(vector, &expected)
    } else {
        frame_differences(vector, &expected)
    }
}

fn begins_differences(vector: &Vector, expected: &State) -> Vec<String> {
    let runs_no_frame = "a vector of the State the flight begins with runs no frame";
    assert_eq!(vector.before, None, "{runs_no_frame}");
    assert_eq!(vector.inputs, None, "{runs_no_frame}");
    assert_eq!(vector.output, None, "{runs_no_frame}");
    let begun = State::begins();
    if &begun == expected {
        Vec::new()
    } else {
        Vec::from([format!("begins: expected {expected:?}, got {begun:?}")])
    }
}

fn frame_rules(vector: &Vector) -> Rules {
    Rules {
        rhythm: match vector.rules.as_ref() {
            Some(adjusted) => adjusted.rhythm,
            None => Rules::REFERENCE.rhythm,
        },
    }
}

fn sprite_budget(inputs: Option<&InputsRow>) -> budget::Rules {
    budget::Rules {
        slots: inputs
            .and_then(|given| given.sprite_slots.map(|SpriteSlots(slots)| slots))
            .unwrap_or(budget::TableSize::REFERENCE),
    }
}

fn frame_differences(vector: &Vector, expected: &State) -> Vec<String> {
    let rules = frame_rules(vector);
    let inputs = vector.inputs.as_ref();
    let music = supplied_music(inputs);
    let scene = scene(inputs.and_then(|given| given.scene.as_ref()));
    let mut actual = state(
        vector
            .before
            .as_ref()
            .expect("a frame's vector has a before"),
    );
    let report = Flight {
        scene,
        rules,
        sprite_budget: sprite_budget(inputs),
    }
    .step(&mut actual, &music)
    .unwrap();
    assert_eq!(transform(actual.pose), report.plane, "{}", vector.id);
    let state_difference = if &actual == expected {
        None
    } else {
        Some(format!("state: expected {expected:?}, got {actual:?}"))
    };
    check_picture_requests(vector, &report);
    assert_eq!(report.flash, expected.flash, "{}", vector.id);
    let music_difference = music_difference(vector.output.as_ref(), &report.music);
    let output_differences = vector
        .output
        .as_ref()
        .map(|output| output_differences(output, &report, &actual, &vector.id))
        .unwrap_or_default();
    state_difference
        .into_iter()
        .chain(music_difference)
        .chain(output_differences)
        .collect()
}

fn output_differences(
    output: &OutputRow,
    report: &FlightReport,
    actual: &State,
    id: &str,
) -> Vec<String> {
    let music_sample = music_sample_difference(output, report);
    let plane = plane_differences(output, report);
    check_draw_list(output, report, id);
    music_sample
        .into_iter()
        .chain(plane)
        .chain(event_differences(output, report))
        .chain(hand_on_difference(output, actual))
        .chain(drawn_difference(
            output,
            &report.sprites,
            &report.sprite_frame,
        ))
        .collect()
}

fn supplied_music(inputs: Option<&InputsRow>) -> MusicReply {
    match inputs.and_then(|given| given.music_reply.as_ref()) {
        Some(reply) => reply.reply(),
        None => queue_status(
            inputs
                .and_then(|given| given.music)
                .unwrap_or(MusicWaiting::Ready),
        ),
    }
}

fn music_sample_difference(output: &OutputRow, report: &FlightReport) -> Option<String> {
    let expected = output.music_sample.as_ref()?.reply();
    if expected == report.music_sample {
        None
    } else {
        Some(format!(
            "music sample: expected {expected:?}, got {:?}",
            report.music_sample
        ))
    }
}

fn plane_differences(output: &OutputRow, report: &FlightReport) -> Vec<String> {
    let transform = report.plane.matrix;
    let got_transform = [transform.a, transform.b, transform.c, transform.d];
    let transform_note = format!(
        "transform: expected {:?}, got {got_transform:?}",
        output.transform
    );
    let scroll_note = format!(
        "scroll: expected {:?}, got {:?}",
        output.scroll, report.plane.scroll
    );
    [
        output
            .transform
            .filter(|&wanted| wanted != got_transform)
            .and(Some(transform_note)),
        output
            .scroll
            .filter(|&wanted| whole(wanted) != report.plane.scroll)
            .and(Some(scroll_note)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn budget_draw(row: &BudgetRow) -> Draw {
    match row.placing {
        Placing::Capped => Draw::Capped(Pieces(row.count)),
        Placing::Wrapping => Draw::Wrapping(Pieces(row.count)),
        Placing::Lone => Draw::Lone,
    }
}

fn random_draws(count: u8) -> Result<RandomDraws, u8> {
    match count {
        0 => Ok(RandomDraws::Zero),
        1 => Ok(RandomDraws::One),
        other => Err(other),
    }
}

fn hand_on_difference(output: &OutputRow, actual: &State) -> Option<String> {
    let wanted = output.hands_on.as_ref()?.expected();
    let got = hands_on(actual);
    if wanted == got {
        None
    } else {
        Some(format!("hands_on: expected {wanted:?}, got {got:?}"))
    }
}

fn event_differences(output: &OutputRow, report: &FlightReport) -> impl Iterator<Item = String> {
    [
        completion_difference(output, report),
        typed_difference(output, report),
        budget_difference(output, report),
        random_draws_difference(output, report),
    ]
    .into_iter()
    .flatten()
}

fn completion_difference(output: &OutputRow, report: &FlightReport) -> Option<String> {
    let wanted = output.completion?;
    if wanted == report.completion {
        None
    } else {
        Some(format!(
            "completion: expected {wanted:?}, got {:?}",
            report.completion
        ))
    }
}

fn typed_difference(output: &OutputRow, report: &FlightReport) -> Option<String> {
    let typed = output.typed.as_ref()?;
    let wanted: Vec<TypedLetter> = typed
        .iter()
        .map(|row| TypedLetter {
            letter: row.letter,
            place: LabelPlace {
                column: row.column,
                row: row.row,
            },
        })
        .collect();
    let got: Vec<TypedLetter> = report.typed.into_iter().collect();
    if wanted == got {
        None
    } else {
        Some(format!("typed: expected {wanted:?}, got {got:?}"))
    }
}

fn budget_difference(output: &OutputRow, report: &FlightReport) -> Option<String> {
    let budget = output.budget.as_ref()?;
    let wanted: Vec<Draw> = budget.iter().map(budget_draw).collect();
    let got = capped_draws(report);
    if wanted == got {
        None
    } else {
        Some(format!("budget: expected {wanted:?}, got {got:?}"))
    }
}

fn random_draws_difference(output: &OutputRow, report: &FlightReport) -> Option<String> {
    let wanted = output
        .random_draws
        .map(random_draws)?
        .expect("a frame draws the random number 0 or 1 times, not");
    if wanted == report.random_draws {
        None
    } else {
        Some(format!(
            "random_draws: expected {wanted:?}, got {:?}",
            report.random_draws
        ))
    }
}

fn landing(row: &PieceRow) -> Option<Pair<i16>> {
    match row {
        &PieceRow::Shown(place) => Some(whole(place)),
        PieceRow::Hidden(Parked::Hidden) => None,
    }
}

fn pieces_of(sprite: &DrawnSprite, frame: &SpriteFrame) -> Vec<Option<Pair<i16>>> {
    frame
        .writes
        .iter()
        .filter(|piece| piece.request == sprite.request)
        .map(|piece| piece_place(piece.decoded))
        .collect::<Result<Vec<Option<Pair<i16>>>, u16>>()
        .expect("flight parks pieces")
}

const fn piece_place(decoded: SpriteDecodedPlace) -> Result<Option<Pair<i16>>, u16> {
    match decoded {
        SpriteDecodedPlace::Point(point) => Ok(Some(point)),
        SpriteDecodedPlace::Parked => Ok(None),
        SpriteDecodedPlace::Sunk { column } => Err(column),
    }
}

fn capped_draws(report: &FlightReport) -> Vec<Draw> {
    report
        .sprite_frame
        .outcomes
        .iter()
        .filter_map(|&outcome| match outcome {
            SpriteRequestOutcome::Admitted {
                written: Pieces(written),
                capped: Pieces(capped),
                ..
            } => {
                let count = written.strict_add(capped);
                if count > 0 {
                    Some(Draw::Capped(Pieces(count)))
                } else {
                    None
                }
            }
            SpriteRequestOutcome::MissingLayer | SpriteRequestOutcome::OutsideWindow => None,
        })
        .collect()
}

fn is_expected_sprite(row: &DrawnRow, got: &DrawnSprite, frame: &SpriteFrame) -> bool {
    row.kind == got.appearance
        && Pair { x: row.x, y: row.y } == got.place
        && row
            .pieces
            .iter()
            .all(|pieces| Vec::from_iter(pieces.iter().map(landing)) == pieces_of(got, frame))
}

fn drawn_difference(
    output: &OutputRow,
    got: &[DrawnSprite],
    frame: &SpriteFrame,
) -> Option<String> {
    let wanted = output.drawn.as_ref()?;
    let mut actual = got.iter();
    if wanted
        .iter()
        .all(|row| matches!(actual.next(), Some(sprite) if is_expected_sprite(row, sprite, frame)))
        && actual.next().is_none()
    {
        None
    } else {
        Some(format!("drawn: got {got:?}, frame {frame:?}"))
    }
}

#[derive(Default)]
struct DrawReadings {
    written: Vec<u16>,
    capped: Vec<u16>,
    outside: Vec<usize>,
}

impl DrawReadings {
    fn collect(frame: &SpriteFrame, id: &str) -> Self {
        let mut readings = Self::default();
        for (index, outcome) in frame.outcomes.iter().copied().enumerate() {
            readings.observe(index, outcome, id);
        }
        readings
    }

    fn observe(&mut self, index: usize, outcome: SpriteRequestOutcome, id: &str) {
        let offered = match outcome {
            SpriteRequestOutcome::Admitted {
                written: Pieces(written),
                capped: Pieces(capped),
                clipped,
                refused,
            } => {
                assert_eq!(clipped, Pieces(0), "{id}: flight parks pieces");
                assert_eq!(
                    refused,
                    Pieces(0),
                    "{id}: capped draws always fit their budget"
                );
                Some(PieceCounts { written, capped })
            }
            SpriteRequestOutcome::OutsideWindow => {
                self.outside.push(index);
                Some(PieceCounts {
                    written: 0,
                    capped: 0,
                })
            }
            SpriteRequestOutcome::MissingLayer => None,
        };
        assert_ne!(offered, None, "{id}: flight offers its own layer");
        let counts = offered.expect("flight offers its own layer");
        self.written.push(counts.written);
        self.capped.push(counts.capped);
    }
}

#[derive(Debug, PartialEq)]
struct PieceCounts {
    written: u16,
    capped: u16,
}

fn admitted_row(sprite: &DrawnSprite) -> AdmittedRow {
    let kind = match sprite.appearance {
        Appearance::RushingStars => FlightSprite::RushingStars,
        Appearance::Drifting(kind) => FlightSprite::Drifting(kind),
        Appearance::Vortex(_) => FlightSprite::Vortex,
    };
    let SpriteRequestIndex(request) = sprite.request;
    AdmittedRow { kind, request }
}

fn check_draw_list(output: &OutputRow, report: &FlightReport, id: &str) {
    let frame = &report.sprite_frame;
    if let Some(wanted) = &output.admitted {
        let admitted: Vec<AdmittedRow> = report.sprites.iter().map(admitted_row).collect();
        assert_eq!(wanted, &admitted, "{id}: admitted source ordinals");
    }
    let DrawReadings {
        written,
        capped,
        outside,
    } = DrawReadings::collect(frame, id);
    if let Some(wanted) = &output.written {
        assert_eq!(wanted, &written, "{id}: written counts");
    }
    if let Some(wanted) = &output.capped {
        assert_eq!(wanted, &capped, "{id}: capped counts");
    }
    if let Some(wanted) = &output.window_dropped {
        assert_eq!(wanted, &outside, "{id}: window refusals");
    }
    if let Some(wanted) = &output.surviving_points {
        let points = Vec::from_iter(frame.ordinary_points().map(point_source));
        assert_eq!(wanted, &points, "{id}: surviving ordinary points");
    }
}

#[derive(Deserialize, PartialEq, Eq)]
struct PointRow {
    slot: u16,
    request: usize,
    piece: usize,
}

impl fmt::Debug for PointRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.slot)
            .field(&self.request)
            .field(&self.piece)
            .finish()
    }
}

fn point_source(write: &render::sprite::SpritePlacedPiece) -> PointRow {
    let slot = slot_of(write.placement).expect("ordinary point must occupy a slot");
    let SpriteRequestIndex(request) = write.request;
    let SpritePieceIndex(piece) = write.piece;
    PointRow {
        slot: slot.get(),
        request,
        piece,
    }
}

const fn slot_of(placement: Placement) -> Option<SlotIndex> {
    match placement {
        Placement::Slot(slot) => Some(slot),
        Placement::Beyond(_) => None,
    }
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::check_cases(
        vectors()
            .iter()
            .map(|vector| vector_file::case_result(&vector.id, &run(vector))),
    )
    .expect("every vector case passes");
}

fn check_picture(report: &FlightReport, view: FlightView, origin: Pair<i16>, blanking: ScreenRow) {
    let overflow = match view {
        FlightView::GunshipPlane => PlaneOverflow::Transparent,
        FlightView::StationTiles => PlaneOverflow::Cleared,
    };
    assert_eq!(
        (
            report.view,
            report.origin,
            report.view.plane_overflow(),
            ScreenRow::from(report.brightness)
        ),
        (view, origin, overflow, blanking),
    );
}

fn reference_flight(scene: Scene) -> Flight {
    Flight {
        scene,
        rules: Rules::REFERENCE,
        sprite_budget: budget::Rules::REFERENCE,
    }
}

fn display_scene() -> Scene {
    let mut defaults = scene(None);
    let Program(label) = &mut defaults.label;
    label.push(Step::Show {
        shows: Keystroke::Pause,
        hold: Frames::ONE,
    });
    let Scene { setup, turn, .. } = defaults.clone();
    let station = placement(&PlacementRow {
        x: 60,
        y: 140,
        drift: 4096,
        wrap: SpriteWrap::Wraps,
    });
    Scene {
        setup: SceneSetup {
            zoom: PlaneZoom::held(16),
            ..setup
        },
        turn: SceneTurn {
            engine_accent: UNUSED_LIGHT,
            navigation_light: UNUSED_LIGHT,
            angle: PlaneAngle(0x20),
            sprites: EnumMap::from_array([Some(station), None, None, None]),
            ..turn
        },
        ..defaults
    }
}

#[test]
fn flight_display_selects_picture() {
    let scene = display_scene();
    let mut state = State::begins();
    let origin = whole([56, 24]);
    let reference = reference_flight(scene);
    let waiting = queue_status(MusicWaiting::Pending);
    let ready = queue_status(MusicWaiting::Ready);
    for _ in 0..2 {
        let report = reference.step(&mut state, &waiting).unwrap();
        check_picture(
            &report,
            FlightView::GunshipPlane,
            origin,
            ScreenRow::Blanked,
        );
    }
    let first_visible = reference.step(&mut state, &ready).unwrap();
    check_picture(
        &first_visible,
        FlightView::GunshipPlane,
        origin,
        ScreenRow::Shown,
    );
    let turned = reference.step(&mut state, &ready).unwrap();
    check_picture(&turned, FlightView::GunshipPlane, origin, ScreenRow::Shown);
    assert_ne!(first_visible.plane.matrix, turned.plane.matrix);

    for _ in 0..351 {
        let flying = reference.step(&mut state, &ready).unwrap();
        check_picture(&flying, FlightView::GunshipPlane, origin, ScreenRow::Shown);
    }
    check_station_arrival(&reference, &mut state, &ready, origin);
}

fn check_station_arrival(
    reference: &Flight,
    state: &mut State,
    ready: &MusicReply,
    origin: Pair<i16>,
) {
    let station = reference.step(state, ready).unwrap();
    check_picture(&station, FlightView::StationTiles, origin, ScreenRow::Shown);
    assert_eq!(station.sprites.len(), 1);
    for _ in 0..30 {
        let fading = reference.step(state, ready).unwrap();
        check_picture(&fading, FlightView::StationTiles, origin, ScreenRow::Shown);
    }
    let last = reference.step(state, ready).unwrap();
    check_picture(&last, FlightView::StationTiles, origin, ScreenRow::Blanked);
    assert_eq!(last.completion, Completion::Arrived);
    assert_eq!(last.plane, transform(PlanePose::CLEARED));
}

const VORTEX_OUTSIDE_VIEW: [VortexRow; 3] = [
    VortexRow::Show {
        picture: VortexLook::First,
        hold: Frames::of::<2>(),
    },
    VortexRow::Show {
        picture: VortexLook::Second,
        hold: Frames::ONE,
    },
    VortexRow::Jump { goto: StepIndex(0) },
];

struct VortexCut {
    show: StepIndex,
    remaining: Frames,
    x: i16,
}

const VORTEX_HIDDEN_CUTS: [VortexCut; 3] = [
    VortexCut {
        show: vortex_show(VortexLook::First),
        remaining: Frames::of::<2>(),
        x: 11,
    },
    VortexCut {
        show: vortex_show(VortexLook::First),
        remaining: Frames::ONE,
        x: 12,
    },
    VortexCut {
        show: vortex_show(VortexLook::Second),
        remaining: Frames::ONE,
        x: 13,
    },
];

#[test]
fn vortex_spends_its_hold_outside_the_view() {
    let defaults = scene(Some(&SceneRow {
        vortex: Some(VORTEX_OUTSIDE_VIEW),
        ..SceneRow::default()
    }));
    let shipped_turn = defaults.turn;
    let scene = Scene {
        turn: SceneTurn {
            vortex: Some(placement(&PlacementRow {
                x: 10,
                y: 383,
                drift: 65536,
                wrap: SpriteWrap::RunsOn,
            })),
            ..shipped_turn
        },
        ..defaults
    };
    let mut state = State {
        stage: FlightStage::RushingIn,
        ..State::begins()
    };
    let reference = reference_flight(scene);

    for VortexCut { show, remaining, x } in VORTEX_HIDDEN_CUTS {
        let picture = reference
            .step(&mut state, &queue_status(MusicWaiting::Ready))
            .unwrap();
        let vortex = state.sprites.vortex.unwrap();
        assert_eq!(vortex.cursor, Some(on_show(show, remaining)));
        assert_eq!(vortex.motion.place.x, part(x, 0));
        assert_eq!(picture.sprites, []);
        assert_eq!(picture.sprite_frame.writes, []);
    }
}

#[test]
fn station_keeps_the_imported_origin() {
    let origin = whole([-7, 39]);
    let prepared = Scene {
        origin,
        ..scene(None)
    };
    let start = State::begins();
    let start_pose = start.pose;
    let mut state = State {
        stage: FlightStage::FlyingAway,
        brightness: ScreenLight::FULL,
        pose: PlanePose {
            zoom: PlaneZoom::held(8160),
            ..start_pose
        },
        ..start
    };
    let ready = queue_status(MusicWaiting::Ready);
    let reference = reference_flight(prepared);
    let flying = reference.step(&mut state, &ready).unwrap();
    check_picture(&flying, FlightView::GunshipPlane, origin, ScreenRow::Shown);
    let station = reference.step(&mut state, &ready).unwrap();
    check_picture(&station, FlightView::StationTiles, origin, ScreenRow::Shown);
    assert_eq!(station.plane.scroll, whole([0, 0]));
}

#[test]
fn malformed_picture_requests_are_rejected() {
    for request in [
        r#""StopAll""#,
        r#""StartColourEffect""#,
        "{ StartColourEffect = -1 }",
        "{ StartColourEffect = 65536 }",
        r#"{ StartColourEffect = "4" }"#,
        "{ StartColourEffect = 4, extra = 1 }",
        "{ StopColourEffects = {} }",
        "{ InstallFlightArt = 1 }",
        "{ ShowGunshipRear = {} }",
        "{ ClearStationLabel = {} }",
    ] {
        let row = format!("picture_requests = [{request}]");
        assert!(toml::from_str::<OutputRow>(&row).is_err(), "{row}");
    }
}
