#![cfg(test)]

use core::num::Wrapping;

use enum_map::{EnumMap, enum_map};
use render::Colour;
use render::budget::{self, Draw, Pieces, Placement, Placing};
use render::light::{FadeCount, Level, ScreenLight};
use render::piece::PieceOffset;
use render::plane::{PlaneAngle, PlanePose, PlaneZoom, transform};
use render::sprite::{
    SpriteColourRow, SpriteDecodedPlace, SpriteFigure, SpriteFrame, SpriteLook, SpritePicture,
    SpritePiece, SpritePriority, SpriteRequestOutcome, SpriteSize,
};
use scenes::flight::state::{
    Drift, Drifter, DriftingSprite, FlightSprites, FlightStage, Keystroke, LabelPlace, RushSpeed,
    Scene, SceneSetup, SceneTurn, SpriteColourRows, SpriteLooks, SpritePlacement, SpriteWrap,
    StarRush, TypedLetter, VortexLook, VortexProgram, VortexSprite,
};
use scenes::flight::{
    Appearance, DrawnSprite, Flight, FlightReport, FlightView, PlaneOverflow, RandomDraws, Rules,
    State, hands_on,
};
use serde::{Deserialize, Deserializer};
use sound::{MusicHeard, MusicReply, MusicRequest, MusicSet, MusicTrackSelection, MusicWaiting};
use types::program::clip::Clip;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex};
use types::{Fixed, Pair, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    begins: Option<bool>,
    rules: Option<RulesRow>,
    before: Option<StateRow>,
    inputs: Option<InputsRow>,
    after: StateRow,
    output: Option<OutputRow>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum ScreenRow {
    Blanked,
    Shown,
}

impl ScreenRow {
    const fn at(self, level: Level) -> ScreenLight {
        match self {
            Self::Blanked => ScreenLight::Blank(level),
            Self::Shown => ScreenLight::Lit(level),
        }
    }

    const fn of(light: ScreenLight) -> Self {
        match light {
            ScreenLight::Blank(_) => Self::Blanked,
            ScreenLight::Lit(_) => Self::Shown,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    rhythm: FadeCount,
}

type PlaceRow = [(i16, String); 2];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateRow {
    stage: String,
    angle: String,
    zoom: PlaneZoom,
    plane: PlaceRow,
    sprites: SpritesRow,
    flash: [u16; 3],
    label: Option<LabelRow>,
    level: Level,
    screen: ScreenRow,
    count: FadeCount,
    vortex_look: Option<VortexLook>,
    vortex_hold: Option<Frames>,
}

#[derive(Deserialize)]
struct DrifterRow(
    i16,
    String,
    i16,
    String,
    i32,
    #[serde(deserialize_with = "sprite_wrap")] SpriteWrap,
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpritesRow {
    #[serde(rename = "RushingStars")]
    rushing_stars: Option<(i16, String, i16, String, i16)>,
    #[serde(rename = "Station")]
    station: Option<DrifterRow>,
    #[serde(rename = "SmallAsteroids")]
    small_asteroids: Option<DrifterRow>,
    #[serde(rename = "LargeAsteroids")]
    large_asteroids: Option<DrifterRow>,
    #[serde(rename = "Vortex")]
    vortex: Option<DrifterRow>,
    #[serde(rename = "DistantStars")]
    distant_stars: Option<DrifterRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LabelRow {
    step: usize,
    hold: Frames,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputsRow {
    #[serde(default, deserialize_with = "waiting")]
    track_waits: Option<MusicWaiting>,
    music_reply: Option<MusicReplyRow>,
    scene: Option<SceneRow>,
    #[serde(default, deserialize_with = "table_size")]
    sprite_slots: Option<budget::TableSize>,
}

fn table_size<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<budget::TableSize>, D::Error> {
    let slots = u16::deserialize(deserializer)?;
    budget::TableSize::new(slots)
        .map(Some)
        .ok_or_else(|| serde::de::Error::custom("invalid sprite table size"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneRow {
    ready: Option<ReadyRow>,
    turn: Option<TurnRow>,
    label: Option<Vec<StepRow>>,
    vortex: Option<[VortexRow; 3]>,
    looks: Option<LooksRow>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum VortexRow {
    Show { picture: VortexLook, hold: Frames },
    Jump { goto: StepIndex },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LooksRow {
    #[serde(rename = "RushingStars")]
    rushing_stars: Option<Vec<PieceOffset>>,
    #[serde(rename = "Station")]
    station: Option<Vec<PieceOffset>>,
    #[serde(rename = "SmallAsteroids")]
    small_asteroids: Option<Vec<PieceOffset>>,
    #[serde(rename = "LargeAsteroids")]
    large_asteroids: Option<Vec<PieceOffset>>,
    #[serde(rename = "Vortex")]
    vortex: Option<Vec<PieceOffset>>,
    #[serde(rename = "VortexSecond")]
    vortex_second: Option<Vec<PieceOffset>>,
    #[serde(rename = "DistantStars")]
    distant_stars: Option<Vec<PieceOffset>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadyRow {
    angle: String,
    zoom: PlaneZoom,
    plane: [i16; 2],
    stars: [i16; 2],
    speed: i16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnRow {
    angle: String,
    plane: [i16; 2],
    sprites: TurnSpritesRow,
}

#[derive(Deserialize)]
struct PlacementRow(
    i16,
    i16,
    i32,
    #[serde(deserialize_with = "sprite_wrap")] SpriteWrap,
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnSpritesRow {
    #[serde(rename = "Station")]
    station: Option<PlacementRow>,
    #[serde(rename = "SmallAsteroids")]
    small_asteroids: Option<PlacementRow>,
    #[serde(rename = "LargeAsteroids")]
    large_asteroids: Option<PlacementRow>,
    #[serde(rename = "Vortex")]
    vortex: Option<PlacementRow>,
    #[serde(rename = "DistantStars")]
    distant_stars: Option<PlacementRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepRow {
    letter: Option<char>,
    column: Option<u16>,
    row: Option<u16>,
    hold: Frames,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputRow {
    transform: Option<[i16; 4]>,
    scroll: Option<[i16; 2]>,
    typed: Option<Vec<TypedRow>>,
    done: Option<bool>,
    hands_on: Option<HandsOnRow>,
    music: Option<Vec<MusicRequest>>,
    music_sample: Option<MusicSampleRow>,
    drawn: Option<Vec<DrawnRow>>,
    admitted: Option<Vec<AdmittedRow>>,
    written: Option<Vec<u16>>,
    capped: Option<Vec<u16>>,
    window_dropped: Option<Vec<usize>>,
    surviving_points: Option<Vec<(u16, usize, usize)>>,
    budget: Option<Vec<BudgetRow>>,
    random_draws: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MusicReplyRow {
    #[serde(deserialize_with = "music_waiting")]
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

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum HeardRow {
    Silence,
    #[serde(untagged)]
    Track(MusicTrackSelection),
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
#[serde(untagged)]
enum HandsOnRow {
    Brightness(BrightnessRow),
    Nothing(NothingRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrightnessRow {
    level: Level,
    screen: ScreenRow,
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawnRow {
    kind: String,
    x: i16,
    y: i16,
    look: Option<VortexLook>,
    pieces: Option<Vec<PieceRow>>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct AdmittedRow {
    kind: String,
    request: usize,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PieceRow {
    Shown([i16; 2]),
    Hidden(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BudgetRow {
    placing: Placing,
    count: u16,
}

fn music_difference(output: Option<&OutputRow>, got: &[MusicRequest]) -> Option<String> {
    let wanted = output
        .and_then(|output| output.music.as_deref())
        .unwrap_or_default();
    if wanted == got {
        None
    } else {
        Some(format!("music: expected {wanted:?}, got {got:?}"))
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct TypedRow {
    letter: char,
    column: u16,
    row: u16,
}

fn angle(hex: &str) -> PlaneAngle {
    PlaneAngle(u8::from_str_radix(hex, 16).expect("an angle is a hex byte"))
}

fn part(whole: i16, fraction: &str) -> Fixed {
    let fraction = u16::from_str_radix(fraction, 16).expect("a fraction is 4 hex digits");
    fixed(Wrapping(whole.cast_unsigned()), fraction)
}

fn place(row: &PlaceRow) -> Pair<Fixed> {
    let [(x, xf), (y, yf)] = row;
    Pair {
        x: part(*x, xf),
        y: part(*y, yf),
    }
}

fn whole(row: [i16; 2]) -> Pair<i16> {
    Pair {
        x: row[0],
        y: row[1],
    }
}

fn sprite_wrap<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SpriteWrap, D::Error> {
    Ok(if bool::deserialize(deserializer)? {
        SpriteWrap::Wraps
    } else {
        SpriteWrap::RunsOn
    })
}

fn drifting(DrifterRow(x, xf, y, yf, drift, wrap): &DrifterRow) -> DriftingSprite {
    DriftingSprite {
        place: Pair {
            x: part(*x, xf),
            y: part(*y, yf),
        },
        drift: Drift(*drift),
        wrap: *wrap,
    }
}

fn by_kind<R, T>(
    rows: [(Drifter, Option<&R>); 4],
    each: fn(&R) -> T,
) -> EnumMap<Drifter, Option<T>> {
    let mut map = EnumMap::default();
    for (kind, row) in rows {
        map[kind] = row.map(each);
    }
    map
}

fn on_show(step: StepIndex, hold: Frames) -> Cursor {
    Cursor {
        at: At::On(step),
        hold,
        counter: None,
    }
}

fn vortex_cursor(row: &StateRow) -> Option<Cursor> {
    match (row.vortex_look, row.vortex_hold) {
        (Some(look), hold) => Some(on_show(vortex_show(look), hold.unwrap_or(Frames::ONE))),
        (None, None) => None,
        (None, Some(_)) => panic!("a saved vortex hold needs a look"),
    }
}

fn vortex_show(look: VortexLook) -> StepIndex {
    match look {
        VortexLook::First => StepIndex(0),
        VortexLook::Second => StepIndex(1),
    }
}

fn sprites(row: &SpritesRow, vortex_cursor: Option<Cursor>) -> FlightSprites {
    FlightSprites {
        rushing_stars: row
            .rushing_stars
            .as_ref()
            .map(|(x, xf, y, yf, speed)| StarRush {
                place: Pair {
                    x: part(*x, xf),
                    y: part(*y, yf),
                },
                speed: RushSpeed(*speed),
            }),
        drifting: by_kind(
            [
                (Drifter::Station, row.station.as_ref()),
                (Drifter::SmallAsteroids, row.small_asteroids.as_ref()),
                (Drifter::LargeAsteroids, row.large_asteroids.as_ref()),
                (Drifter::DistantStars, row.distant_stars.as_ref()),
            ],
            drifting,
        ),
        vortex: match (row.vortex.as_ref(), vortex_cursor) {
            (Some(vortex), Some(cursor)) => Some(VortexSprite {
                motion: drifting(vortex),
                cursor: Some(cursor),
            }),
            (None, None) => None,
            _ => panic!("a vortex_look is given exactly when the vortex is placed"),
        },
    }
}

fn stage(row: &StateRow) -> FlightStage {
    let label = row
        .label
        .as_ref()
        .map(|label| on_show(StepIndex(label.step), label.hold));
    match (row.stage.as_str(), label) {
        ("Starting", None) => FlightStage::Starting,
        ("WaitingForMusic", None) => FlightStage::WaitingForMusic,
        ("RushingIn", None) => FlightStage::RushingIn,
        ("FlyingAway", None) => FlightStage::FlyingAway,
        ("Label", Some(progress)) => FlightStage::Label(progress),
        ("FadingOut", None) => FlightStage::FadingOut,
        ("Done", None) => FlightStage::Done,
        (other, _) => panic!("unknown stage {other}, or a label outside the label stage"),
    }
}

fn state(row: &StateRow) -> State {
    State {
        stage: stage(row),
        pose: PlanePose {
            angle: angle(&row.angle),
            zoom: row.zoom,
            scroll: place(&row.plane),
        },
        sprites: sprites(&row.sprites, vortex_cursor(row)),
        flash: Colour::from_channels(row.flash),
        brightness: row.screen.at(row.level),
        fade_count: row.count,
    }
}

fn placement(&PlacementRow(x, y, drift, wrap): &PlacementRow) -> SpritePlacement {
    SpritePlacement {
        place: Pair { x, y },
        drift: Drift(drift),
        wrap,
    }
}

fn turn(row: Option<&TurnRow>) -> SceneTurn {
    let Some(row) = row else {
        return SceneTurn {
            angle: PlaneAngle::SQUARE,
            plane: Pair { x: 0, y: 0 },
            sprites: EnumMap::default(),
            vortex: None,
        };
    };
    let sprites = &row.sprites;
    SceneTurn {
        angle: angle(&row.angle),
        plane: whole(row.plane),
        sprites: by_kind(
            [
                (Drifter::Station, sprites.station.as_ref()),
                (Drifter::SmallAsteroids, sprites.small_asteroids.as_ref()),
                (Drifter::LargeAsteroids, sprites.large_asteroids.as_ref()),
                (Drifter::DistantStars, sprites.distant_stars.as_ref()),
            ],
            placement,
        ),
        vortex: sprites.vortex.as_ref().map(placement),
    }
}

const fn stand_in_piece(offset: PieceOffset) -> SpritePiece {
    SpritePiece {
        offset,
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::FIRST,
            colour_row: SpriteColourRow::FIRST,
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
    rushing_stars: SpriteColourRow::FIRST,
    drifting: EnumMap::from_array([SpriteColourRow::FIRST; 4]),
    vortex: SpriteColourRow::FIRST,
};

fn looks(row: Option<&LooksRow>) -> SpriteLooks {
    let given = |each: fn(&LooksRow) -> Option<&Vec<PieceOffset>>| look(row.and_then(each));
    SpriteLooks {
        rushing_stars: given(|row| row.rushing_stars.as_ref()),
        drifting: enum_map! {
            Drifter::Station => given(|row| row.station.as_ref()),
            Drifter::SmallAsteroids => given(|row| row.small_asteroids.as_ref()),
            Drifter::LargeAsteroids => given(|row| row.large_asteroids.as_ref()),
            Drifter::DistantStars => given(|row| row.distant_stars.as_ref()),
        },
        vortex: enum_map! {
            VortexLook::First => given(|row| row.vortex.as_ref()),
            VortexLook::Second => given(|row| row.vortex_second.as_ref()),
        },
    }
}

fn label_step(row: &StepRow) -> Step<Clip<Keystroke>> {
    let shows = match (row.letter, row.column, row.row) {
        (Some(letter), Some(column), Some(row)) => Keystroke::Letter(TypedLetter {
            letter,
            place: LabelPlace { column, row },
        }),
        (None, None, None) => Keystroke::Pause,
        _ => panic!("a step's letter comes with its column and row"),
    };
    Step::Show {
        shows,
        hold: row.hold,
    }
}

fn vortex_program(rows: Option<&[VortexRow; 3]>) -> VortexProgram {
    let (first, second) = match rows {
        None => (Frames::ONE, Frames::ONE),
        Some(
            [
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
        ) => (*first, *second),
        Some(_) => panic!("a vortex shows First, then Second, then jumps to First"),
    };
    Program(Vec::from([
        Step::Show {
            shows: VortexLook::First,
            hold: first,
        },
        Step::Show {
            shows: VortexLook::Second,
            hold: second,
        },
        Step::Goto(vortex_show(VortexLook::First)),
    ]))
}

const STAND_IN_SETUP: SceneSetup = SceneSetup {
    angle: PlaneAngle::SQUARE,
    zoom: PlaneZoom::NONE,
    plane: Pair { x: 0, y: 0 },
    stars: Pair { x: 0, y: 0 },
    speed: RushSpeed(0),
};

fn setup(ready: Option<&ReadyRow>) -> SceneSetup {
    let Some(ready) = ready else {
        return STAND_IN_SETUP;
    };
    SceneSetup {
        angle: angle(&ready.angle),
        zoom: ready.zoom,
        plane: whole(ready.plane),
        stars: whole(ready.stars),
        speed: RushSpeed(ready.speed),
    }
}

fn label(steps: Option<&Vec<StepRow>>) -> Program<Clip<Keystroke>> {
    let Some(steps) = steps else {
        return Program(Vec::new());
    };
    Program(steps.iter().map(label_step).chain([Step::End]).collect())
}

fn scene(row: Option<&SceneRow>) -> Scene {
    Scene {
        origin: Scene::SHIPPED_ORIGIN,
        setup: setup(row.and_then(|row| row.ready.as_ref())),
        turn: turn(row.and_then(|row| row.turn.as_ref())),
        label: label(row.and_then(|row| row.label.as_ref())),
        vortex: vortex_program(row.and_then(|row| row.vortex.as_ref())),
        looks: looks(row.and_then(|row| row.looks.as_ref())),
        colours: STAND_IN_COLOURS,
    }
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-flight").unwrap())
        .expect("the vector file reads in its format")
        .vector
}

fn waiting<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<MusicWaiting>, D::Error> {
    music_waiting(deserializer).map(Some)
}

fn music_waiting<'de, D: Deserializer<'de>>(deserializer: D) -> Result<MusicWaiting, D::Error> {
    bool::deserialize(deserializer).map(MusicWaiting::from)
}

const fn queue_status(waiting: MusicWaiting) -> MusicReply {
    MusicReply {
        waiting,
        set: None,
        track: MusicHeard::Silence,
    }
}

fn run(vector: &Vector) -> Vec<String> {
    let expected = state(&vector.after);
    if vector.begins == Some(true) {
        assert!(
            vector.before.is_none() && vector.inputs.is_none() && vector.output.is_none(),
            "a vector of the State the flight begins with runs no frame"
        );
        let begun = State::begins();
        if begun == expected {
            return Vec::new();
        }
        return Vec::from([format!("begins: expected {expected:?}, got {begun:?}")]);
    }
    let mut rules = Rules::REFERENCE;
    if let Some(adjusted) = vector.rules.as_ref() {
        rules.rhythm = adjusted.rhythm;
    }
    let inputs = vector.inputs.as_ref();
    let music = supplied_music(inputs);
    let scene = scene(inputs.and_then(|inputs| inputs.scene.as_ref()));
    let mut actual = state(
        vector
            .before
            .as_ref()
            .expect("a frame's vector has a before"),
    );
    let sprite_budget = budget::Rules {
        slots: inputs
            .and_then(|inputs| inputs.sprite_slots)
            .unwrap_or(budget::TableSize::REFERENCE),
    };
    let report = Flight {
        scene,
        rules,
        sprite_budget,
    }
    .step(&mut actual, &music);
    assert_eq!(transform(actual.pose), report.plane, "{}", vector.id);
    let mut differences = Vec::new();
    if actual != expected {
        differences.push(format!("state: expected {expected:?}, got {actual:?}"));
    }
    differences.extend(music_difference(vector.output.as_ref(), &report.music));
    if let Some(output) = vector.output.as_ref() {
        differences.extend(music_sample_difference(output, &report));
        differences.extend(plane_differences(output, &report));
        check_draw_list(output, &report, &vector.id);
        differences.extend(event_differences(output, &report));
        differences.extend(hand_on_difference(output, &actual));
        differences.extend(drawn_difference(
            output,
            &report.sprites,
            &report.sprite_frame,
        ));
    }
    differences
}

fn supplied_music(inputs: Option<&InputsRow>) -> MusicReply {
    if let Some(reply) = inputs.and_then(|inputs| inputs.music_reply.as_ref()) {
        return reply.reply();
    }
    queue_status(
        inputs
            .and_then(|inputs| inputs.track_waits)
            .unwrap_or(MusicWaiting::Ready),
    )
}

fn music_sample_difference(output: &OutputRow, report: &FlightReport) -> Option<String> {
    let expected = output.music_sample.as_ref()?.reply();
    if expected == report.music_sample {
        return None;
    }
    Some(format!(
        "music sample: expected {expected:?}, got {:?}",
        report.music_sample
    ))
}

fn plane_differences(output: &OutputRow, report: &FlightReport) -> Vec<String> {
    let transform = report.plane.matrix;
    let got_transform = [transform.a, transform.b, transform.c, transform.d];
    let mut differences = Vec::new();
    if let Some(wanted) = output.transform
        && wanted != got_transform
    {
        differences.push(format!(
            "transform: expected {:?}, got {got_transform:?}",
            output.transform
        ));
    }
    if let Some(wanted) = output.scroll
        && whole(wanted) != report.plane.scroll
    {
        differences.push(format!(
            "scroll: expected {:?}, got {:?}",
            output.scroll, report.plane.scroll
        ));
    }
    differences
}

fn budget_draw(row: &BudgetRow) -> Draw {
    match row.placing {
        Placing::Capped => Draw::Capped(Pieces(row.count)),
        Placing::Wrapping => Draw::Wrapping(Pieces(row.count)),
        Placing::Lone => Draw::Lone,
    }
}

fn random_draws(count: u8) -> RandomDraws {
    match count {
        0 => RandomDraws::Zero,
        1 => RandomDraws::One,
        other => panic!("a frame draws the random number 0 or 1 times, not {other}"),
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

fn event_differences(output: &OutputRow, report: &FlightReport) -> Vec<String> {
    let mut differences = Vec::new();
    if let Some(wanted) = output.done
        && wanted != report.arrived()
    {
        differences.push(format!(
            "done: expected {:?}, got {}",
            output.done,
            report.arrived()
        ));
    }
    if let Some(typed) = output.typed.as_ref() {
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
        if wanted != got {
            differences.push(format!("typed: expected {wanted:?}, got {got:?}"));
        }
    }
    if let Some(budget) = output.budget.as_ref() {
        let wanted: Vec<Draw> = budget.iter().map(budget_draw).collect();
        let got = capped_draws(report);
        if wanted != got {
            differences.push(format!("budget: expected {wanted:?}, got {got:?}"));
        }
    }
    if let Some(wanted) = output.random_draws.map(random_draws)
        && wanted != report.random_draws
    {
        differences.push(format!(
            "random_draws: expected {wanted:?}, got {:?}",
            report.random_draws
        ));
    }
    differences
}

fn appearance(row: &DrawnRow) -> Appearance {
    match (row.kind.as_str(), row.look) {
        ("RushingStars", None) => Appearance::RushingStars,
        ("Station", None) => Appearance::Drifting(Drifter::Station),
        ("SmallAsteroids", None) => Appearance::Drifting(Drifter::SmallAsteroids),
        ("LargeAsteroids", None) => Appearance::Drifting(Drifter::LargeAsteroids),
        ("DistantStars", None) => Appearance::Drifting(Drifter::DistantStars),
        ("Vortex", Some(look)) => Appearance::Vortex(look),
        (other, _) => panic!("unknown kind {other}, or a look on a sprite other than the vortex"),
    }
}

fn landing(row: &PieceRow) -> Option<Pair<i16>> {
    match row {
        PieceRow::Shown(place) => Some(whole(*place)),
        PieceRow::Hidden(word) if word == "hidden" => None,
        PieceRow::Hidden(other) => panic!("a piece is [x, y] or \"hidden\", not {other:?}"),
    }
}

fn pieces_of(sprite: &DrawnSprite, frame: &SpriteFrame) -> Vec<Option<Pair<i16>>> {
    frame
        .writes
        .iter()
        .filter(|piece| piece.request == sprite.request)
        .map(|piece| match piece.decoded {
            SpriteDecodedPlace::Point(point) => Some(point),
            SpriteDecodedPlace::Parked => None,
            SpriteDecodedPlace::Sunk { .. } => panic!("flight parks pieces"),
        })
        .collect()
}

fn capped_draws(report: &FlightReport) -> Vec<Draw> {
    report
        .sprite_frame
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            SpriteRequestOutcome::Admitted {
                written, capped, ..
            } => {
                let count = written.0.strict_add(capped.0);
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

fn drawn_as(row: &DrawnRow, got: &DrawnSprite, frame: &SpriteFrame) -> bool {
    let placed = appearance(row) == got.appearance && Pair { x: row.x, y: row.y } == got.place;
    let Some(pieces) = row.pieces.as_ref() else {
        return placed;
    };
    placed && pieces.iter().map(landing).collect::<Vec<_>>() == pieces_of(got, frame)
}

fn drawn_difference(
    output: &OutputRow,
    got: &[DrawnSprite],
    frame: &SpriteFrame,
) -> Option<String> {
    let wanted = output.drawn.as_ref()?;
    let same = wanted.len() == got.len()
        && wanted
            .iter()
            .zip(got)
            .all(|(row, sprite)| drawn_as(row, sprite, frame));
    if same {
        None
    } else {
        Some(format!("drawn: got {got:?}, frame {frame:?}"))
    }
}

fn check_draw_list(output: &OutputRow, report: &FlightReport, id: &str) {
    let frame = &report.sprite_frame;
    if let Some(wanted) = &output.admitted {
        let admitted: Vec<_> = report
            .sprites
            .iter()
            .map(|sprite| {
                let kind = match sprite.appearance {
                    Appearance::RushingStars => "RushingStars".to_owned(),
                    Appearance::Drifting(kind) => format!("{kind:?}"),
                    Appearance::Vortex(_) => "Vortex".to_owned(),
                };
                AdmittedRow {
                    kind,
                    request: sprite.request.0,
                }
            })
            .collect();
        assert_eq!(wanted, &admitted, "{id}: admitted source ordinals");
    }
    let mut written_counts = Vec::new();
    let mut capped_counts = Vec::new();
    let mut outside = Vec::new();
    for (index, outcome) in frame.outcomes.iter().enumerate() {
        let (written, capped) = match outcome {
            SpriteRequestOutcome::Admitted {
                written,
                capped,
                clipped,
                refused,
            } => {
                assert_eq!(*clipped, Pieces(0), "{id}: flight parks pieces");
                assert_eq!(
                    *refused,
                    Pieces(0),
                    "{id}: capped draws always fit their budget"
                );
                (written.0, capped.0)
            }
            SpriteRequestOutcome::OutsideWindow => {
                outside.push(index);
                (0, 0)
            }
            SpriteRequestOutcome::MissingLayer => panic!("{id}: flight offers its own layer"),
        };
        written_counts.push(written);
        capped_counts.push(capped);
    }
    if let Some(wanted) = &output.written {
        assert_eq!(wanted, &written_counts, "{id}: written counts");
    }
    if let Some(wanted) = &output.capped {
        assert_eq!(wanted, &capped_counts, "{id}: capped counts");
    }
    if let Some(wanted) = &output.window_dropped {
        assert_eq!(wanted, &outside, "{id}: window refusals");
    }
    if let Some(wanted) = &output.surviving_points {
        let points: Vec<_> = frame.ordinary_points().map(point_source).collect();
        assert_eq!(wanted, &points, "{id}: surviving ordinary points");
    }
}

fn point_source(write: &render::sprite::SpritePlacedPiece) -> (u16, usize, usize) {
    let Placement::Slot(slot) = write.placement else {
        panic!("ordinary point must occupy a slot");
    };
    (slot.get(), write.request.0, write.piece.0)
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty(), "the vector file holds vectors");
    let failures: Vec<String> = vectors
        .iter()
        .flat_map(|vector| {
            run(vector)
                .into_iter()
                .map(move |difference| format!("{}: {difference}", vector.id))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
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
            ScreenRow::of(report.brightness)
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

#[test]
fn flight_display_selects_picture() {
    let mut scene = scene(None);
    scene.setup.zoom = PlaneZoom::held(16);
    scene.turn.angle = PlaneAngle(0x20);
    scene.turn.sprites[Drifter::Station] =
        Some(placement(&PlacementRow(60, 140, 4096, SpriteWrap::Wraps)));
    scene.label.0.push(Step::Show {
        shows: Keystroke::Pause,
        hold: Frames::ONE,
    });
    let mut state = State::begins();
    let origin = whole([56, 24]);
    let scene = reference_flight(scene);
    let mut finish = |queue: &MusicReply| scene.step(&mut state, queue);
    let waiting = queue_status(MusicWaiting::Pending);
    let ready = queue_status(MusicWaiting::Ready);
    for _ in 0..2 {
        let report = finish(&waiting);
        check_picture(
            &report,
            FlightView::GunshipPlane,
            origin,
            ScreenRow::Blanked,
        );
    }
    let first_visible = finish(&ready);
    check_picture(
        &first_visible,
        FlightView::GunshipPlane,
        origin,
        ScreenRow::Shown,
    );
    let turned = finish(&ready);
    check_picture(&turned, FlightView::GunshipPlane, origin, ScreenRow::Shown);
    assert_ne!(first_visible.plane.matrix, turned.plane.matrix);

    for _ in 0..351 {
        let flying = finish(&ready);
        check_picture(&flying, FlightView::GunshipPlane, origin, ScreenRow::Shown);
    }
    let station = finish(&ready);
    check_picture(&station, FlightView::StationTiles, origin, ScreenRow::Shown);
    assert_eq!(station.sprites.len(), 1);
    for _ in 0..30 {
        let fading = finish(&ready);
        check_picture(&fading, FlightView::StationTiles, origin, ScreenRow::Shown);
    }
    let last = finish(&ready);
    check_picture(&last, FlightView::StationTiles, origin, ScreenRow::Blanked);
    assert!(last.arrived());
    assert_eq!(last.plane, transform(PlanePose::CLEARED));
}

#[test]
fn vortex_spends_its_hold_outside_the_view() {
    let mut scene = scene(None);
    let first = vortex_show(VortexLook::First);
    let second = vortex_show(VortexLook::Second);
    let hold = Frames::new(2).unwrap();
    scene.vortex.0[first.0] = Step::Show {
        shows: VortexLook::First,
        hold,
    };
    scene.turn.vortex = Some(placement(&PlacementRow(10, 383, 65536, SpriteWrap::RunsOn)));
    let mut state = State::begins();
    state.stage = FlightStage::RushingIn;
    let scene = reference_flight(scene);

    for (show, remaining, x) in [
        (first, hold, 11),
        (first, Frames::ONE, 12),
        (second, Frames::ONE, 13),
    ] {
        let picture = scene.step(&mut state, &queue_status(MusicWaiting::Ready));
        let vortex = state.sprites.vortex.unwrap();
        assert_eq!(vortex.cursor, Some(on_show(show, remaining)));
        assert_eq!(vortex.motion.place.x, part(x, "0000"));
        assert_eq!(picture.sprites, []);
        assert_eq!(picture.sprite_frame.writes, []);
    }
}

#[test]
fn station_keeps_the_imported_origin() {
    let origin = whole([-7, 39]);
    let mut scene = scene(None);
    scene.origin = origin;
    let mut state = State::begins();
    state.stage = FlightStage::FlyingAway;
    state.brightness = ScreenLight::FULL;
    state.pose.zoom = PlaneZoom::held(8160);
    let ready = queue_status(MusicWaiting::Ready);
    let scene = reference_flight(scene);
    let flying = scene.step(&mut state, &ready);
    check_picture(&flying, FlightView::GunshipPlane, origin, ScreenRow::Shown);
    let station = scene.step(&mut state, &ready);
    check_picture(&station, FlightView::StationTiles, origin, ScreenRow::Shown);
    assert_eq!(station.plane.scroll, whole([0, 0]));
}
