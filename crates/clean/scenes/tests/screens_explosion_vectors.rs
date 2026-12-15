#![cfg(test)]

use core::fmt::Debug;
use core::num;
use std::collections::BTreeMap;

use enum_map::enum_map;
use render::budget;
use render::colour_effects::ColourEffectRef;
use render::light::{FadeCount, Level, ScreenLight};
use render::piece::PieceOffset;
use render::plane::{PlaneAngle, PlanePose, PlaneZoom, transform};
use render::sprite::SpriteFrame;
use render::sprite::{
    SpriteColourRow, SpriteFigure, SpritePicture, SpritePiece, SpritePriority, SpriteSize,
};
use scenes::clip;
use scenes::explosion::state::{
    ArtSet, AsteroidContent, AsteroidField, BackdropContent, BackdropFrame, Burst, BurstGroup,
    BurstId, BurstShow, BurstTrack, DarkFrames, DrawingReference, ExplosionScene, ExplosionStage,
    ExplosionState, MapDrawing, PictureAge, PictureColours, PlaneView, SkyContent, SpacePalette,
    SpriteDrawing, StationFlashStyle,
};
use scenes::explosion::{
    CutEnd, DrawSubject, FrameAdvance, MapRegion, PublishedPicture, Rules, SceneDraw, SceneEvent,
    backdrop_frame, draws, sprite_frame, step,
};
use serde::Deserialize;
use sound::{
    MusicChange, MusicDelay, MusicHeard, MusicPasses, MusicReply, MusicRequest, MusicSet,
    MusicTrack,
};
use std::borrow::Cow;
use types::{Fixed, Pair, program};

const SUBPIXELS_PER_PIXEL: f64 = 65_536.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    music_busy: Option<bool>,
    advance: Option<bool>,
    begin: Option<bool>,
    rules: Option<RulesRow>,
    scene: Option<SceneRow>,
    before: Snapshot,
    after: Snapshot,
    output: Output,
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
    pieces: Option<BTreeMap<String, Vec<(i16, i8)>>>,
    colours: Option<BTreeMap<String, String>>,
}

type DrawRow = (String, i32, i32, String);

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum PlaceRow {
    At(i32, i16),
    Word(String),
}

type BurstRow = (String, i16, f64, f64, u8);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    stage: Option<String>,
    pose: Option<(u8, u16, f64, f64)>,
    level: Option<u8>,
    fade: Option<u8>,
    age: Option<u32>,
    sky: Option<(f64, f64, u8)>,
    bursts: Option<Vec<BurstRow>>,
    view: Option<String>,
    hold: Option<u16>,
    dark: Option<u8>,
    draws: Option<Vec<DrawRow>>,
    pieces: Option<Vec<(String, Vec<PlaceRow>)>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    setup: Option<String>,
    palette: Option<String>,
    music: Option<Vec<(String, u16)>>,
    flash: Option<FlashRow>,
    map_writes: Option<Vec<(String, String)>>,
    begin_zebes: Option<bool>,
    effects: Option<Vec<Vec<String>>>,
    picture: Option<String>,
    refused: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlashRow {
    style: String,
    center: (f64, f64),
}

impl Vector {
    fn completion(&self) -> CutEnd {
        if self.advance.unwrap_or(true) {
            CutEnd::Finished
        } else {
            CutEnd::Unfinished
        }
    }
}

impl Vector {
    fn music(&self) -> MusicReply {
        music_reply(self.music_busy.unwrap_or(true))
    }
}

fn effect_ref(name: &str) -> ColourEffectRef {
    match name {
        "NavigationLight" => ColourEffectRef(0),
        "AmberBlink" => ColourEffectRef(1),
        other => panic!("no colour effect reference for {other}"),
    }
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-explosion").unwrap())
        .unwrap()
        .vector
}

fn subpixels(pixels: f64) -> Fixed {
    let scaled = pixels * SUBPIXELS_PER_PIXEL;
    let Ok(signed) = format!("{scaled}").parse::<i32>() else {
        panic!("{pixels} px is not a whole number of subpixels");
    };
    num::Wrapping(signed.cast_unsigned())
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

fn piece((column, row): (i16, i8)) -> SpritePiece {
    SpritePiece {
        offset: PieceOffset::new(column, row).expect("a column offset of -256 to 255"),
        size: SpriteSize::Small,
        picture: SpritePicture::FIRST,
        colour_row: SpriteColourRow::FIRST,
        priority: SpritePriority::BEHIND_ALL,
        flip: types::Flip::None,
    }
}

fn colours(name: &str) -> PictureColours {
    PictureColours {
        name: name.to_owned(),
        row: SpriteColourRow::FIRST,
    }
}

fn track(pictures: u8, frames: u16, blank: Option<u16>, passes: u16) -> BurstTrack {
    let drawings = (1..=pictures).map(|position| program::Step::Show {
        hold: program::Frames::new(frames).unwrap(),
        shows: BurstShow::Drawing(sprite(&position.to_string())),
    });
    let blanks = blank.map(|frames| program::Step::Show {
        hold: program::Frames::new(frames).unwrap(),
        shows: BurstShow::Blank,
    });
    let mut rows: Vec<_> = drawings.chain(blanks).collect();
    if passes > 1 {
        rows.push(program::Step::Repeat {
            from: program::StepIndex(0),
            times: program::Times::new(passes).unwrap(),
        });
    }
    rows.push(program::Step::End);
    BurstTrack {
        program: program::Program(rows),
        palette: colours("Bursts"),
    }
}

fn scene_for(row: Option<&SceneRow>) -> ExplosionScene {
    let mut scene = shipped_scene(row);
    for (name, pieces) in row.and_then(|r| r.pieces.as_ref()).into_iter().flatten() {
        sky_drawing(&mut scene, name).figure =
            SpriteFigure::new(pieces.iter().copied().map(piece).collect()).unwrap();
    }
    for (name, given) in row.and_then(|r| r.colours.as_ref()).into_iter().flatten() {
        *named_colours(&mut scene, name) = colours(given);
    }
    scene
}

fn sky_drawing<'scene>(scene: &'scene mut ExplosionScene, name: &str) -> &'scene mut SpriteDrawing {
    let sky = &mut scene.sky;
    match name {
        "large" => &mut sky.asteroids[AsteroidField::Large].drawing,
        "small" => &mut sky.asteroids[AsteroidField::Small].drawing,
        "backdrop-1" => &mut sky.backdrop.drawings[BackdropFrame::First],
        "backdrop-2" => &mut sky.backdrop.drawings[BackdropFrame::Second],
        other => panic!("no pieces for drawing {other}"),
    }
}

fn named_colours<'scene>(
    scene: &'scene mut ExplosionScene,
    name: &str,
) -> &'scene mut PictureColours {
    if name == "sky" {
        return &mut scene.sky.palette;
    }
    &mut scene.tracks[group_of(name)].palette
}

fn shipped_scene(row: Option<&SceneRow>) -> ExplosionScene {
    let pick = |chosen: Option<&String>, shipped: &str| {
        let Some(chosen) = chosen else {
            return shipped.to_owned();
        };
        chosen.clone()
    };
    ExplosionScene {
        art: ArtSet(pick(row.and_then(|r| r.art.as_ref()), "StationArt")),
        space_palette: SpacePalette(pick(row.and_then(|r| r.palette.as_ref()), "SpacePalette")),
        flash_style: StationFlashStyle(pick(
            row.and_then(|r| r.flash_style.as_ref()),
            "StationFlash",
        )),
        navigation_light: effect_ref(&pick(row.and_then(|r| r.light.as_ref()), "NavigationLight")),
        ship_front: MapDrawing(pick(row.and_then(|r| r.ship_front.as_ref()), "ShipFront")),
        empty_drawing: MapDrawing(pick(row.and_then(|r| r.empty_map.as_ref()), "Empty")),
        pivot: Pair { x: 52, y: 48 },
        sky: SkyContent {
            asteroids: enum_map! {
                AsteroidField::Large => AsteroidContent {
                    start: Pair { x: 80, y: 159 },
                    speed: subpixels(0.25),
                    drawing: sprite("LargeAsteroids"),
                },
                AsteroidField::Small => AsteroidContent {
                    start: Pair { x: 128, y: 96 },
                    speed: subpixels(0.03125),
                    drawing: sprite("SmallAsteroids"),
                },
            },
            backdrop: BackdropContent {
                place: Pair { x: 112, y: 87 },
                drawings: enum_map! {
                    BackdropFrame::First => sprite("PurpleFirst"),
                    BackdropFrame::Second => sprite("PurpleSecond"),
                },
            },
            palette: colours("Sky"),
        },
        tracks: enum_map! {
            BurstGroup::Final => track(6, 5, None, 1),
            BurstGroup::First => track(6, 3, None, 1),
            BurstGroup::Middle => track(6, 3, Some(16), 6),
            BurstGroup::Last => track(4, 5, Some(8), 7),
        },
    }
}

fn rules_for(row: Option<&RulesRow>) -> Rules {
    let Some(row) = row else {
        return Rules::SPACE_REFERENCE;
    };
    Rules {
        hold_frames: program::Frames::new(row.hold_frames).unwrap(),
    }
}

fn stage_of(name: &str, hold: Option<u16>, dark: Option<u8>) -> ExplosionStage {
    match name {
        "Pending" => ExplosionStage::Pending(
            DarkFrames::new(dark.unwrap_or(0)).expect("a dark wait of 0 to 9"),
        ),
        "WaitingForMusic" => ExplosionStage::WaitingForMusic,
        "Revealing" => ExplosionStage::Revealing,
        "Station" => ExplosionStage::Station,
        "Departing" => ExplosionStage::Departing,
        "Holding" => ExplosionStage::Holding(
            program::Frames::new(hold.unwrap_or(0)).expect("a hold of 1 or more"),
        ),
        "Dimming" => ExplosionStage::Dimming,
        "Complete" => ExplosionStage::Complete,
        other => panic!("unknown stage {other}"),
    }
}

fn stage_name(stage: ExplosionStage) -> &'static str {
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

fn fade_of(wait: u8) -> FadeCount {
    match wait {
        0 => FadeCount::ZERO,
        1 => FadeCount::ONE,
        other => panic!("a fade wait of {other}"),
    }
}

fn view_of(name: &str) -> PlaneView {
    match name {
        "Station" => PlaneView::Station,
        "Gunship" => PlaneView::Gunship,
        other => panic!("unknown view {other}"),
    }
}

fn pose_of((angle, zoom, x, y): (u8, u16, f64, f64)) -> PlanePose {
    PlanePose {
        angle: PlaneAngle(angle),
        zoom: PlaneZoom::new(zoom).expect("a zoom of 0 to 32,767"),
        scroll: point(x, y),
    }
}

fn group_of(name: &str) -> BurstGroup {
    match name {
        "final" => BurstGroup::Final,
        "first" => BurstGroup::First,
        "middle" => BurstGroup::Middle,
        "last" => BurstGroup::Last,
        other => panic!("unknown burst group {other}"),
    }
}

fn group_name(group: BurstGroup) -> &'static str {
    match group {
        BurstGroup::Final => "final",
        BurstGroup::First => "first",
        BurstGroup::Middle => "middle",
        BurstGroup::Last => "last",
    }
}

fn burst_id_of(name: &str) -> BurstId {
    let (group, occurrence) = name
        .split_once('-')
        .expect("a burst named group-occurrence");
    BurstId {
        group: group_of(group),
        occurrence: occurrence.parse().unwrap(),
    }
}

fn cursor_at_update(track: &BurstTrack, update: i16) -> program::Cursor {
    let mut cursor = program::Cursor {
        at: program::At::Before(program::StepIndex(0)),
        hold: program::Frames::ONE,
        counter: None,
    };
    if update < 0 {
        cursor.hold = program::Frames::new(update.unsigned_abs()).unwrap();
        return cursor;
    }
    for _ in 0..=update {
        cursor = clip::run(cursor, &track.program)
            .after
            .expect("the vector describes a live burst");
    }
    cursor
}

fn burst_of(row: &BurstRow, scene: &ExplosionScene) -> Burst {
    let id = burst_id_of(&row.0);
    Burst {
        id,
        cursor: cursor_at_update(&scene.tracks[id.group], row.1),
        position: point(row.2, row.3),
    }
}

fn start_of(vector: &Vector, scene: &ExplosionScene) -> ExplosionState {
    if vector.begin == Some(true) {
        return ExplosionState::begun();
    }
    state_of(&vector.before, scene)
}

fn state_of(snapshot: &Snapshot, scene: &ExplosionScene) -> ExplosionState {
    let mut state = ExplosionState::begun();
    state.stage = stage_of(
        snapshot.stage.as_deref().unwrap_or("Pending"),
        snapshot.hold,
        snapshot.dark,
    );
    state.light = light_of(snapshot.level.unwrap_or(0));
    state.fade = fade_of(snapshot.fade.unwrap_or(0));
    if let Some(pose) = snapshot.pose {
        state.pose = pose_of(pose);
    }
    if let Some(view) = &snapshot.view {
        state.view = view_of(view);
    }
    state.age = PictureAge(snapshot.age.unwrap_or(0));
    if let Some((large, small, _)) = snapshot.sky {
        state.asteroids = enum_map! {
            AsteroidField::Large => subpixels(large),
            AsteroidField::Small => subpixels(small),
        };
    }
    state.bursts = snapshot
        .bursts
        .iter()
        .flatten()
        .map(|row| burst_of(row, scene))
        .collect();
    state
}

type BurstReading = (Burst, usize);

fn sample_number(track: &BurstTrack, cursor: program::Cursor) -> usize {
    match track.program.showing(cursor) {
        Some(BurstShow::Drawing(drawing)) => drawing.reference.0.parse().unwrap(),
        Some(BurstShow::Blank) | None => 0,
    }
}

fn backdrop_number(frame: BackdropFrame) -> u8 {
    match frame {
        BackdropFrame::First => 0,
        BackdropFrame::Second => 1,
    }
}

fn picture_readings(
    state: &ExplosionState,
    scene: &ExplosionScene,
) -> ((Fixed, Fixed, u8), Vec<BurstReading>) {
    let bursts = state
        .bursts
        .iter()
        .map(|&burst| {
            let sample = sample_number(&scene.tracks[burst.id.group], burst.cursor);
            (burst, sample)
        })
        .collect();
    let sky = (
        state.asteroids[AsteroidField::Large],
        state.asteroids[AsteroidField::Small],
        backdrop_number(backdrop_frame(state.age)),
    );
    (sky, bursts)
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
) -> DrawingReference {
    let sky = &scene.sky;
    match subject {
        DrawSubject::LargeAsteroids => sky.asteroids[AsteroidField::Large]
            .drawing
            .reference
            .clone(),
        DrawSubject::SmallAsteroids => sky.asteroids[AsteroidField::Small]
            .drawing
            .reference
            .clone(),
        DrawSubject::Backdrop(frame) => sky.backdrop.drawings[frame].reference.clone(),
        DrawSubject::Burst(id) => {
            let burst = state.bursts.iter().find(|burst| burst.id == id).unwrap();
            let sample = sample_number(&scene.tracks[id.group], burst.cursor);
            DrawingReference(sample.to_string())
        }
    }
}

fn draw_row(draw: &SceneDraw) -> DrawRow {
    (
        subject_name(draw.subject),
        i32::from(draw.place.x),
        i32::from(draw.place.y),
        draw.colours.name.clone(),
    )
}

const PARKED: (u16, u8) = (384, 224);
const FIRST_ROW_ABOVE: u8 = 224;
const PLANE_ROWS: i16 = 256;

fn place_rows(request: usize, frame: &SpriteFrame) -> Vec<PlaceRow> {
    frame
        .pieces
        .iter()
        .filter(|piece| piece.request.0 == request)
        .map(|piece| {
            if (piece.column, piece.row) == PARKED {
                return PlaceRow::Word("hidden".to_owned());
            }
            let row = i16::from(piece.row);
            let row = if piece.row < FIRST_ROW_ABOVE {
                row
            } else {
                row.strict_sub(PLANE_ROWS)
            };
            PlaceRow::At(i32::from(piece.column), row)
        })
        .collect()
}

fn unshown(request: usize, frame: &SpriteFrame) -> usize {
    frame
        .unshown
        .iter()
        .filter(|unshown| unshown.request.0 == request)
        .map(|unshown| usize::from(unshown.count.0))
        .sum()
}

fn check_draws(
    gaps: &mut Vec<String>,
    vector: &Vector,
    state: &ExplosionState,
    scene: &ExplosionScene,
    draws: &[SceneDraw],
) {
    let id = vector.id.as_str();
    if let Some(rows) = &vector.after.draws {
        let actual: Vec<DrawRow> = draws.iter().map(draw_row).collect();
        check(gaps, id, "draws", rows, &actual);
    }
    let frame = sprite_frame(draws, budget::Rules::REFERENCE);
    if let Some(rows) = &vector.after.pieces {
        let actual: Vec<(String, Vec<PlaceRow>)> = draws
            .iter()
            .enumerate()
            .map(|(request, draw)| (subject_name(draw.subject), place_rows(request, &frame)))
            .filter(|(_, places)| !places.is_empty())
            .collect();
        check(gaps, id, "pieces", rows, &actual);
    }
    for (request, draw) in draws.iter().enumerate() {
        let expected = subject_drawing(draw.subject, state, scene);
        check(gaps, id, "draw drawing", &expected, &draw.drawing.reference);
        let counted = place_rows(request, &frame)
            .len()
            .strict_add(unshown(request, &frame));
        check(
            gaps,
            id,
            "draw budget",
            &draw.drawing.figure.pieces().len(),
            &counted,
        );
    }
}

fn expected_sky((large, small, frame): (f64, f64, u8)) -> (Fixed, Fixed, u8) {
    (subpixels(large), subpixels(small), frame)
}

fn expected_bursts(rows: &[BurstRow], scene: &ExplosionScene) -> Vec<BurstReading> {
    rows.iter()
        .map(|row| (burst_of(row, scene), usize::from(row.4)))
        .collect()
}

const USUAL_PASSES: u16 = 8;

fn music_reply(waiting: bool) -> MusicReply {
    MusicReply {
        waiting: sound::MusicWaiting::from(waiting),
        set: None,
        track: MusicHeard::Silence,
    }
}

fn music_request(change: &str, passes: u16) -> MusicRequest {
    MusicRequest {
        change: match change.split_once(':') {
            None if change == "silence" => MusicChange::Silence,
            Some(("track", name)) => {
                MusicChange::Track(MusicTrack::new(Cow::Owned(name.to_owned())))
            }
            Some(("set", name)) => MusicChange::Set(MusicSet::new(Cow::Owned(name.to_owned()))),
            _ => panic!("unknown music change {change}"),
        },
        delay: if passes == USUAL_PASSES {
            MusicDelay::Usual
        } else {
            MusicDelay::After(MusicPasses::new(passes).expect("a delay in range"))
        },
    }
}

fn map_region(name: &str) -> MapRegion {
    match name {
        "Upper" => MapRegion::Upper,
        "Lower" => MapRegion::Lower,
        other => panic!("unknown map region {other}"),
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
        .map(|(change, passes)| SceneEvent::RequestMusic(music_request(change, *passes)));
    let flash = output
        .flash
        .iter()
        .map(|flash| SceneEvent::StartStationFlash {
            style: StationFlashStyle(flash.style.clone()),
            center: point(flash.center.0, flash.center.1),
        });
    let map_writes =
        output
            .map_writes
            .iter()
            .flatten()
            .map(|(drawing, region)| SceneEvent::InstallMapDrawing {
                drawing: MapDrawing(drawing.clone()),
                region: map_region(region),
            });
    let effects = output.effects.iter().flatten().map(|request| {
        match request
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["stop"] => SceneEvent::StopColourEffects,
            ["start", effect] => SceneEvent::StartColourEffect(effect_ref(effect)),
            other => panic!("unknown colour effect request {other:?}"),
        }
    });
    let handoff = output
        .begin_zebes
        .filter(|begins| *begins)
        .map(|_| SceneEvent::BeginZebesFlight);
    setup
        .chain(palette)
        .chain(effects)
        .chain(music)
        .chain(flash)
        .chain(map_writes)
        .chain(handoff)
        .collect()
}

fn expected_picture<'scene>(
    vector: &Vector,
    state_draws: Vec<SceneDraw<'scene>>,
) -> PublishedPicture<'scene> {
    match vector.output.picture.as_deref() {
        Some("draws") => PublishedPicture::Draws {
            sprite_frame: sprite_frame(&state_draws, budget::Rules::REFERENCE),
            draws: state_draws,
        },
        Some("none") => PublishedPicture::None,
        other => panic!("{}: output picture {other:?}", vector.id),
    }
}

fn check<T: PartialEq + Debug>(
    gaps: &mut Vec<String>,
    id: &str,
    field: &str,
    expected: &T,
    actual: &T,
) {
    if expected != actual {
        gaps.push(format!(
            "{id} {field}: expected {expected:?}, got {actual:?}"
        ));
    }
}

fn check_before(
    gaps: &mut Vec<String>,
    vector: &Vector,
    state: &ExplosionState,
    scene: &ExplosionScene,
) {
    let (sky, bursts) = picture_readings(state, scene);
    if let Some(row) = vector.before.sky {
        check(gaps, &vector.id, "before sky", &expected_sky(row), &sky);
    }
    if let Some(rows) = &vector.before.bursts {
        check(
            gaps,
            &vector.id,
            "before bursts",
            &expected_bursts(rows, scene),
            &bursts,
        );
    }
}

fn check_after(
    gaps: &mut Vec<String>,
    vector: &Vector,
    state: &ExplosionState,
    scene: &ExplosionScene,
) {
    let after = &vector.after;
    let id = vector.id.as_str();
    if let Some(stage) = &after.stage {
        check(gaps, id, "stage", &stage.as_str(), &stage_name(state.stage));
    }
    if let Some(dark) = after.dark {
        check(gaps, id, "dark", &Some(dark), &dark_of(state.stage));
    }
    if let Some(pose) = after.pose {
        check(gaps, id, "pose", &pose_of(pose), &state.pose);
    }
    if let Some(level) = after.level {
        check(gaps, id, "level", &light_of(level), &state.light);
    }
    if let Some(fade) = after.fade {
        check(gaps, id, "fade", &fade_of(fade), &state.fade);
    }
    if let Some(age) = after.age {
        check(gaps, id, "age", &PictureAge(age), &state.age);
    }
    if let Some(view) = &after.view {
        check(gaps, id, "view", &view_of(view), &state.view);
    }
    if let Some(hold) = after.hold {
        check(gaps, id, "hold", &hold, &hold_of(state.stage));
    }
    let (sky, bursts) = picture_readings(state, scene);
    if let Some(row) = after.sky {
        check(gaps, id, "sky", &expected_sky(row), &sky);
    }
    if let Some(rows) = &after.bursts {
        check(gaps, id, "bursts", &expected_bursts(rows, scene), &bursts);
    }
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    let mut gaps = Vec::new();
    for vector in &vectors {
        assert!(
            ["recorded", "constructed"].contains(&vector.source.as_str()),
            "{}: unknown source {}",
            vector.id,
            vector.source
        );
        let scene = scene_for(vector.scene.as_ref());
        let rules = rules_for(vector.rules.as_ref());
        let mut state = start_of(vector, &scene);
        let before = state.clone();
        check_before(&mut gaps, vector, &state, &scene);
        let music = vector.music();
        let advance =
            FrameAdvance::from_cut(vector.completion(), &music, rules, budget::Rules::REFERENCE);
        let result = step(&mut state, &scene, advance);
        check_after(&mut gaps, vector, &state, &scene);
        let refused = vector.output.refused.unwrap_or(false);
        check(&mut gaps, &vector.id, "refused", &refused, &result.is_err());
        let events = if let Ok(report) = result {
            let state_draws = draws(&state, &scene).unwrap();
            check_draws(&mut gaps, vector, &state, &scene, &state_draws);
            let expected = expected_picture(vector, state_draws);
            check(&mut gaps, &vector.id, "picture", &expected, &report.picture);
            let expected_plane = match expected {
                PublishedPicture::Draws { .. } => Some(transform(state.pose)),
                PublishedPicture::None => None,
            };
            check(
                &mut gaps,
                &vector.id,
                "plane",
                &expected_plane,
                &report.plane,
            );
            report.events
        } else {
            check(&mut gaps, &vector.id, "refused state", &before, &state);
            check(
                &mut gaps,
                &vector.id,
                "refused picture",
                &None,
                &vector.output.picture,
            );
            Vec::new()
        };
        check(
            &mut gaps,
            &vector.id,
            "output",
            &expected_events(&vector.output),
            &events,
        );
    }
    assert!(
        gaps.is_empty(),
        "{} mismatches over {} vectors:\n{}",
        gaps.len(),
        vectors.len(),
        gaps.join("\n")
    );
}

#[test]
fn imported_asteroid_motion_wraps_a_negative_fraction_after_addition() {
    let mut scene = shipped_scene(None);
    scene.sky.asteroids[AsteroidField::Large].speed = subpixels(-0.25);
    let mut state = ExplosionState::begun();
    state.stage = ExplosionStage::WaitingForMusic;
    state.asteroids[AsteroidField::Large] = subpixels(0.125);

    let music = music_reply(true);
    let advance = FrameAdvance::Finished {
        music: &music,
        rules: Rules::SPACE_REFERENCE,
        sprite_budget: budget::Rules::REFERENCE,
    };
    let report = step(&mut state, &scene, advance).unwrap();

    assert_eq!(state.asteroids[AsteroidField::Large], subpixels(511.875));
    let PublishedPicture::Draws { draws, .. } = report.picture else {
        panic!("the sky should publish on a finished music wait");
    };
    assert_eq!(draws.first().unwrap().place.x, 511);
}

#[test]
fn an_imported_blank_holds_while_drifting_then_jumps_to_end() {
    let mut scene = shipped_scene(None);
    scene.pivot = Pair { x: 30, y: 60 };
    let blank_hold = program::Frames::new(2).unwrap();
    scene.tracks[BurstGroup::First].program = program::Program(Vec::from([
        program::Step::Show {
            hold: blank_hold,
            shows: BurstShow::Blank,
        },
        program::Step::Goto(program::StepIndex(3)),
        program::Step::Show {
            hold: program::Frames::ONE,
            shows: BurstShow::Drawing(sprite("skipped")),
        },
        program::Step::End,
    ]));
    let mut state = ExplosionState::begun();
    state.stage = ExplosionStage::Station;
    state.age = PictureAge(128);
    let advance = |state: &mut ExplosionState| {
        let music = music_reply(true);
        let advance = FrameAdvance::Finished {
            music: &music,
            rules: Rules::SPACE_REFERENCE,
            sprite_budget: budget::Rules::REFERENCE,
        };
        let report = step(state, &scene, advance).unwrap();
        let PublishedPicture::Draws { draws, .. } = report.picture else {
            panic!("the sky should publish even when the burst is blank");
        };
        assert!(
            !draws
                .iter()
                .any(|draw| matches!(draw.subject, DrawSubject::Burst(_)))
        );
    };

    advance(&mut state);
    let burst = state.bursts[0];
    assert_eq!(
        burst.cursor,
        program::Cursor {
            at: program::At::On(program::StepIndex(0)),
            hold: blank_hold,
            counter: None,
        }
    );
    assert_eq!(burst.position, point(47.25, 43.9375));

    advance(&mut state);
    assert_eq!(state.bursts[0].position, point(47.5, 43.875));
    assert_eq!(state.bursts[0].cursor.hold, program::Frames::ONE);

    advance(&mut state);
    assert!(!state.bursts.iter().any(|live| live.id == burst.id));
}

#[test]
fn the_vector_file_holds_53_vectors() {
    assert_eq!(vectors().len(), 53);
}
