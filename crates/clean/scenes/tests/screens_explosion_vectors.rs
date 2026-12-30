#![cfg(test)]

use core::fmt::{self, Debug};
use core::num;
use std::collections::BTreeMap;

use enum_map::EnumMap;
use render::SpriteSet;
use render::budget;
use render::colour_effects::{ColourEffectRef, ColourEffectsState, Place};
use render::light::{FadeCount, Level, ScreenLight};
use render::piece::PieceOffset;
use render::plane::{PlaneAngle, PlanePose, PlaneZoom, transform};
use render::sprite::SpriteFrame;
use render::sprite::{
    SpriteDecodedPlace, SpriteFigure, SpriteLook, SpritePicture, SpritePiece, SpritePlacedPiece,
    SpritePriority, SpriteRequestIndex, SpriteRequestOutcome, SpriteSize,
};
use render::{Colour, PALETTE_SLOTS, Palette};
use scenes::blackout::{CompletedFrames, FinishedPasses};
use scenes::explosion::state::{
    ArtSet, AsteroidContent, AsteroidField, BackdropContent, BackdropFrame, Burst, BurstGroup,
    BurstId, BurstShow, BurstTrack, DarkFrames, DrawingReference, ExplosionScene, ExplosionStage,
    ExplosionState, MapDrawing, PictureAge, PictureColours, PlaneView, SkyContent, SpacePalette,
    SpriteDrawing, StationFlashStyle,
};
use scenes::explosion::{
    AdmissionRefused, CutEnd, DrawSubject, Explosion, ExplosionRefusal, ExplosionReport,
    FrameAdvance, HandOn, MapRegion, OriginOutsideRows, PublishedPicture, Rules,
    SceneDrawDescription, SceneEvent, StationObservation, StationState, backdrop_frame,
};
use scenes::refusal::SceneDataError;
use scenes::zebes;
use scenes::zebes::content::SubtitleChoice;
use serde::{Deserialize, Serialize};
use sound::{MusicHeard, MusicReply, MusicRequest, MusicWaiting};
use types::NamedStart;
use types::program::clip;
use types::{Fixed, Pair, program};

const SUBPIXELS_PER_PIXEL: f64 = 65_536.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
    entry_vector: Vec<EntryVector>,
    burst_restore: Vec<BurstRestoreVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    music: Option<MusicWaiting>,
    cut: Option<CutEnd>,
    entry: Option<Entry>,
    rules: Option<RulesRow>,
    scene: Option<SceneRow>,
    before: Snapshot,
    after: Snapshot,
    output: Output,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Entry {
    StationExplosionBegins,
    SavedState,
}

#[derive(Deserialize)]
enum FlightHandoff {
    BeginZebesFlight,
    StayWithStation,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Admission {
    Accepted,
    Refused,
}

impl Admission {
    const fn of<T, E>(result: &Result<T, E>) -> Self {
        match result {
            Ok(_) => Self::Accepted,
            Err(_) => Self::Refused,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    hold_frames: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneRow {
    art: Option<String>,
    palette: Option<String>,
    flash_style: Option<String>,
    ship_front: Option<String>,
    empty_map: Option<String>,
    light: Option<String>,
    pieces: Option<BTreeMap<String, Vec<PieceRow>>>,
    colours: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize, PartialEq, Eq)]
struct DrawRow {
    subject: String,
    x: i32,
    y: i32,
    colours: String,
}

impl fmt::Debug for DrawRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.subject)
            .field(&self.x)
            .field(&self.y)
            .field(&self.colours)
            .finish()
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum PlaceRow {
    At(i32, i16),
    Word(String),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
struct SubjectPlaces {
    subject: String,
    places: Vec<PlaceRow>,
}

#[derive(Deserialize)]
struct BurstRow {
    id: BurstId,
    update: i16,
    x: f64,
    y: f64,
    sample: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    stage: Option<String>,
    pose: Option<PoseRow>,
    level: Option<u8>,
    fade: Option<u8>,
    age: Option<u32>,
    sky: Option<SkyRow>,
    bursts: Option<Vec<BurstRow>>,
    view: Option<String>,
    hold: Option<u16>,
    dark: Option<u8>,
    draws: Option<Vec<DrawRow>>,
    pieces: Option<Vec<SubjectPlaces>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    setup: Option<String>,
    palette: Option<String>,
    music: Option<Vec<MusicRequest>>,
    flash: Option<FlashRow>,
    map_writes: Option<Vec<MapWriteRow>>,
    handoff: Option<FlightHandoff>,
    effects: Option<Vec<Vec<String>>>,
    picture: Option<String>,
    outcome: Option<Admission>,
    described: Option<Vec<DrawRow>>,
    described_burst: Option<Vec<DescribedBurst>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlashRow {
    style: String,
    center: CenterRow,
}

#[derive(Deserialize)]
struct MapWriteRow {
    drawing: String,
    region: String,
}

#[derive(Deserialize, Clone, Copy)]
struct PieceRow {
    column: i16,
    row: i8,
}

#[derive(Deserialize)]
struct CenterRow {
    x: f64,
    y: f64,
}

#[derive(Deserialize, Clone, Copy)]
struct PoseRow {
    angle: u8,
    zoom: u16,
    x: f64,
    y: f64,
}

#[derive(Deserialize, Clone, Copy)]
struct SkyRow {
    large: f64,
    small: f64,
    frame: BackdropFrame,
}

fn advance(cut: Option<CutEnd>, music: &MusicReply) -> FrameAdvance<'_> {
    if cut.unwrap_or(CutEnd::Finished) == CutEnd::Finished {
        finished_cut(music)
    } else {
        FrameAdvance::Unfinished
    }
}

const fn finished_cut(music: &MusicReply) -> FrameAdvance<'_> {
    cut_completing(CompletedFrames::ONE, music)
}

const fn cut_completing(completed: CompletedFrames, music: &MusicReply) -> FrameAdvance<'_> {
    FrameAdvance::Finished { completed, music }
}

fn model(scene: &ExplosionScene, rules: Rules) -> Explosion<'_> {
    Explosion {
        scene,
        rules,
        sprite_budget: budget::Rules::REFERENCE,
    }
}

impl Vector {
    fn music(&self) -> MusicReply {
        music_reply(self.music.unwrap_or(MusicWaiting::Pending))
    }
}

fn effect_ref(name: &str) -> Result<ColourEffectRef, String> {
    match name {
        "NavigationLight" => Ok(ColourEffectRef(0)),
        "AmberBlink" => Ok(ColourEffectRef(1)),
        other => Err(other.to_owned()),
    }
}

fn vector_file() -> VectorFile {
    vector_file::load("screens-explosion").expect("the vector file reads")
}

fn vectors() -> Vec<Vector> {
    vector_file().vector
}

fn subpixels(pixels: f64) -> Fixed {
    let scaled = pixels * SUBPIXELS_PER_PIXEL;
    let signed = format!("{scaled}").parse::<i32>().ok();
    assert_ne!(
        signed, None,
        "{pixels} px is not a whole number of subpixels"
    );
    num::Wrapping(signed.expect("a whole number of subpixels").cast_unsigned())
}

fn point(x: f64, y: f64) -> Pair<Fixed> {
    Pair {
        x: subpixels(x),
        y: subpixels(y),
    }
}

fn sprite(name: &str) -> SpriteDrawing {
    SpriteDrawing {
        reference: DrawingReference(name.to_owned()),
        figure: SpriteFigure::EMPTY,
    }
}

fn piece(PieceRow { column, row }: PieceRow) -> SpritePiece {
    SpritePiece {
        offset: PieceOffset::new(column, row).expect("a column offset of -256 to 255"),
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::FIRST,
            colour_row: SpriteSet::FIRST,
            priority: SpritePriority::BEHIND_ALL,
            flip: types::Flip::None,
        },
    }
}

fn colours(name: &str) -> PictureColours {
    PictureColours {
        name: name.to_owned(),
        row: SpriteSet::FIRST,
    }
}

struct TrackPlan {
    pictures: u8,
    frames: u16,
    blank: Option<u16>,
    passes: u16,
}

fn track(
    TrackPlan {
        pictures,
        frames,
        blank,
        passes,
    }: TrackPlan,
    palette: PictureColours,
) -> BurstTrack {
    let drawings = (1..=pictures).map(|position| program::Step::Show {
        hold: program::Frames::new(frames).unwrap(),
        shows: BurstShow::Drawing(sprite(&position.to_string())),
    });
    let blanks = blank.map(|duration| program::Step::Show {
        hold: program::Frames::new(duration).unwrap(),
        shows: BurstShow::Blank,
    });
    let repeat = match passes {
        0 | 1 => None,
        _ => Some(program::Step::Repeat {
            from: program::StepIndex(0),
            times: program::Times::new(passes).unwrap(),
        }),
    };
    let rows = drawings
        .chain(blanks)
        .chain(repeat)
        .chain([program::Step::End])
        .collect();
    BurstTrack::new(program::Program(rows), palette).unwrap()
}

fn scene_for(row: Option<&SceneRow>) -> ExplosionScene {
    let scene = shipped_scene(row);
    for name in row
        .and_then(|r| r.pieces.as_ref())
        .into_iter()
        .flat_map(BTreeMap::keys)
    {
        assert_ne!(
            PIECED_DRAWINGS.iter().position(|drawing| drawing == name),
            None,
            "no pieces for drawing {name}"
        );
    }
    let groups = row
        .and_then(|r| r.colours.as_ref())
        .into_iter()
        .flat_map(BTreeMap::keys);
    for name in groups.filter(|name| name.as_str() != "sky") {
        assert_eq!(group_of(name).err(), None, "unknown burst group");
    }
    scene
}

fn figure_of(pieces: &[PieceRow]) -> SpriteFigure {
    SpriteFigure::new(pieces.iter().copied().map(piece).collect(), Vec::new()).unwrap()
}

const PIECED_DRAWINGS: [&str; 4] = ["large", "small", "backdrop-1", "backdrop-2"];

fn pieced(row: Option<&SceneRow>, key: &str, name: &str) -> SpriteDrawing {
    SpriteDrawing {
        reference: DrawingReference(name.to_owned()),
        figure: match row
            .and_then(|r| r.pieces.as_ref())
            .and_then(|pieces| pieces.get(key))
        {
            Some(pieces) => figure_of(pieces),
            None => SpriteFigure::EMPTY,
        },
    }
}

fn palette_for(row: Option<&SceneRow>, key: &str, shipped: &str) -> PictureColours {
    match row
        .and_then(|r| r.colours.as_ref())
        .and_then(|given| given.get(key))
    {
        Some(given) => colours(given),
        None => colours(shipped),
    }
}

fn shipped_scene(row: Option<&SceneRow>) -> ExplosionScene {
    let pick = |chosen: Option<&String>, shipped: &str| match chosen {
        Some(selection) => selection.clone(),
        None => shipped.to_owned(),
    };
    ExplosionScene {
        art: ArtSet(pick(row.and_then(|r| r.art.as_ref()), "StationArt")),
        space_palette: SpacePalette(pick(row.and_then(|r| r.palette.as_ref()), "SpacePalette")),
        flash_style: StationFlashStyle(pick(
            row.and_then(|r| r.flash_style.as_ref()),
            "StationFlash",
        )),
        navigation_light: effect_ref(&pick(row.and_then(|r| r.light.as_ref()), "NavigationLight"))
            .expect("no colour effect reference"),
        ship_front: MapDrawing(pick(row.and_then(|r| r.ship_front.as_ref()), "ShipFront")),
        empty_drawing: MapDrawing(pick(row.and_then(|r| r.empty_map.as_ref()), "Empty")),
        pivot: Pair { x: 52, y: 48 },
        sky: shipped_sky(row),
        tracks: shipped_tracks(row),
    }
}

fn shipped_tracks(row: Option<&SceneRow>) -> EnumMap<BurstGroup, BurstTrack> {
    let final_group = track(
        TrackPlan {
            pictures: 6,
            frames: 5,
            blank: None,
            passes: 1,
        },
        palette_for(row, "final", "Bursts"),
    );
    let first = track(
        TrackPlan {
            pictures: 6,
            frames: 3,
            blank: None,
            passes: 1,
        },
        palette_for(row, "first", "Bursts"),
    );
    let middle = track(
        TrackPlan {
            pictures: 6,
            frames: 3,
            blank: Some(16),
            passes: 6,
        },
        palette_for(row, "middle", "Bursts"),
    );
    let last = track(
        TrackPlan {
            pictures: 4,
            frames: 5,
            blank: Some(8),
            passes: 7,
        },
        palette_for(row, "last", "Bursts"),
    );
    EnumMap::from_array([final_group, first, middle, last])
}

fn shipped_sky(row: Option<&SceneRow>) -> SkyContent {
    SkyContent {
        asteroids: shipped_asteroids(row),
        backdrop: BackdropContent {
            place: Pair { x: 112, y: 87 },
            drawings: shipped_backdrop(row),
        },
        palette: palette_for(row, "sky", "Sky"),
    }
}

fn shipped_asteroids(row: Option<&SceneRow>) -> EnumMap<AsteroidField, AsteroidContent> {
    let large = AsteroidContent {
        start: Pair { x: 80, y: 159 },
        speed: subpixels(0.25),
        drawing: pieced(row, "large", "LargeAsteroids"),
    };
    let small = AsteroidContent {
        start: Pair { x: 128, y: 96 },
        speed: subpixels(0.03125),
        drawing: pieced(row, "small", "SmallAsteroids"),
    };
    EnumMap::from_array([large, small])
}

fn shipped_backdrop(row: Option<&SceneRow>) -> EnumMap<BackdropFrame, SpriteDrawing> {
    let first = pieced(row, "backdrop-1", "PurpleFirst");
    let second = pieced(row, "backdrop-2", "PurpleSecond");
    EnumMap::from_array([first, second])
}

fn rules_for(row: Option<&RulesRow>) -> Rules {
    match row {
        None => Rules::SPACE_REFERENCE,
        Some(entry) => Rules {
            hold_frames: program::Frames::new(entry.hold_frames).unwrap(),
        },
    }
}

fn stage_of(name: &str, hold: Option<u16>, dark: Option<u8>) -> Result<ExplosionStage, String> {
    match name {
        "Pending" => Ok(ExplosionStage::Pending(
            DarkFrames::new(dark.unwrap_or(0)).expect("a dark wait of 0 to 9"),
        )),
        "WaitingForMusic" => Ok(ExplosionStage::WaitingForMusic),
        "Revealing" => Ok(ExplosionStage::Revealing),
        "Station" => Ok(ExplosionStage::Station),
        "Departing" => Ok(ExplosionStage::Departing),
        "Holding" => Ok(ExplosionStage::Holding(
            program::Frames::new(hold.unwrap_or(0)).expect("a hold of 1 or more"),
        )),
        "Dimming" => Ok(ExplosionStage::Dimming),
        "Complete" => Ok(ExplosionStage::Complete),
        other => Err(other.to_owned()),
    }
}

fn stage_name(stage: ExplosionStage) -> String {
    match stage {
        ExplosionStage::Pending(_) => "Pending",
        ExplosionStage::WaitingForMusic => "WaitingForMusic",
        ExplosionStage::Revealing => "Revealing",
        ExplosionStage::Station => "Station",
        ExplosionStage::Departing => "Departing",
        ExplosionStage::Holding(_) => "Holding",
        ExplosionStage::Dimming => "Dimming",
        ExplosionStage::Complete => "Complete",
    }
    .to_owned()
}

fn hold_of(stage: ExplosionStage) -> u16 {
    match stage {
        ExplosionStage::Holding(left) => left.get(),
        ExplosionStage::Pending(_)
        | ExplosionStage::WaitingForMusic
        | ExplosionStage::Revealing
        | ExplosionStage::Station
        | ExplosionStage::Departing
        | ExplosionStage::Dimming
        | ExplosionStage::Complete => 0,
    }
}

fn dark_of(stage: ExplosionStage) -> Option<u8> {
    match stage {
        ExplosionStage::Pending(dark) => Some(dark.get()),
        ExplosionStage::WaitingForMusic
        | ExplosionStage::Revealing
        | ExplosionStage::Station
        | ExplosionStage::Departing
        | ExplosionStage::Holding(_)
        | ExplosionStage::Dimming
        | ExplosionStage::Complete => None,
    }
}

fn light_of(level: u8) -> ScreenLight {
    match Level::new(level).unwrap() {
        Level::BLACK => ScreenLight::BLACK,
        shown => ScreenLight::Lit(shown),
    }
}

fn fade_of(wait: u8) -> Result<FadeCount, u8> {
    match wait {
        0 => Ok(FadeCount::ZERO),
        1 => Ok(FadeCount::ONE),
        other => Err(other),
    }
}

fn view_of(name: &str) -> Result<PlaneView, String> {
    match name {
        "Station" => Ok(PlaneView::Station),
        "Gunship" => Ok(PlaneView::Gunship),
        other => Err(other.to_owned()),
    }
}

fn pose_of(PoseRow { angle, zoom, x, y }: PoseRow) -> PlanePose {
    PlanePose {
        angle: PlaneAngle(angle),
        zoom: PlaneZoom::new(zoom).expect("a zoom of 0 to 32,767"),
        scroll: point(x, y),
    }
}

fn group_of(name: &str) -> Result<BurstGroup, String> {
    match name {
        "final" => Ok(BurstGroup::Final),
        "first" => Ok(BurstGroup::First),
        "middle" => Ok(BurstGroup::Middle),
        "last" => Ok(BurstGroup::Last),
        other => Err(other.to_owned()),
    }
}

fn group_name(group: BurstGroup) -> String {
    match group {
        BurstGroup::Final => "final",
        BurstGroup::First => "first",
        BurstGroup::Middle => "middle",
        BurstGroup::Last => "last",
    }
    .to_owned()
}

fn cursor_at_update(track: &BurstTrack, update: i16) -> program::Cursor {
    let start = program::Cursor {
        hold: if update < 0 {
            program::Frames::new(update.unsigned_abs()).unwrap()
        } else {
            program::Frames::ONE
        },
        ..clip::START
    };
    (0..=update).fold(start, |cursor, _| next_cursor(cursor, track))
}

fn next_cursor(cursor: program::Cursor, track: &BurstTrack) -> program::Cursor {
    clip::run(cursor, track.program())
        .after
        .expect("the vector describes a live burst")
}

fn burst_of(
    &BurstRow {
        id, update, x, y, ..
    }: &BurstRow,
    scene: &ExplosionScene,
) -> Burst {
    Burst {
        id,
        cursor: cursor_at_update(&scene.tracks[id.group], update),
        position: point(x, y),
    }
}

fn start_of(vector: &Vector, scene: &ExplosionScene) -> ExplosionState {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    if vector.entry == Some(Entry::StationExplosionBegins) {
        ExplosionState::begun()
    } else {
        state_of(&vector.before, scene)
    }
}

fn state_of(snapshot: &Snapshot, scene: &ExplosionScene) -> ExplosionState {
    let begun = ExplosionState::begun();
    ExplosionState {
        stage: stage_of(
            snapshot.stage.as_deref().unwrap_or("Pending"),
            snapshot.hold,
            snapshot.dark,
        )
        .expect("unknown stage"),
        light: light_of(snapshot.level.unwrap_or(0)),
        fade: fade_of(snapshot.fade.unwrap_or(0)).expect("a fade wait of"),
        pose: match snapshot.pose {
            Some(pose) => pose_of(pose),
            None => begun.pose,
        },
        view: match snapshot.view.as_deref() {
            Some(view) => view_of(view).expect("unknown view"),
            None => begun.view,
        },
        age: PictureAge(snapshot.age.unwrap_or(0)),
        asteroids: match snapshot.sky {
            Some(SkyRow { large, small, .. }) => {
                EnumMap::from_array([subpixels(large), subpixels(small)])
            }
            None => begun.asteroids,
        },
        bursts: snapshot
            .bursts
            .iter()
            .flatten()
            .map(|row| burst_of(row, scene))
            .collect(),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct BurstReading {
    burst: Burst,
    sample: Option<DrawingReference>,
}

#[derive(Debug, PartialEq, Eq)]
struct SkyReading {
    large: Fixed,
    small: Fixed,
    frame: BackdropFrame,
}

struct PictureReadings {
    sky: SkyReading,
    bursts: Vec<BurstReading>,
}

fn sample_reference(track: &BurstTrack, cursor: program::Cursor) -> Option<DrawingReference> {
    match track.program().showing(cursor) {
        Some(BurstShow::Drawing(drawing)) => Some(drawing.reference.clone()),
        Some(BurstShow::Blank) | None => None,
    }
}

fn picture_readings(state: &ExplosionState, scene: &ExplosionScene) -> PictureReadings {
    let bursts = state
        .bursts
        .iter()
        .map(|&burst| BurstReading {
            burst,
            sample: sample_reference(&scene.tracks[burst.id.group], burst.cursor),
        })
        .collect();
    let [large, small] = state.asteroids.into_array();
    let sky = SkyReading {
        large,
        small,
        frame: backdrop_frame(state.age),
    };
    PictureReadings { sky, bursts }
}

fn subject_name(subject: DrawSubject) -> String {
    match subject {
        DrawSubject::LargeAsteroids => "large".to_owned(),
        DrawSubject::SmallAsteroids => "small".to_owned(),
        DrawSubject::Backdrop(BackdropFrame::First) => "backdrop-1".to_owned(),
        DrawSubject::Backdrop(BackdropFrame::Second) => "backdrop-2".to_owned(),
        DrawSubject::Burst(id) => format!("{}-{}", group_name(id.group), id.occurrence),
    }
}

fn subject_drawing(
    subject: DrawSubject,
    state: &ExplosionState,
    scene: &ExplosionScene,
) -> SpriteDrawing {
    let sky = &scene.sky;
    let [large, small] = sky.asteroids.as_array();
    match subject {
        DrawSubject::LargeAsteroids => large.drawing.clone(),
        DrawSubject::SmallAsteroids => small.drawing.clone(),
        DrawSubject::Backdrop(frame) => sky.backdrop.drawings[frame].clone(),
        DrawSubject::Burst(id) => {
            let burst = state.bursts.iter().find(|burst| burst.id == id).unwrap();
            scene.tracks[id.group]
                .program()
                .showing(burst.cursor)
                .and_then(shown_drawing)
                .expect("described burst must have a live drawing")
                .clone()
        }
    }
}

const fn shown_drawing(show: &BurstShow) -> Option<&SpriteDrawing> {
    match show {
        BurstShow::Drawing(drawing) => Some(drawing),
        BurstShow::Blank => None,
    }
}

fn draw_row(draw: &SceneDrawDescription) -> DrawRow {
    DrawRow {
        subject: subject_name(draw.subject),
        x: i32::from(draw.place.x),
        y: i32::from(draw.place.y),
        colours: draw.colours.name.clone(),
    }
}

fn place_rows(request: usize, frame: &SpriteFrame) -> Vec<PlaceRow> {
    let request_id = SpriteRequestIndex(request);
    frame
        .writes
        .iter()
        .filter(|piece| piece.request == request_id)
        .map(|piece| place_row(piece.decoded))
        .collect::<Option<Vec<PlaceRow>>>()
        .expect("explosion parks pieces")
}

fn place_row(decoded: SpriteDecodedPlace) -> Option<PlaceRow> {
    match decoded {
        SpriteDecodedPlace::Point(point) => Some(PlaceRow::At(i32::from(point.x), point.y)),
        SpriteDecodedPlace::Parked => Some(PlaceRow::Word("hidden".to_owned())),
        SpriteDecodedPlace::Sunk { .. } => None,
    }
}

fn unshown(request: usize, frame: &SpriteFrame) -> usize {
    let budget::Pieces(count) = frame
        .outcomes
        .get(request)
        .copied()
        .and_then(capped)
        .expect("each explosion draw is admitted");
    usize::from(count)
}

const fn capped(outcome: SpriteRequestOutcome) -> Option<budget::Pieces> {
    match outcome {
        SpriteRequestOutcome::Admitted { capped, .. } => Some(capped),
        SpriteRequestOutcome::MissingLayer | SpriteRequestOutcome::OutsideWindow => None,
    }
}

fn check_draw_sources(
    gaps: &mut Mismatches,
    state: &ExplosionState,
    scene: &ExplosionScene,
    report: &ExplosionReport,
) {
    for (request, draw) in report.draws.iter().enumerate() {
        let expected = subject_drawing(draw.subject, state, scene);
        gaps.check("draw drawing", &expected.reference, &draw.drawing);
        if let Some(picture) = &report.picture {
            let frame = &picture.sprite_frame;
            let counted = place_rows(request, frame)
                .len()
                .strict_add(unshown(request, frame));
            gaps.check("draw budget", &expected.figure.pieces().len(), &counted);
        }
    }
}

fn check_draws(gaps: &mut Mismatches, vector: &Vector, report: &ExplosionReport) {
    for rows in [
        vector.after.draws.as_ref(),
        vector.output.described.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        let actual: Vec<DrawRow> = report.draws.iter().map(draw_row).collect();
        gaps.check("draws", rows, &actual);
    }
    if let Some(rows) = &vector.output.described_burst {
        gaps.check("described bursts", rows, &described_bursts(&report.draws));
    }
    match &report.picture {
        None => gaps.check("after.pieces", &None, &vector.after.pieces),
        Some(picture) => check_pieces(gaps, vector, report, &picture.sprite_frame),
    }
}

fn check_pieces(
    gaps: &mut Mismatches,
    vector: &Vector,
    report: &ExplosionReport,
    frame: &SpriteFrame,
) {
    if let Some(rows) = &vector.after.pieces {
        let actual: Vec<SubjectPlaces> = report
            .draws
            .iter()
            .enumerate()
            .map(|(request, draw)| SubjectPlaces {
                subject: subject_name(draw.subject),
                places: place_rows(request, frame),
            })
            .filter(|row| !row.places.is_empty())
            .collect();
        gaps.check("pieces", rows, &actual);
    }
    gaps.check("draw outcomes", &report.draws.len(), &frame.outcomes.len());
    let first_misordered = frame.writes.array_windows().position(is_misordered);
    gaps.check("published write order", &None, &first_misordered);
}

fn is_misordered([earlier, later]: &[SpritePlacedPiece; 2]) -> bool {
    later
        .request
        .cmp(&earlier.request)
        .then(later.piece.cmp(&earlier.piece))
        .is_lt()
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DescribedBurst {
    id: BurstId,
    drawing: String,
    at: [i16; 2],
    colours: String,
}

fn described_bursts(draws: &[SceneDrawDescription]) -> Vec<DescribedBurst> {
    draws.iter().filter_map(described_burst).collect()
}

fn described_burst(draw: &SceneDrawDescription) -> Option<DescribedBurst> {
    let DrawSubject::Burst(id) = draw.subject else {
        return None;
    };
    let DrawingReference(drawing) = &draw.drawing;
    Some(DescribedBurst {
        id,
        drawing: drawing.clone(),
        at: [draw.place.x, draw.place.y],
        colours: draw.colours.name.clone(),
    })
}

fn expected_sky(
    SkyRow {
        large,
        small,
        frame,
    }: SkyRow,
) -> SkyReading {
    SkyReading {
        large: subpixels(large),
        small: subpixels(small),
        frame,
    }
}

fn expected_bursts(rows: &[BurstRow], scene: &ExplosionScene) -> Vec<BurstReading> {
    rows.iter()
        .map(|row| BurstReading {
            burst: burst_of(row, scene),
            sample: num::NonZeroU8::new(row.sample)
                .map(|nonzero| DrawingReference(nonzero.to_string())),
        })
        .collect()
}

const fn music_reply(waiting: MusicWaiting) -> MusicReply {
    MusicReply {
        waiting,
        set: None,
        track: MusicHeard::Silence,
    }
}

fn map_region(name: &str) -> Result<MapRegion, String> {
    match name {
        "Upper" => Ok(MapRegion::Upper),
        "Lower" => Ok(MapRegion::Lower),
        other => Err(other.to_owned()),
    }
}

fn expected_events(output: &Output) -> Vec<SceneEvent> {
    let setup = output
        .setup
        .iter()
        .map(|art| SceneEvent::InstallArt(ArtSet(art.clone())));
    let palette = output
        .palette
        .iter()
        .map(|palette| SceneEvent::ReplaceSpacePalette(SpacePalette(palette.clone())));
    let music = output
        .music
        .iter()
        .flatten()
        .cloned()
        .map(SceneEvent::Music);
    let flash = output.flash.iter().map(flash_event);
    let map_writes = output.map_writes.iter().flatten().map(map_event);
    let effects = output
        .effects
        .iter()
        .flatten()
        .map(|request| effect_event(request).expect("unknown colour effect request"));
    let handoff = match output.handoff {
        Some(FlightHandoff::BeginZebesFlight) => Some(SceneEvent::BeginZebesFlight),
        Some(FlightHandoff::StayWithStation) | None => None,
    };
    setup
        .chain(palette)
        .chain(effects)
        .chain(music)
        .chain(flash)
        .chain(map_writes)
        .chain(handoff)
        .collect()
}

fn flash_event(flash: &FlashRow) -> SceneEvent {
    SceneEvent::StartStationFlash {
        style: StationFlashStyle(flash.style.clone()),
        center: point(flash.center.x, flash.center.y),
    }
}

fn map_event(write: &MapWriteRow) -> SceneEvent {
    SceneEvent::InstallMapDrawing {
        drawing: MapDrawing(write.drawing.clone()),
        region: map_region(&write.region).expect("unknown map region"),
    }
}

fn effect_event(request: &[String]) -> Result<SceneEvent, &[String]> {
    match request {
        [verb] if verb == "stop" => Ok(SceneEvent::StopColourEffects),
        [verb, effect] if verb == "start" => Ok(SceneEvent::StartColourEffect(
            effect_ref(effect).expect("no colour effect reference"),
        )),
        other => Err(other),
    }
}

const fn origin_outside_rows(refusal: ExplosionRefusal) -> Option<OriginOutsideRows> {
    match refusal {
        ExplosionRefusal::OriginOutsideRows(origin) => Some(origin),
        ExplosionRefusal::InvalidBurstCursor(_)
        | ExplosionRefusal::DuplicateBurstId(_)
        | ExplosionRefusal::NoOwnerSet(_) => None,
    }
}

fn check_picture(
    gaps: &mut Mismatches,
    expected: Option<&str>,
    report: &ExplosionReport,
    state: &ExplosionState,
) {
    match &report.picture {
        None => gaps.check("picture", &expected, &Some("none")),
        Some(picture) => {
            gaps.check("plane", &transform(state.pose), &picture.plane);
            gaps.check("picture", &expected, &Some("draws"));
        }
    }
}

#[derive(Default)]
struct Mismatches {
    found: Vec<String>,
}

impl Mismatches {
    fn check<T: PartialEq + Debug>(&mut self, field: &str, expected: &T, actual: &T) {
        if expected != actual {
            self.found
                .push(format!("{field}: expected {expected:?}, got {actual:?}"));
        }
    }
}

fn check_before(
    gaps: &mut Mismatches,
    vector: &Vector,
    state: &ExplosionState,
    scene: &ExplosionScene,
) {
    let PictureReadings { sky, bursts } = picture_readings(state, scene);
    if let Some(row) = vector.before.sky {
        gaps.check("before sky", &expected_sky(row), &sky);
    }
    if let Some(rows) = &vector.before.bursts {
        gaps.check("before bursts", &expected_bursts(rows, scene), &bursts);
    }
    gaps.check("before.draws", &None, &vector.before.draws);
    gaps.check("before.pieces", &None, &vector.before.pieces);
}

fn check_after(
    gaps: &mut Mismatches,
    vector: &Vector,
    state: &ExplosionState,
    scene: &ExplosionScene,
) {
    let after = &vector.after;
    if let Some(stage) = &after.stage {
        gaps.check("stage", stage, &stage_name(state.stage));
    }
    if let Some(dark) = after.dark {
        gaps.check("dark", &Some(dark), &dark_of(state.stage));
    }
    if let Some(pose) = after.pose {
        gaps.check("pose", &pose_of(pose), &state.pose);
    }
    if let Some(level) = after.level {
        gaps.check("level", &light_of(level), &state.light);
    }
    if let Some(fade) = after.fade {
        gaps.check("fade", &fade_of(fade).expect("a fade wait of"), &state.fade);
    }
    if let Some(age) = after.age {
        gaps.check("age", &PictureAge(age), &state.age);
    }
    if let Some(view) = &after.view {
        gaps.check("view", &view_of(view).expect("unknown view"), &state.view);
    }
    if let Some(hold) = after.hold {
        gaps.check("hold", &hold, &hold_of(state.stage));
    }
    let PictureReadings { sky, bursts } = picture_readings(state, scene);
    if let Some(row) = after.sky {
        gaps.check("sky", &expected_sky(row), &sky);
    }
    if let Some(rows) = &after.bursts {
        gaps.check("bursts", &expected_bursts(rows, scene), &bursts);
    }
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    let _ = vector_file::check_cases(vectors.iter().map(checked_case))
        .expect("every vector case passes");
}

fn checked_case(vector: &Vector) -> Result<(), String> {
    vector_file::check_source(&vector.id, &vector.source).expect("the case source is recognized");
    let mut gaps = Mismatches::default();
    let scene = &scene_for(vector.scene.as_ref());
    let explosion = model(scene, rules_for(vector.rules.as_ref()));
    let mut station = stand_in_station(start_of(vector, scene));
    let before = station.clone();
    let mut finished = FinishedPasses::default();
    check_before(&mut gaps, vector, &station.scene, scene);
    let music = vector.music();
    let result = explosion.step(&mut station, &mut finished, advance(vector.cut, &music));
    check_after(&mut gaps, vector, &station.scene, scene);
    gaps.check(
        "outcome",
        &vector.output.outcome.unwrap_or(Admission::Accepted),
        &Admission::of(&result),
    );
    let events = match result {
        Ok(report) => {
            check_draws(&mut gaps, vector, &report);
            check_draw_sources(&mut gaps, &station.scene, scene, &report);
            check_picture(
                &mut gaps,
                vector.output.picture.as_deref(),
                &report,
                &station.scene,
            );
            report.events
        }
        Err(refusal) => {
            assert_ne!(origin_outside_rows(refusal), None, "{}", vector.id);
            gaps.check("refused state", &before, &station);
            refused_events(&mut gaps, vector, finished)
        }
    };
    gaps.check("output", &expected_events(&vector.output), &events);
    vector_file::case_result(&vector.id, &gaps.found)
}

fn refused_events(
    gaps: &mut Mismatches,
    vector: &Vector,
    finished: FinishedPasses,
) -> Vec<SceneEvent> {
    gaps.check("refused picture", &None, &vector.output.picture);
    gaps.check(
        "refused completed passes",
        &FinishedPasses::default(),
        &finished,
    );
    gaps.check("after.draws", &None, &vector.after.draws);
    gaps.check("after.pieces", &None, &vector.after.pieces);
    gaps.check("output.described", &None, &vector.output.described);
    gaps.check(
        "output.described_burst",
        &None,
        &vector.output.described_burst,
    );
    Vec::new()
}

#[test]
fn held_draws_matches_the_unfinished_report() {
    let vector = vectors()
        .into_iter()
        .find(|vector| vector.id == "C-held-burst-order")
        .unwrap();
    let scene = scene_for(vector.scene.as_ref());
    let mut station = stand_in_station(start_of(&vector, &scene));
    let before = station.clone();
    let mut finished = FinishedPasses(300);
    let held = scene.held_draws(&station.scene).unwrap();
    let report = model(&scene, Rules::SPACE_REFERENCE)
        .step(&mut station, &mut finished, FrameAdvance::Unfinished)
        .unwrap();
    assert_eq!(
        report,
        ExplosionReport {
            draws: held,
            events: Vec::new(),
            picture: None,
        }
    );
    assert_eq!(station, before);
    assert_eq!(finished, FinishedPasses(300));
}

#[test]
fn held_draws_uses_the_scene_tracks_to_admit_the_cursor() {
    let scene = shipped_scene(None);
    let other_scene = with_first_track(
        scene.clone(),
        track(
            TrackPlan {
                pictures: 1,
                frames: 1,
                blank: None,
                passes: 1,
            },
            colours("Bursts"),
        ),
    );
    let burst = Burst {
        id: BurstId {
            group: BurstGroup::First,
            occurrence: num::NonZeroU8::MIN,
        },
        cursor: cursor_at_update(&scene.tracks[BurstGroup::First], 1),
        position: point(120.0, 100.0),
    };
    let station = restore_station(700, ::std::vec::Vec::from([burst]));

    assert_ne!(
        scene
            .held_draws(&station.scene)
            .unwrap()
            .iter()
            .position(|draw| draw.subject == DrawSubject::Burst(burst.id)),
        None
    );
    assert_eq!(
        other_scene.held_draws(&station.scene),
        Err(ExplosionRefusal::InvalidBurstCursor(burst.id))
    );
}

#[test]
fn held_draws_admits_bursts_even_while_the_scene_is_pending() {
    let scene = shipped_scene(None);
    let mut state = ExplosionState::begun();
    let burst = Burst {
        id: BurstId {
            group: BurstGroup::First,
            occurrence: num::NonZeroU8::MIN,
        },
        cursor: clip::START,
        position: point(120.0, 100.0),
    };

    state.bursts.push(burst);
    assert_eq!(scene.held_draws(&state), Ok(Vec::new()));

    state.bursts.push(burst);
    assert_eq!(
        scene.held_draws(&state),
        Err(ExplosionRefusal::DuplicateBurstId(burst.id))
    );

    let moved = ExplosionState {
        bursts: Vec::from([Burst {
            cursor: program::Cursor {
                at: program::At::Before(program::StepIndex(1)),
                ..clip::START
            },
            ..burst
        }]),
        ..state
    };
    assert_eq!(
        scene.held_draws(&moved),
        Err(ExplosionRefusal::InvalidBurstCursor(burst.id))
    );
}

#[test]
fn imported_asteroid_motion_wraps_a_negative_fraction_after_addition() {
    let scene = with_asteroid_speed(shipped_scene(None), subpixels(-0.25));
    let mut station = stand_in_station(ExplosionState {
        stage: ExplosionStage::WaitingForMusic,
        asteroids: EnumMap::from_array([subpixels(0.125), types::ZERO]),
        ..ExplosionState::begun()
    });

    let music = music_reply(MusicWaiting::Pending);
    let advance = finished_cut(&music);
    let report = model(&scene, Rules::SPACE_REFERENCE)
        .step(&mut station, &mut FinishedPasses::default(), advance)
        .unwrap();

    assert_eq!(
        station.scene.asteroids[AsteroidField::Large],
        subpixels(511.875)
    );
    assert_ne!(
        report.picture, None,
        "the sky should publish on a finished music wait"
    );
    assert_eq!(report.draws.first().unwrap().place.x, 511);
}

fn with_asteroid_speed(shipped: ExplosionScene, speed: Fixed) -> ExplosionScene {
    let SkyContent {
        asteroids,
        backdrop,
        palette,
    } = shipped.sky;
    ExplosionScene {
        sky: SkyContent {
            asteroids: asteroids.map(|field, asteroid| match field {
                AsteroidField::Large => AsteroidContent { speed, ..asteroid },
                AsteroidField::Small => asteroid,
            }),
            backdrop,
            palette,
        },
        ..shipped
    }
}

fn blank_burst_scene(blank_hold: program::Frames) -> ExplosionScene {
    let shipped = shipped_scene(None);
    let scene = ExplosionScene {
        pivot: Pair { x: 30, y: 60 },
        ..shipped
    };
    let palette = scene.tracks[BurstGroup::First].palette.clone();
    let first = BurstTrack::new(
        program::Program(Vec::from([
            clip::show(BurstShow::Blank, blank_hold),
            program::Step::End,
        ])),
        palette,
    )
    .unwrap();
    with_first_track(scene, first)
}

fn with_first_track(scene: ExplosionScene, first: BurstTrack) -> ExplosionScene {
    let [final_track, _replaced, middle, last] = scene.tracks.into_array();
    ExplosionScene {
        tracks: EnumMap::from_array([final_track, first, middle, last]),
        ..scene
    }
}

fn advance_blank(explosion: &Explosion<'_>, current: &mut StationState<CarriedHealth, Vec<u16>>) {
    let music = music_reply(MusicWaiting::Pending);
    let report = explosion
        .step(
            current,
            &mut FinishedPasses::default(),
            finished_cut(&music),
        )
        .unwrap();
    assert_ne!(
        report.picture, None,
        "the sky should publish even when the burst is blank"
    );
    assert_eq!(
        report
            .draws
            .iter()
            .position(|draw| matches!(draw.subject, DrawSubject::Burst(_))),
        None
    );
}

fn started_blank_burst(
    station: &StationState<CarriedHealth, Vec<u16>>,
    blank_hold: program::Frames,
) -> Burst {
    let burst = station
        .scene
        .bursts
        .first()
        .copied()
        .expect("first advance must start the blank burst");
    assert_eq!(
        burst.cursor,
        program::Cursor {
            at: program::At::On(program::StepIndex(0)),
            hold: blank_hold,
            counter: None,
        }
    );
    assert_eq!(burst.position, point(47.25, 43.9375));
    burst
}

#[test]
fn an_authored_blank_holds_while_drifting_then_ends() {
    let blank_hold = program::Frames::new(2).unwrap();
    let scene = blank_burst_scene(blank_hold);
    let mut station = stand_in_station(ExplosionState {
        stage: ExplosionStage::Station,
        age: PictureAge(128),
        ..ExplosionState::begun()
    });
    let explosion = model(&scene, Rules::SPACE_REFERENCE);

    advance_blank(&explosion, &mut station);
    let burst = started_blank_burst(&station, blank_hold);

    advance_blank(&explosion, &mut station);
    let held_burst = station
        .scene
        .bursts
        .first()
        .expect("second advance must retain the blank burst");
    assert_eq!(held_burst.position, point(47.5, 43.875));
    assert_eq!(held_burst.cursor.hold, program::Frames::ONE);

    advance_blank(&explosion, &mut station);
    assert_eq!(
        station
            .scene
            .bursts
            .iter()
            .position(|live| live.id == burst.id),
        None
    );
}

#[test]
fn a_setup_cut_completing_two_frames_runs_the_scene_once() {
    let scene = shipped_scene(None);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let setup = stand_in_station(ExplosionState {
        stage: ExplosionStage::Pending(DarkFrames::new(0).unwrap()),
        ..ExplosionState::begun()
    });
    let mut one_finished = FinishedPasses(700);
    let mut two_finished = one_finished;
    let mut one_frame = setup.clone();
    let mut two_frames = setup;
    let music = music_reply(MusicWaiting::Pending);
    let two = CompletedFrames::new(2).unwrap();

    let once = explosion
        .step(&mut one_frame, &mut one_finished, finished_cut(&music))
        .unwrap();
    let report = explosion
        .step(
            &mut two_frames,
            &mut two_finished,
            cut_completing(two, &music),
        )
        .unwrap();

    assert_eq!(two_frames.scene.stage, ExplosionStage::WaitingForMusic);
    let installs = report
        .events
        .iter()
        .filter(|event| matches!(event, SceneEvent::InstallArt(_)))
        .count();
    assert_eq!(installs, 1, "one setup report");
    assert_eq!(report, once, "the scene runs once for the cut");
    assert_eq!(two_frames.scene, one_frame.scene);
    assert_eq!(one_finished, FinishedPasses(701));
    assert_eq!(two_finished, FinishedPasses(702));
}

#[test]
fn the_vector_file_holds_55_vectors() {
    assert_eq!(vectors().len(), 55);
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CarriedHealth {
    whole: u16,
    fractional: Option<u8>,
    carried: Option<String>,
}

const UNLISTED_PLACES: u8 = 8;
const UNLISTED_HOLD: u16 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryVector {
    id: String,
    source: String,
    entries: Vec<String>,
    entry: Option<CarriedRow>,
    before: Option<ObservedBefore>,
    takes: vector_file::NonEmpty<Take>,
    after: EntryAfter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Take {
    Admit,
    Finish,
    Stall,
    Restore,
    Observe,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CarriedRow {
    destination: NamedStart,
    finished: u16,
    subtitles: SubtitleChoice,
    health: CarriedHealth,
    palette: Option<Colour>,
    sprites: Option<Vec<u16>>,
    effect_places: Option<u8>,
    places: Option<Vec<Place>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObservedBefore {
    stage: Option<String>,
    dark: Option<u8>,
    flight: Option<CarriedRow>,
    stages: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObservedRow {
    observation: String,
    flight: Option<CarriedRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AdmissionRow {
    events: Vec<String>,
    colour_requests: Vec<String>,
    pages: Vec<String>,
    picture: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryAfter {
    destination: Option<NamedStart>,
    stage: Option<String>,
    dark: Option<u8>,
    level: Option<u8>,
    finished: Option<u16>,
    subtitles: Option<SubtitleChoice>,
    health: Option<CarriedHealth>,
    palette: Option<Colour>,
    sprites: Option<Vec<u16>>,
    effect_places: Option<usize>,
    active_effects: Option<usize>,
    events: Option<Vec<String>>,
    picture: Option<String>,
    admission: Option<AdmissionRow>,
    outcome: Option<Admission>,
    incoming: Option<CarriedRow>,
    observation: Option<String>,
    flight: Option<CarriedRow>,
    reads: Option<Vec<ObservedRow>>,
    observations: Option<Vec<String>>,
}

fn entry_vectors() -> Vec<EntryVector> {
    vector_file().entry_vector
}

fn filled_palette(colour: Colour) -> Box<Palette> {
    Box::new(Palette([colour; PALETTE_SLOTS]))
}

impl CarriedRow {
    fn hand_on(&self) -> HandOn<CarriedHealth, Vec<u16>> {
        HandOn {
            health: self.health.clone(),
            subtitles: self.subtitles,
            palette: filled_palette(self.palette.unwrap_or(Colour::BLACK)),
            sprites: self.sprites.clone().unwrap_or_default(),
            destination: self.destination,
        }
    }

    fn capacity(&self) -> num::NonZeroU8 {
        num::NonZeroU8::new(self.effect_places.unwrap_or(UNLISTED_PLACES))
            .expect("a positive count of colour effect places")
    }

    fn places(&self) -> ColourEffectsState {
        let Some(places) = &self.places else {
            return ColourEffectsState::all_free(self.capacity());
        };
        ColourEffectsState {
            places: places.clone(),
        }
    }

    fn station(&self, scene: ExplosionState) -> StationState<CarriedHealth, Vec<u16>> {
        StationState {
            scene,
            carried: self.hand_on(),
            places: self.places(),
        }
    }

    fn flight(&self) -> zebes::HandOn<CarriedHealth, Vec<u16>> {
        let carried = self.hand_on();
        zebes::HandOn {
            finished: FinishedPasses(self.finished),
            health: carried.health,
            subtitles: carried.subtitles,
            palette: carried.palette,
            sprites: carried.sprites,
            places: self.places(),
            destination: carried.destination,
        }
    }
}

const STAND_IN_CARRIES: CarriedRow = CarriedRow {
    destination: NamedStart::LandingSite,
    finished: 0,
    subtitles: SubtitleChoice::EnglishOnly,
    health: CarriedHealth {
        whole: 99,
        fractional: None,
        carried: None,
    },
    palette: None,
    sprites: None,
    effect_places: None,
    places: None,
};

fn stand_in_station(scene: ExplosionState) -> StationState<CarriedHealth, Vec<u16>> {
    STAND_IN_CARRIES.station(scene)
}

fn observed_station(before: &ObservedBefore, stage: &str) -> StationState<CarriedHealth, Vec<u16>> {
    let scene = ExplosionState {
        stage: stage_of(stage, Some(UNLISTED_HOLD), before.dark).expect("unknown stage"),
        ..ExplosionState::begun()
    };
    before
        .flight
        .as_ref()
        .unwrap_or(&STAND_IN_CARRIES)
        .station(scene)
}

fn restored(
    station: &StationState<CarriedHealth, Vec<u16>>,
) -> StationState<CarriedHealth, Vec<u16>> {
    let saved = toml::to_string(station).expect("the station State saves");
    let restored: StationState<CarriedHealth, Vec<u16>> =
        toml::from_str(&saved).expect("the station State restores");
    assert_eq!(station, &restored);
    restored
}

fn expected_observation(
    observation: &str,
    flight: Option<&CarriedRow>,
) -> StationObservation<CarriedHealth, Vec<u16>> {
    match flight {
        None => StationObservation::Stage(
            Deserialize::deserialize(
                serde::de::value::StrDeserializer::<serde::de::value::Error>::new(observation),
            )
            .expect("a named station stage"),
        ),
        Some(current) => {
            assert_eq!(observation, "HandOnPending", "only a flight is pending");
            StationObservation::HandOnPending(current.flight())
        }
    }
}

#[derive(Default)]
struct EntryRun {
    finished: FinishedPasses,
    station: Option<StationState<CarriedHealth, Vec<u16>>>,
    refusal: Option<Box<AdmissionRefused<CarriedHealth, Vec<u16>>>>,
    events: Vec<SceneEvent>,
    pictures: Vec<Option<PublishedPicture>>,
    reads: Vec<StationObservation<CarriedHealth, Vec<u16>>>,
}

impl EntryRun {
    fn take(&mut self, vector: &EntryVector, take: Take, explosion: &Explosion<'_>) {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        match take {
            Take::Admit => self.admit(vector),
            Take::Restore => self.station = Some(restored(self.station())),
            Take::Observe => self.observe(),
            Take::Finish => self.cut(explosion, finished_cut(&music_reply(MusicWaiting::Pending))),
            Take::Stall => self.cut(explosion, FrameAdvance::Unfinished),
        }
    }

    fn cut(&mut self, explosion: &Explosion<'_>, advance: FrameAdvance<'_>) {
        let station = self.station.as_mut().expect("a cut follows admission");
        let report = explosion
            .step(station, &mut self.finished, advance)
            .expect("the dark opening refuses no step");
        self.events.extend(report.events);
        self.pictures.push(report.picture);
    }

    fn admit(&mut self, vector: &EntryVector) {
        let row = vector
            .entry
            .as_ref()
            .expect("an Admit take reads the entry");
        let admitted = row.hand_on().admit(row.capacity());
        match admitted {
            Ok(station) => {
                self.station = Some(station);
                self.finished = FinishedPasses(row.finished);
            }
            Err(refusal) => self.refusal = Some(refusal),
        }
    }

    fn observe(&mut self) {
        let station = self.station();
        let before = station.clone();
        let observation = station.observe(self.finished, None).unwrap();
        assert_eq!(station, &before, "observing changes nothing");
        self.reads.push(observation);
    }

    fn station(&self) -> &StationState<CarriedHealth, Vec<u16>> {
        self.station
            .as_ref()
            .expect("the station exists before this take")
    }
}

fn run_entry(
    vector: &EntryVector,
    explosion: &Explosion<'_>,
    station: Option<StationState<CarriedHealth, Vec<u16>>>,
) -> EntryRun {
    let flight = vector
        .before
        .as_ref()
        .and_then(|before| before.flight.as_ref());
    let finished = FinishedPasses(flight.map(|row| row.finished).unwrap_or_default());
    let mut run = EntryRun {
        finished,
        station,
        ..EntryRun::default()
    };
    for &take in &vector.takes {
        run.take(vector, take, explosion);
    }
    run
}

fn no_rows(gaps: &mut Mismatches, field: &str, rows: &[String]) {
    gaps.check(field, &Vec::<String>::new(), &rows.to_vec());
}

fn check_carries(
    gaps: &mut Mismatches,
    after: &EntryAfter,
    station: &StationState<CarriedHealth, Vec<u16>>,
    count: FinishedPasses,
) {
    let carried = &station.carried;
    if let Some(destination) = after.destination {
        gaps.check("destination", &destination, &carried.destination);
    }
    if let Some(finished) = after.finished {
        gaps.check("finished", &FinishedPasses(finished), &count);
    }
    if let Some(subtitles) = after.subtitles {
        gaps.check("subtitles", &subtitles, &carried.subtitles);
    }
    if let Some(health) = &after.health {
        gaps.check("health", health, &carried.health);
    }
    if let Some(palette) = after.palette {
        gaps.check("palette", &filled_palette(palette), &carried.palette);
    }
    if let Some(sprites) = &after.sprites {
        gaps.check("sprites", sprites, &carried.sprites);
    }
    let places = &station.places.places;
    if let Some(place_count) = after.effect_places {
        gaps.check("effect places", &place_count, &places.len());
    }
    if let Some(active_count) = after.active_effects {
        let running = places
            .iter()
            .filter(|place| matches!(place, Place::Running(_)))
            .count();
        gaps.check("active effects", &active_count, &running);
    }
}

fn check_scene(gaps: &mut Mismatches, after: &EntryAfter, scene: &ExplosionState) {
    if let Some(stage) = &after.stage {
        gaps.check("stage", stage, &stage_name(scene.stage));
    }
    if let Some(dark) = after.dark {
        gaps.check("dark", &Some(dark), &dark_of(scene.stage));
    }
    if let Some(level) = after.level {
        gaps.check("level", &light_of(level), &scene.light);
    }
}

fn check_admission(
    gaps: &mut Mismatches,
    vector: &EntryVector,
    run: &EntryRun,
    explosion: &Explosion<'_>,
) {
    if let Some(admission) = &vector.after.admission {
        check_admitted(gaps, vector, admission);
        match &run.station {
            None => gaps.check("outcome", &Admission::Accepted, &Admission::Refused),
            Some(station) => check_admission_step(gaps, station, run.finished, explosion),
        }
    }
}

fn check_admitted(gaps: &mut Mismatches, vector: &EntryVector, admission: &AdmissionRow) {
    assert_eq!(
        Vec::from_iter(&vector.takes),
        [&Take::Admit],
        "{}: an admission is read before any cut",
        vector.id
    );
    no_rows(gaps, "admission events", &admission.events);
    no_rows(
        gaps,
        "admission colour requests",
        &admission.colour_requests,
    );
    no_rows(gaps, "admission pages", &admission.pages);
    gaps.check("admission picture", &"none", &admission.picture.as_str());
}

fn check_admission_step(
    gaps: &mut Mismatches,
    station: &StationState<CarriedHealth, Vec<u16>>,
    mut finished: FinishedPasses,
    explosion: &Explosion<'_>,
) {
    let mut updated_station = station.clone();
    let report = explosion
        .step(
            &mut updated_station,
            &mut finished,
            FrameAdvance::Unfinished,
        )
        .unwrap();
    gaps.check("admission draws", &0, &report.draws.len());
}

fn check_publication(gaps: &mut Mismatches, after: &EntryAfter, run: &EntryRun) {
    if let Some(rows) = &after.events {
        no_rows(gaps, "event rows", rows);
        gaps.check("events", &Vec::new(), &run.events);
    }
    if let Some(picture) = &after.picture {
        assert_eq!(picture, "none", "the entry vectors publish no picture");
        gaps.check(
            "published picture",
            &None,
            &run.pictures.iter().position(Option::is_some),
        );
    }
}

fn check_refusal(gaps: &mut Mismatches, after: &EntryAfter, run: &EntryRun) {
    gaps.check(
        "outcome",
        &after.outcome.unwrap_or(Admission::Accepted),
        &match run.refusal {
            Some(_) => Admission::Refused,
            None => Admission::Accepted,
        },
    );
    if let (Some(incoming), Some(refusal)) = (&after.incoming, &run.refusal) {
        gaps.check("incoming hand-on", &incoming.hand_on(), &refusal.hand_on);
        gaps.check("incoming places", &incoming.capacity(), &refusal.places);
        gaps.check("refused station", &None, &run.station);
    }
}

fn check_reads(
    gaps: &mut Mismatches,
    after: &EntryAfter,
    reads: &[StationObservation<CarriedHealth, Vec<u16>>],
) {
    if let Some(observation) = &after.observation {
        let expected = Vec::from([expected_observation(observation, after.flight.as_ref())]);
        gaps.check("observation", &expected, &reads.to_vec());
    }
    if let Some(rows) = &after.reads {
        let expected: Vec<StationObservation<CarriedHealth, Vec<u16>>> = rows
            .iter()
            .map(|row| expected_observation(&row.observation, row.flight.as_ref()))
            .collect();
        gaps.check("reads", &expected, &reads.to_vec());
    }
}

fn check_each_stage(
    gaps: &mut Mismatches,
    vector: &EntryVector,
    explosion: &Explosion<'_>,
    stages: &[String],
) {
    let before = vector.before.as_ref().expect("stages are a before field");
    let reads: Vec<StationObservation<CarriedHealth, Vec<u16>>> = stages
        .iter()
        .flat_map(|stage| run_entry(vector, explosion, Some(observed_station(before, stage))).reads)
        .collect();
    let expected: Vec<StationObservation<CarriedHealth, Vec<u16>>> = vector
        .after
        .observations
        .iter()
        .flatten()
        .map(|observation| expected_observation(observation, None))
        .collect();
    gaps.check("observations", &expected, &reads);
}

fn check_entry_vector(gaps: &mut Mismatches, vector: &EntryVector, explosion: &Explosion<'_>) {
    let before = vector.before.as_ref();
    match before.and_then(|initial| initial.stages.as_ref()) {
        Some(stages) => check_each_stage(gaps, vector, explosion, stages),
        None => check_one_run(gaps, vector, explosion),
    }
}

fn staged_station(initial: &ObservedBefore) -> StationState<CarriedHealth, Vec<u16>> {
    observed_station(initial, initial.stage.as_deref().expect("a before stage"))
}

fn check_one_run(gaps: &mut Mismatches, vector: &EntryVector, explosion: &Explosion<'_>) {
    let before = vector.before.as_ref();
    let station = before.map(staged_station);
    let run = run_entry(vector, explosion, station);
    let after = &vector.after;
    if let Some(current) = &run.station {
        check_carries(gaps, after, current, run.finished);
        check_scene(gaps, after, &current.scene);
    }
    check_admission(gaps, vector, &run, explosion);
    check_publication(gaps, after, &run);
    check_refusal(gaps, after, &run);
    check_reads(gaps, after, &run.reads);
}

#[test]
fn every_entry_vector_passes() {
    let vectors = entry_vectors();
    let scene = shipped_scene(None);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let _ = vector_file::check_cases(
        vectors
            .iter()
            .map(|vector| checked_entry(vector, &explosion)),
    )
    .expect("every vector case passes");
}

fn checked_entry(vector: &EntryVector, explosion: &Explosion<'_>) -> Result<(), String> {
    let origin = match vector.source.as_str() {
        "constructed" => Some(""),
        other => other.strip_prefix("recorded: "),
    };
    assert_ne!(
        origin, None,
        "{}: unknown source {}",
        vector.id, vector.source
    );
    let mut gaps = Mismatches::default();
    check_entry_vector(&mut gaps, vector, explosion);
    vector_file::case_result(&vector.id, &gaps.found)
}

#[test]
fn a_fresh_or_restored_empty_station_needs_no_tracks_to_validate_or_observe() {
    let station = stand_in_station(ExplosionState::begun());
    let finished = FinishedPasses(700);
    assert_eq!(station.validate_bursts(None), Ok(()));
    assert_eq!(
        station.observe(finished, None),
        Ok(StationObservation::Stage(
            scenes::explosion::StationStage::Dark
        ))
    );

    let saved = restored(&stand_in_station(ExplosionState {
        stage: ExplosionStage::Complete,
        ..ExplosionState::begun()
    }));
    assert_eq!(saved.validate_bursts(None), Ok(()));
    let expected = CarriedRow {
        finished: finished.completed(),
        ..STAND_IN_CARRIES
    };
    assert_eq!(
        saved.observe(finished, None),
        Ok(StationObservation::HandOnPending(expected.flight()))
    );
}

#[test]
fn the_entry_vector_file_holds_13_vectors() {
    assert_eq!(entry_vectors().len(), 13);
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BurstRestoreVector {
    Cursors(CursorVector),
    Duplicates(DuplicateVector),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CursorVector {
    id: String,
    source: String,
    entries: Vec<String>,
    cases: vector_file::NonEmpty<RestoredCut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DuplicateVector {
    id: String,
    source: String,
    entries: Vec<String>,
    advance: vector_file::NonEmpty<RestoredCutEnd>,
    age: Option<u32>,
    bursts: Vec<RestoredBurst>,
    refusal: RefusedBurst,
    state_retained: Retention,
    completed_retained: Retention,
    display_retained: Retention,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoredCut {
    advance: RestoredCutEnd,
    id: BurstId,
    at: [i16; 2],
    cursor: program::Cursor,
    refusal: Option<BurstRefusalReason>,
    picture: Option<String>,
    described_burst: Option<Vec<DescribedBurst>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoredBurst {
    id: BurstId,
    at: [i16; 2],
    cursor: program::Cursor,
}

fn restored_burst(id: BurstId, cursor: program::Cursor, [x, y]: [i16; 2]) -> Burst {
    Burst {
        id,
        cursor,
        position: point(f64::from(x), f64::from(y)),
    }
}

#[derive(Clone, Copy, Deserialize)]
enum BurstRefusalReason {
    InvalidBurstCursor,
    DuplicateBurstId,
}

impl BurstRefusalReason {
    const fn at(self, id: BurstId) -> ExplosionRefusal {
        match self {
            Self::InvalidBurstCursor => ExplosionRefusal::InvalidBurstCursor(id),
            Self::DuplicateBurstId => ExplosionRefusal::DuplicateBurstId(id),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusedBurst {
    id: BurstId,
    reason: BurstRefusalReason,
}

fn restore_station(age: u32, bursts: Vec<Burst>) -> StationState<CarriedHealth, Vec<u16>> {
    restore_station_at(ExplosionStage::Dimming, age, bursts)
}

fn waiting_station(bursts: Vec<Burst>) -> StationState<CarriedHealth, Vec<u16>> {
    restore_station_at(ExplosionStage::WaitingForMusic, 700, bursts)
}

fn restore_station_at(
    stage: ExplosionStage,
    age: u32,
    bursts: Vec<Burst>,
) -> StationState<CarriedHealth, Vec<u16>> {
    restored(&stand_in_station(ExplosionState {
        stage,
        light: ScreenLight::FULL,
        age: PictureAge(age),
        bursts,
        ..ExplosionState::begun()
    }))
}

#[derive(Clone, Copy, Deserialize)]
#[serde(transparent)]
struct RestoredCutEnd(CutEnd);

impl RestoredCutEnd {
    const fn advance(self, music: &MusicReply) -> FrameAdvance<'_> {
        match self.0 {
            CutEnd::Unfinished => FrameAdvance::Unfinished,
            CutEnd::Finished => finished_cut(music),
        }
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum Retention {
    Retained,
    Changed,
}

impl Retention {
    fn comparing<T: PartialEq>(before: &T, after: &T) -> Self {
        if before == after {
            Self::Retained
        } else {
            Self::Changed
        }
    }
}

fn check_restored_cursors(vector: &CursorVector, explosion: &Explosion<'_>) {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    assert_eq!(vector.source, "constructed", "{}", vector.id);
    for case in &vector.cases {
        check_restored_cut(case, explosion, &vector.id);
    }
}

fn check_restored_cut(case: &RestoredCut, explosion: &Explosion<'_>, id: &str) {
    let music = music_reply(MusicWaiting::Pending);
    let burst = restored_burst(case.id, case.cursor, case.at);
    let mut station = restore_station(700, ::std::vec::Vec::from([burst]));
    let before = station.clone();
    let before_finished = FinishedPasses(300);
    let mut finished = before_finished;
    let result = explosion.step(&mut station, &mut finished, case.advance.advance(&music));
    assert_eq!(station, before);
    assert_eq!(finished, before_finished);
    let run = RestoredRun {
        station,
        finished,
        result,
        burst,
        vector: id.to_owned(),
    };
    match case.refusal {
        Some(reason) => run.check_refused(case, explosion, reason),
        None => run.check_admitted(case, explosion),
    }
}

struct RestoredRun {
    station: StationState<CarriedHealth, Vec<u16>>,
    finished: FinishedPasses,
    result: Result<ExplosionReport, ExplosionRefusal>,
    burst: Burst,
    vector: String,
}

impl RestoredRun {
    fn check_refused(
        &self,
        case: &RestoredCut,
        explosion: &Explosion<'_>,
        reason: BurstRefusalReason,
    ) {
        let Self {
            station,
            result,
            burst,
            vector: id,
            ..
        } = self;
        let expected = reason.at(burst.id);
        assert_eq!(result, &Err(expected), "{id} {:?}", case.id);
        assert_eq!(
            explosion.scene.held_draws(&station.scene),
            Err(expected),
            "{id} {:?}",
            case.id
        );
        assert_eq!(
            station.validate_bursts(Some(&explosion.scene.tracks)),
            Err(expected)
        );
        assert_eq!(
            station.observe(self.finished, Some(&explosion.scene.tracks)),
            Err(expected)
        );
    }

    fn check_admitted(self, case: &RestoredCut, explosion: &Explosion<'_>) {
        let Self {
            station,
            result,
            burst,
            ..
        } = self;
        assert_eq!(
            station.validate_bursts(Some(&explosion.scene.tracks)),
            Ok(())
        );
        assert_eq!(
            station.validate_bursts(None),
            Err(ExplosionRefusal::InvalidBurstCursor(burst.id))
        );
        let report = result.expect("the restored sample is admitted");
        assert_eq!(
            explosion.scene.held_draws(&station.scene).unwrap(),
            report.draws
        );
        let actual = match &report.picture {
            Some(_) => "draws",
            None => "none",
        };
        assert_eq!(case.picture.as_deref(), Some(actual));
        assert_eq!(
            described_bursts(&report.draws),
            case.described_burst.as_deref().unwrap_or_default()
        );
    }
}

fn previous_display(
    explosion: &Explosion<'_>,
    music: &MusicReply,
    finished: &mut FinishedPasses,
) -> PublishedPicture {
    let mut previous = restore_station(700, Vec::new());
    let previous_report = explosion
        .step(&mut previous, finished, finished_cut(music))
        .unwrap();
    previous_report
        .picture
        .expect("the previous finished cut publishes")
}

fn duplicate_station(vector: &DuplicateVector) -> StationState<CarriedHealth, Vec<u16>> {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    restore_station(
        vector.age.unwrap_or(700),
        vector
            .bursts
            .iter()
            .map(|burst| restored_burst(burst.id, burst.cursor, burst.at))
            .collect(),
    )
}

fn check_duplicate_refused(
    explosion: &Explosion<'_>,
    before: &StationState<CarriedHealth, Vec<u16>>,
    before_finished: FinishedPasses,
    expected: ExplosionRefusal,
) {
    assert_eq!(
        before.validate_bursts(Some(&explosion.scene.tracks)),
        Err(expected)
    );
    assert_eq!(explosion.scene.held_draws(&before.scene), Err(expected));
    assert_eq!(
        before.observe(before_finished, Some(&explosion.scene.tracks)),
        Err(expected)
    );
}

fn check_duplicate(vector: &DuplicateVector, explosion: &Explosion<'_>) {
    assert_eq!(vector.source, "constructed", "{}", vector.id);
    let music = music_reply(MusicWaiting::Pending);
    let mut before_finished = FinishedPasses(300);
    let previously_displayed = previous_display(explosion, &music, &mut before_finished);
    let before = duplicate_station(vector);
    let id = vector.refusal.id;
    let expected = vector.refusal.reason.at(id);
    if before
        .scene
        .bursts
        .iter()
        .filter(|burst| burst.id == id)
        .count()
        > 1
    {
        check_duplicate_refused(explosion, &before, before_finished, expected);
    }
    let start = DuplicateStart {
        station: before,
        finished: before_finished,
        displayed: previously_displayed,
    };
    for &advance in &vector.advance {
        check_duplicate_advance(vector, explosion, &start, advance.advance(&music));
    }
}

struct DuplicateStart {
    station: StationState<CarriedHealth, Vec<u16>>,
    finished: FinishedPasses,
    displayed: PublishedPicture,
}

fn check_duplicate_advance(
    vector: &DuplicateVector,
    explosion: &Explosion<'_>,
    start: &DuplicateStart,
    advance: FrameAdvance<'_>,
) {
    let expected = vector.refusal.reason.at(vector.refusal.id);
    let mut station = start.station.clone();
    let mut finished = start.finished;
    let result = explosion.step(&mut station, &mut finished, advance);
    let previously_displayed = &start.displayed;
    let display = result
        .as_ref()
        .ok()
        .and_then(|report| report.picture.as_ref())
        .unwrap_or(previously_displayed);
    assert_eq!(
        vector.state_retained,
        Retention::comparing(&start.station, &station),
        "{}",
        vector.id
    );
    assert_eq!(
        vector.completed_retained,
        Retention::comparing(&start.finished, &finished),
        "{}",
        vector.id
    );
    assert_eq!(
        vector.display_retained,
        Retention::comparing(previously_displayed, display),
        "{}",
        vector.id
    );
    assert_eq!(result, Err(expected), "{}", vector.id);
}

#[test]
fn every_restored_burst_vector_passes() {
    let scene = shipped_scene(None);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let vectors = vector_file().burst_restore;
    assert_eq!(vectors.len(), 3);
    for vector in &vectors {
        match vector {
            BurstRestoreVector::Cursors(cursors) => check_restored_cursors(cursors, &explosion),
            BurstRestoreVector::Duplicates(duplicates) => check_duplicate(duplicates, &explosion),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SavedBurstTrack {
    program: program::Program<clip::Clip<BurstShow>>,
    palette: PictureColours,
}

fn burst_repeat(from: usize, times: u16) -> program::Step<clip::Clip<BurstShow>> {
    program::Step::Repeat {
        from: program::StepIndex(from),
        times: program::Times::new(times).unwrap(),
    }
}

struct MalformedBurst {
    case: String,
    program: program::Program<clip::Clip<BurstShow>>,
    fault: SceneDataError,
}

fn blank_show() -> program::Step<clip::Clip<BurstShow>> {
    clip::show(BurstShow::Blank, program::Frames::ONE)
}

fn first_repeat() -> program::Step<clip::Clip<BurstShow>> {
    burst_repeat(0, 2)
}

fn malformed(
    fault: SceneDataError,
    case: &str,
    rows: Vec<program::Step<clip::Clip<BurstShow>>>,
) -> MalformedBurst {
    MalformedBurst {
        case: case.to_owned(),
        program: program::Program(rows),
        fault,
    }
}

fn unshaped_bursts() -> [MalformedBurst; 5] {
    use program::Step;

    let unshaped = |case, rows| malformed(SceneDataError::BurstTrackShape, case, rows);
    [
        unshaped("no rows", Vec::new()),
        unshaped("no end", Vec::from([blank_show()])),
        unshaped(
            "rows after end",
            Vec::from([blank_show(), Step::End, blank_show()]),
        ),
        unshaped(
            "repeat without an end",
            Vec::from([blank_show(), first_repeat()]),
        ),
        unshaped(
            "repeat from another show",
            Vec::from([blank_show(), blank_show(), burst_repeat(1, 2), Step::End]),
        ),
    ]
}

fn untimed_bursts() -> [MalformedBurst; 6] {
    use program::Step;

    let untimed = |case, rows| malformed(SceneDataError::BurstTrackShows, case, rows);
    [
        untimed("no shows", Vec::from([Step::End])),
        untimed("empty repeat", Vec::from([first_repeat(), Step::End])),
        untimed(
            "second end",
            Vec::from([blank_show(), Step::End, Step::End]),
        ),
        untimed(
            "jump",
            Vec::from([blank_show(), Step::Goto(program::StepIndex(0)), Step::End]),
        ),
        untimed(
            "interior repeat",
            Vec::from([blank_show(), first_repeat(), blank_show(), Step::End]),
        ),
        untimed(
            "second repeat",
            Vec::from([blank_show(), first_repeat(), first_repeat(), Step::End]),
        ),
    ]
}

#[test]
fn burst_track_rejects_malformed_construction_and_readback() {
    for burst in unshaped_bursts().into_iter().chain(untimed_bursts()) {
        assert_burst_refused(burst);
    }
}

fn assert_burst_refused(burst: MalformedBurst) {
    let MalformedBurst {
        case,
        program,
        fault,
    } = burst;
    let expected =
        "a burst track must have timed shows, an optional repeat from the first show, and an end";
    assert_eq!(
        BurstTrack::new(program.clone(), colours("Bursts")),
        Err(fault),
        "{case}"
    );
    assert_eq!(fault.to_string(), expected, "{case}");
    let encoded = toml::to_string(&SavedBurstTrack {
        program,
        palette: colours("Bursts"),
    })
    .unwrap();
    let refusal = toml::from_str::<BurstTrack>(&encoded).expect_err(&case);
    assert_eq!(refusal.message(), expected, "{case}: {refusal}");
}

#[test]
fn burst_track_preserves_valid_authored_content_on_readback() {
    let show = || clip::show(BurstShow::Blank, program::Frames::ONE);
    for rows in [
        Vec::from([show(), program::Step::End]),
        Vec::from([show(), burst_repeat(0, 1), program::Step::End]),
        Vec::from([
            clip::show(
                BurstShow::Drawing(sprite("picture")),
                program::Frames::of::<2>(),
            ),
            show(),
            burst_repeat(0, 2),
            program::Step::End,
        ]),
    ] {
        let program = program::Program(rows);
        let track = BurstTrack::new(program.clone(), colours("Bursts")).unwrap();
        let encoded = toml::to_string(&track).unwrap();
        let content: SavedBurstTrack = toml::from_str(&encoded).unwrap();
        assert_eq!(content.program, program);
        assert_eq!(content.palette, track.palette);
        assert_eq!(toml::from_str::<BurstTrack>(&encoded).unwrap(), track);
    }
}

struct BurstReachability {
    group: BurstGroup,
    longest_delay: program::Frames,
    frames_per_pass: program::Frames,
    passes: u16,
}

impl BurstReachability {
    const fn reachable_frames(&self) -> u16 {
        self.longest_delay
            .get()
            .strict_add(self.frames_per_pass.get().strict_mul(self.passes))
    }
}

const BURST_REACHABILITY: [BurstReachability; 4] = [
    BurstReachability {
        group: BurstGroup::Final,
        longest_delay: program::Frames::ONE,
        frames_per_pass: program::Frames::of::<30>(),
        passes: 1,
    },
    BurstReachability {
        group: BurstGroup::First,
        longest_delay: program::Frames::of::<64>(),
        frames_per_pass: program::Frames::of::<18>(),
        passes: 1,
    },
    BurstReachability {
        group: BurstGroup::Middle,
        longest_delay: program::Frames::ONE,
        frames_per_pass: program::Frames::of::<34>(),
        passes: 6,
    },
    BurstReachability {
        group: BurstGroup::Last,
        longest_delay: program::Frames::of::<16>(),
        frames_per_pass: program::Frames::of::<28>(),
        passes: 7,
    },
];

#[test]
fn the_station_admits_every_reachable_burst_sample_through_the_last_pass() {
    let scene = shipped_scene(None);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let music = music_reply(MusicWaiting::Pending);
    for case in BURST_REACHABILITY {
        let group = case.group;
        let id = BurstId {
            group,
            occurrence: num::NonZeroU8::MIN,
        };
        let burst = Burst {
            id,
            cursor: program::Cursor {
                hold: case.longest_delay,
                ..clip::START
            },
            position: point(120.0, 100.0),
        };
        let mut station = waiting_station(::std::vec::Vec::from([burst]));
        let mut finished = FinishedPasses(300);
        for _ in 0..case.reachable_frames() {
            check_held_sample(&explosion, &mut station, &mut finished, id);
            assert_ne!(
                explosion
                    .step(&mut station, &mut finished, finished_cut(&music))
                    .unwrap()
                    .picture,
                None
            );
        }
        assert_eq!(
            station.scene.bursts.len(),
            0,
            "{group:?} after its final pass"
        );
    }
}

fn check_held_sample(
    explosion: &Explosion<'_>,
    station: &mut StationState<CarriedHealth, Vec<u16>>,
    finished: &mut FinishedPasses,
    id: BurstId,
) {
    assert_eq!(
        station.scene.bursts.len(),
        1,
        "expected one live {:?} burst",
        id.group
    );
    let [sample] = station.scene.bursts.as_array().expect("one live burst");
    let cursor = sample.cursor;
    let before = *finished;
    let tracks = &explosion.scene.tracks;
    assert_eq!(station.validate_bursts(Some(tracks)), Ok(()));
    let held = explosion
        .step(station, finished, FrameAdvance::Unfinished)
        .unwrap();
    let burst = station.scene.bursts.first().expect("a burst");
    assert_eq!(burst.cursor, cursor);
    assert_eq!(finished, &before);
    assert_eq!(held.picture, None, "held.picture must be None");
    let drawing = held
        .draws
        .iter()
        .find(|draw| draw.subject == DrawSubject::Burst(id));
    match tracks[id.group].program().showing(cursor) {
        Some(BurstShow::Drawing(expected)) => {
            assert_eq!(drawing.unwrap().drawing, expected.reference);
        }
        Some(BurstShow::Blank) | None => assert_eq!(drawing, None, "drawing must be None"),
    }
}

#[test]
fn the_station_refuses_counters_from_a_different_track() {
    let scene = shipped_scene(None);
    let last = &scene.tracks[BurstGroup::Last];
    for update in [30, 54] {
        let cursor = cursor_at_update(last, update);
        assert_eq!(cursor.counter, program::Times::new(6));
        let last_burst = Burst {
            id: BurstId {
                group: BurstGroup::Last,
                occurrence: num::NonZeroU8::MIN,
            },
            cursor,
            position: point(120.0, 100.0),
        };
        let station = restore_station(700, ::std::vec::Vec::from([last_burst]));
        assert_eq!(station.validate_bursts(Some(&scene.tracks)), Ok(()));
        for group in [BurstGroup::Middle, BurstGroup::Final] {
            check_foreign_counter(&scene, last_burst, group);
        }
    }
}

fn check_foreign_counter(scene: &ExplosionScene, last: Burst, group: BurstGroup) {
    let Burst { cursor, .. } = last;
    let burst = Burst {
        id: BurstId {
            group,
            occurrence: last.id.occurrence,
        },
        ..last
    };
    let reloaded_station = restore_station(700, ::std::vec::Vec::from([burst]));
    let without_counter = Burst {
        cursor: program::Cursor {
            counter: None,
            ..cursor
        },
        ..burst
    };
    assert_eq!(
        restore_station(700, Vec::from([without_counter])).validate_bursts(Some(&scene.tracks)),
        Ok(())
    );
    assert_eq!(
        reloaded_station.validate_bursts(Some(&scene.tracks)),
        Err(ExplosionRefusal::InvalidBurstCursor(burst.id))
    );
}
