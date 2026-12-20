#![cfg(test)]

use core::fmt::Debug;
use core::num;
use std::collections::BTreeMap;

use enum_map::enum_map;
use render::budget;
use render::colour_effects::{ColourEffectRef, ColourEffectsState, Place, RunningEffect};
use render::light::{FadeCount, Level, ScreenLight};
use render::piece::PieceOffset;
use render::plane::{PlaneAngle, PlanePose, PlaneZoom, transform};
use render::sprite::SpriteFrame;
use render::sprite::{
    SpriteColourRow, SpriteDecodedPlace, SpriteFigure, SpriteLook, SpritePicture, SpritePiece,
    SpritePriority, SpriteRequestOutcome, SpriteSize,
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
    FrameAdvance, HandOn, MapRegion, PublishedPicture, Rules, SceneDrawDescription, SceneEvent,
    StationObservation, StationState, backdrop_frame,
};
use scenes::zebes::HandOn as ZebesHandOn;
use scenes::zebes::content::SubtitleChoice;
use serde::{Deserialize, Deserializer, Serialize};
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
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(default, deserialize_with = "waiting")]
    music_busy: Option<MusicWaiting>,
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
    music: Option<Vec<MusicRequest>>,
    flash: Option<FlashRow>,
    map_writes: Option<Vec<(String, String)>>,
    begin_zebes: Option<bool>,
    effects: Option<Vec<Vec<String>>>,
    picture: Option<String>,
    refused: Option<bool>,
    described: Option<Vec<DrawRow>>,
    described_burst: Option<Vec<DescribedBurst>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlashRow {
    style: String,
    center: (f64, f64),
}

impl Vector {
    fn advance<'a>(&self, music: &'a MusicReply) -> FrameAdvance<'a> {
        if self.advance.unwrap_or(true) {
            finished_cut(music)
        } else {
            FrameAdvance::Unfinished
        }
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
        music_reply(self.music_busy.unwrap_or(MusicWaiting::Pending))
    }
}

fn effect_ref(name: &str) -> ColourEffectRef {
    match name {
        "NavigationLight" => ColourEffectRef(0),
        "AmberBlink" => ColourEffectRef(1),
        other => panic!("no colour effect reference for {other}"),
    }
}

fn vector_file() -> VectorFile {
    toml::from_str(&vector_file::read("screens-explosion").unwrap()).unwrap()
}

fn vectors() -> Vec<Vector> {
    vector_file().vector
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
        look: SpriteLook {
            size: SpriteSize::Small,
            picture: SpritePicture::FIRST,
            colour_row: SpriteColourRow::FIRST,
            priority: SpritePriority::BEHIND_ALL,
            flip: types::Flip::None,
        },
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
    BurstTrack::new(program::Program(rows), colours("Bursts")).unwrap()
}

fn scene_for(row: Option<&SceneRow>) -> ExplosionScene {
    let mut scene = shipped_scene(row);
    for (name, pieces) in row.and_then(|r| r.pieces.as_ref()).into_iter().flatten() {
        sky_drawing(&mut scene, name).figure =
            SpriteFigure::new(pieces.iter().copied().map(piece).collect(), Vec::new()).unwrap();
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
        cursor = clip::run(cursor, track.program())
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
    match track.program().showing(cursor) {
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
) -> (DrawingReference, usize) {
    let sky = &scene.sky;
    let drawing = match subject {
        DrawSubject::LargeAsteroids => &sky.asteroids[AsteroidField::Large].drawing,
        DrawSubject::SmallAsteroids => &sky.asteroids[AsteroidField::Small].drawing,
        DrawSubject::Backdrop(frame) => &sky.backdrop.drawings[frame],
        DrawSubject::Burst(id) => {
            let burst = state.bursts.iter().find(|burst| burst.id == id).unwrap();
            let Some(BurstShow::Drawing(drawing)) =
                scene.tracks[id.group].program().showing(burst.cursor)
            else {
                panic!("described burst must have a live drawing");
            };
            drawing
        }
    };
    (drawing.reference.clone(), drawing.figure.pieces().len())
}

fn draw_row(draw: &SceneDrawDescription) -> DrawRow {
    (
        subject_name(draw.subject),
        i32::from(draw.place.x),
        i32::from(draw.place.y),
        draw.colours.name.clone(),
    )
}

fn place_rows(request: usize, frame: &SpriteFrame) -> Vec<PlaceRow> {
    frame
        .writes
        .iter()
        .filter(|piece| piece.request.0 == request)
        .map(|piece| match piece.decoded {
            SpriteDecodedPlace::Point(point) => PlaceRow::At(i32::from(point.x), point.y),
            SpriteDecodedPlace::Parked => PlaceRow::Word("hidden".to_owned()),
            SpriteDecodedPlace::Sunk { .. } => panic!("explosion parks pieces"),
        })
        .collect()
}

fn unshown(request: usize, frame: &SpriteFrame) -> usize {
    let SpriteRequestOutcome::Admitted { capped, .. } = frame.outcomes[request] else {
        panic!("each explosion draw is admitted");
    };
    usize::from(capped.0)
}

fn check_draw_sources(
    gaps: &mut Mismatches<'_>,
    state: &ExplosionState,
    scene: &ExplosionScene,
    report: &ExplosionReport,
) {
    for (request, draw) in report.draws.iter().enumerate() {
        let (reference, count) = subject_drawing(draw.subject, state, scene);
        gaps.check("draw drawing", &reference, &draw.drawing);
        if let Some(picture) = &report.picture {
            let frame = &picture.sprite_frame;
            let counted = place_rows(request, frame)
                .len()
                .strict_add(unshown(request, frame));
            gaps.check("draw budget", &count, &counted);
        }
    }
}

fn check_draws(gaps: &mut Mismatches<'_>, vector: &Vector, report: &ExplosionReport) {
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
    let Some(picture) = &report.picture else {
        return;
    };
    let frame = &picture.sprite_frame;
    if let Some(rows) = &vector.after.pieces {
        let actual: Vec<(String, Vec<PlaceRow>)> = report
            .draws
            .iter()
            .enumerate()
            .map(|(request, draw)| (subject_name(draw.subject), place_rows(request, frame)))
            .filter(|(_, places)| !places.is_empty())
            .collect();
        gaps.check("pieces", rows, &actual);
    }
    gaps.check("draw outcomes", &report.draws.len(), &frame.outcomes.len());
    let fronts_first = frame
        .writes
        .iter()
        .is_sorted_by_key(|write| (write.request, write.piece));
    gaps.check("published write order", &true, &fronts_first);
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DescribedBurst {
    id: String,
    drawing: String,
    at: [i16; 2],
    colours: String,
}

fn described_bursts(draws: &[SceneDrawDescription]) -> Vec<DescribedBurst> {
    draws
        .iter()
        .filter_map(|draw| {
            let DrawSubject::Burst(_) = draw.subject else {
                return None;
            };
            Some(DescribedBurst {
                id: subject_name(draw.subject),
                drawing: draw.drawing.0.clone(),
                at: [draw.place.x, draw.place.y],
                colours: draw.colours.name.clone(),
            })
        })
        .collect()
}

fn expected_sky((large, small, frame): (f64, f64, u8)) -> (Fixed, Fixed, u8) {
    (subpixels(large), subpixels(small), frame)
}

fn expected_bursts(rows: &[BurstRow], scene: &ExplosionScene) -> Vec<BurstReading> {
    rows.iter()
        .map(|row| (burst_of(row, scene), usize::from(row.4)))
        .collect()
}

fn waiting<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<MusicWaiting>, D::Error> {
    bool::deserialize(deserializer).map(|waiting| Some(waiting.into()))
}

const fn music_reply(waiting: MusicWaiting) -> MusicReply {
    MusicReply {
        waiting,
        set: None,
        track: MusicHeard::Silence,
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
        .cloned()
        .map(SceneEvent::Music);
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

fn check_picture(
    gaps: &mut Mismatches<'_>,
    expected: Option<&str>,
    report: &ExplosionReport,
    state: &ExplosionState,
) {
    let Some(picture) = &report.picture else {
        gaps.check("picture", &expected, &Some("none"));
        return;
    };
    gaps.check("plane", &transform(state.pose), &picture.plane);
    gaps.check("picture", &expected, &Some("draws"));
}

struct Mismatches<'a> {
    id: &'a str,
    found: &'a mut Vec<String>,
}

impl Mismatches<'_> {
    fn check<T: PartialEq + Debug>(&mut self, field: &str, expected: &T, actual: &T) {
        if expected != actual {
            self.found.push(format!(
                "{} {field}: expected {expected:?}, got {actual:?}",
                self.id
            ));
        }
    }
}

fn check_before(
    gaps: &mut Mismatches<'_>,
    vector: &Vector,
    state: &ExplosionState,
    scene: &ExplosionScene,
) {
    let (sky, bursts) = picture_readings(state, scene);
    if let Some(row) = vector.before.sky {
        gaps.check("before sky", &expected_sky(row), &sky);
    }
    if let Some(rows) = &vector.before.bursts {
        gaps.check("before bursts", &expected_bursts(rows, scene), &bursts);
    }
}

fn check_after(
    gaps: &mut Mismatches<'_>,
    vector: &Vector,
    state: &ExplosionState,
    scene: &ExplosionScene,
) {
    let after = &vector.after;
    if let Some(stage) = &after.stage {
        gaps.check("stage", &stage.as_str(), &stage_name(state.stage));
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
        gaps.check("fade", &fade_of(fade), &state.fade);
    }
    if let Some(age) = after.age {
        gaps.check("age", &PictureAge(age), &state.age);
    }
    if let Some(view) = &after.view {
        gaps.check("view", &view_of(view), &state.view);
    }
    if let Some(hold) = after.hold {
        gaps.check("hold", &hold, &hold_of(state.stage));
    }
    let (sky, bursts) = picture_readings(state, scene);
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
    let mut found = Vec::new();
    for vector in &vectors {
        assert!(
            ["recorded", "constructed"].contains(&vector.source.as_str()),
            "{}: unknown source {}",
            vector.id,
            vector.source
        );
        let mut gaps = Mismatches {
            id: &vector.id,
            found: &mut found,
        };
        let scene = &scene_for(vector.scene.as_ref());
        let explosion = model(scene, rules_for(vector.rules.as_ref()));
        let mut station = stand_in_station(start_of(vector, scene));
        let before = station.clone();
        let mut finished = FinishedPasses::default();
        check_before(&mut gaps, vector, &station.scene, scene);
        let music = vector.music();
        let result = explosion.step(&mut station, &mut finished, vector.advance(&music));
        check_after(&mut gaps, vector, &station.scene, scene);
        let refused = vector.output.refused.unwrap_or(false);
        gaps.check("refused", &refused, &result.is_err());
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
                assert!(
                    matches!(refusal, ExplosionRefusal::OriginOutsideRows(_)),
                    "{}",
                    vector.id
                );
                gaps.check("refused state", &before, &station);
                gaps.check("refused picture", &None, &vector.output.picture);
                gaps.check(
                    "refused completed passes",
                    &FinishedPasses::default(),
                    &finished,
                );
                Vec::new()
            }
        };
        gaps.check("output", &expected_events(&vector.output), &events);
    }
    assert!(
        found.is_empty(),
        "{} mismatches over {} vectors:\n{}",
        found.len(),
        vectors.len(),
        found.join("\n")
    );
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
            events: vec![],
            picture: None,
        }
    );
    assert_eq!(station, before);
    assert_eq!(finished, FinishedPasses(300));
}

#[test]
fn held_draws_uses_the_scene_tracks_to_admit_the_cursor() {
    let scene = shipped_scene(None);
    let mut other_scene = scene.clone();
    other_scene.tracks[BurstGroup::First] = track(1, 1, None, 1);
    let burst = Burst {
        id: burst_id_of("first-1"),
        cursor: cursor_at_update(&scene.tracks[BurstGroup::First], 1),
        position: point(120.0, 100.0),
    };
    let station = restore_station(700, vec![burst]);

    assert!(
        scene
            .held_draws(&station.scene)
            .unwrap()
            .iter()
            .any(|draw| draw.subject == DrawSubject::Burst(burst.id))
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
        id: burst_id_of("first-1"),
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

    state.bursts.pop();
    state.bursts[0].cursor.at = program::At::Before(program::StepIndex(1));
    assert_eq!(
        scene.held_draws(&state),
        Err(ExplosionRefusal::InvalidBurstCursor(burst.id))
    );
}

#[test]
fn imported_asteroid_motion_wraps_a_negative_fraction_after_addition() {
    let mut scene = shipped_scene(None);
    scene.sky.asteroids[AsteroidField::Large].speed = subpixels(-0.25);
    let mut station = stand_in_station(ExplosionState::begun());
    station.scene.stage = ExplosionStage::WaitingForMusic;
    station.scene.asteroids[AsteroidField::Large] = subpixels(0.125);

    let music = music_reply(MusicWaiting::Pending);
    let advance = finished_cut(&music);
    let report = model(&scene, Rules::SPACE_REFERENCE)
        .step(&mut station, &mut FinishedPasses::default(), advance)
        .unwrap();

    assert_eq!(
        station.scene.asteroids[AsteroidField::Large],
        subpixels(511.875)
    );
    assert!(
        report.picture.is_some(),
        "the sky should publish on a finished music wait"
    );
    assert_eq!(report.draws.first().unwrap().place.x, 511);
}

#[test]
fn an_authored_blank_holds_while_drifting_then_ends() {
    let mut scene = shipped_scene(None);
    scene.pivot = Pair { x: 30, y: 60 };
    let blank_hold = program::Frames::new(2).unwrap();
    let palette = scene.tracks[BurstGroup::First].palette.clone();
    scene.tracks[BurstGroup::First] = BurstTrack::new(
        program::Program(vec![
            clip::show(BurstShow::Blank, blank_hold),
            program::Step::End,
        ]),
        palette,
    )
    .unwrap();
    let mut station = stand_in_station(ExplosionState::begun());
    station.scene.stage = ExplosionStage::Station;
    station.scene.age = PictureAge(128);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let advance = |station: &mut Station| {
        let music = music_reply(MusicWaiting::Pending);
        let report = explosion
            .step(
                station,
                &mut FinishedPasses::default(),
                finished_cut(&music),
            )
            .unwrap();
        assert!(
            report.picture.is_some(),
            "the sky should publish even when the burst is blank"
        );
        assert!(
            !report
                .draws
                .iter()
                .any(|draw| matches!(draw.subject, DrawSubject::Burst(_)))
        );
    };

    advance(&mut station);
    let burst = station.scene.bursts[0];
    assert_eq!(
        burst.cursor,
        program::Cursor {
            at: program::At::On(program::StepIndex(0)),
            hold: blank_hold,
            counter: None,
        }
    );
    assert_eq!(burst.position, point(47.25, 43.9375));

    advance(&mut station);
    assert_eq!(station.scene.bursts[0].position, point(47.5, 43.875));
    assert_eq!(station.scene.bursts[0].cursor.hold, program::Frames::ONE);

    advance(&mut station);
    assert!(!station.scene.bursts.iter().any(|live| live.id == burst.id));
}

#[test]
fn a_setup_cut_completing_two_frames_runs_the_scene_once() {
    let scene = shipped_scene(None);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let mut setup = stand_in_station(ExplosionState::begun());
    setup.scene.stage = ExplosionStage::Pending(DarkFrames::new(0).unwrap());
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

type Sprites = Vec<u16>;
type Station = StationState<CarriedHealth, Sprites>;
type Observation = StationObservation<CarriedHealth, Sprites>;
type Refusal = Box<AdmissionRefused<CarriedHealth, Sprites>>;

const UNLISTED_PLACES: u8 = 8;
const UNLISTED_PALETTE: &str = "Colours-0";
const PALETTE_PREFIX: &str = "Colours-";
const LIGHT_PREFIX: &str = "Light-";
const UNLISTED_HOLD: u16 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    entry: Option<CarriedRow>,
    before: Option<ObservedBefore>,
    takes: Vec<Take>,
    after: EntryAfter,
}

#[derive(Clone, Copy, Debug, Deserialize)]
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
    palette: Option<String>,
    sprites: Option<Sprites>,
    effect_places: Option<u8>,
    places: Option<Vec<String>>,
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
    palette: Option<String>,
    sprites: Option<Sprites>,
    effect_places: Option<usize>,
    active_effects: Option<usize>,
    events: Option<Vec<String>>,
    picture: Option<String>,
    admission: Option<AdmissionRow>,
    refused: Option<bool>,
    incoming: Option<CarriedRow>,
    observation: Option<String>,
    flight: Option<CarriedRow>,
    reads: Option<Vec<ObservedRow>>,
    observations: Option<Vec<String>>,
}

fn entry_vectors() -> Vec<EntryVector> {
    vector_file().entry_vector
}

fn palette_named(name: &str) -> Box<Palette> {
    let bits = name
        .strip_prefix(PALETTE_PREFIX)
        .and_then(|number| number.parse().ok())
        .expect("a palette name with a numeric suffix");
    let colour = Colour::new(bits).expect("a colour of three five-bit channels");
    Box::new(Palette([colour; PALETTE_SLOTS]))
}

fn place_named(name: &str) -> Place {
    if name == "Free" {
        return Place::Free;
    }
    let effect = name
        .strip_prefix(LIGHT_PREFIX)
        .and_then(|number| number.parse().ok())
        .expect("a colour effect place with a numeric suffix");
    Place::Running(RunningEffect {
        effect: ColourEffectRef(effect),
        cursor: program::Cursor {
            at: program::At::On(program::StepIndex(0)),
            hold: program::Frames::of::<2>(),
            counter: None,
        },
    })
}

impl CarriedRow {
    fn hand_on(&self) -> HandOn<CarriedHealth, Sprites> {
        HandOn {
            health: self.health.clone(),
            subtitles: self.subtitles,
            palette: palette_named(self.palette.as_deref().unwrap_or(UNLISTED_PALETTE)),
            sprites: self.sprites.clone().unwrap_or_default(),
            destination: self.destination,
        }
    }

    fn capacity(&self) -> num::NonZeroU8 {
        num::NonZeroU8::new(self.effect_places.unwrap_or(UNLISTED_PLACES))
            .expect("a positive count of colour effect places")
    }

    fn places(&self) -> ColourEffectsState {
        let Some(names) = &self.places else {
            return ColourEffectsState::all_free(self.capacity());
        };
        ColourEffectsState {
            places: names.iter().map(|name| place_named(name)).collect(),
        }
    }

    fn station(&self, scene: ExplosionState) -> Station {
        StationState {
            scene,
            carried: self.hand_on(),
            places: self.places(),
        }
    }

    fn flight(&self) -> ZebesHandOn<CarriedHealth, Sprites> {
        let carried = self.hand_on();
        ZebesHandOn {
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

fn stand_in_station(scene: ExplosionState) -> Station {
    STAND_IN_CARRIES.station(scene)
}

fn observed_station(before: &ObservedBefore, stage: &str) -> Station {
    let mut scene = ExplosionState::begun();
    scene.stage = stage_of(stage, Some(UNLISTED_HOLD), before.dark);
    before
        .flight
        .as_ref()
        .unwrap_or(&STAND_IN_CARRIES)
        .station(scene)
}

fn restored(station: &Station) -> Station {
    let saved = toml::to_string(station).expect("the station State saves");
    let restored: Station = toml::from_str(&saved).expect("the station State restores");
    assert_eq!(station, &restored);
    restored
}

fn expected_observation(observation: &str, flight: Option<&CarriedRow>) -> Observation {
    let Some(flight) = flight else {
        let stage = Deserialize::deserialize(serde::de::value::StrDeserializer::<
            serde::de::value::Error,
        >::new(observation))
        .expect("a named station stage");
        return StationObservation::Stage(stage);
    };
    assert_eq!(observation, "HandOnPending", "only a flight is pending");
    StationObservation::HandOnPending(flight.flight())
}

#[derive(Default)]
struct EntryRun {
    finished: FinishedPasses,
    station: Option<Station>,
    refusal: Option<Refusal>,
    events: Vec<SceneEvent>,
    pictures: Vec<Option<PublishedPicture>>,
    reads: Vec<Observation>,
}

impl EntryRun {
    fn take(&mut self, vector: &EntryVector, take: Take, explosion: &Explosion<'_>) {
        let music = music_reply(MusicWaiting::Pending);
        let advance = match take {
            Take::Admit => return self.admit(vector),
            Take::Restore => {
                self.station = Some(restored(self.station()));
                return;
            }
            Take::Observe => return self.observe(),
            Take::Finish => finished_cut(&music),
            Take::Stall => FrameAdvance::Unfinished,
        };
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
        let admitted: Result<Station, Refusal> = row.hand_on().admit(row.capacity());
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

    fn station(&self) -> &Station {
        self.station
            .as_ref()
            .expect("the station exists before this take")
    }
}

fn run_entry(
    vector: &EntryVector,
    explosion: &Explosion<'_>,
    station: Option<Station>,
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

fn no_rows(gaps: &mut Mismatches<'_>, field: &str, rows: &[String]) {
    gaps.check(field, &Vec::<String>::new(), &rows.to_vec());
}

fn check_carries(
    gaps: &mut Mismatches<'_>,
    after: &EntryAfter,
    station: &Station,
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
    if let Some(palette) = &after.palette {
        gaps.check("palette", &palette_named(palette), &carried.palette);
    }
    if let Some(sprites) = &after.sprites {
        gaps.check("sprites", sprites, &carried.sprites);
    }
    let places = &station.places.places;
    if let Some(count) = after.effect_places {
        gaps.check("effect places", &count, &places.len());
    }
    if let Some(count) = after.active_effects {
        let running = places
            .iter()
            .filter(|place| matches!(place, Place::Running(_)))
            .count();
        gaps.check("active effects", &count, &running);
    }
}

fn check_scene(gaps: &mut Mismatches<'_>, after: &EntryAfter, scene: &ExplosionState) {
    if let Some(stage) = &after.stage {
        gaps.check("stage", &stage.as_str(), &stage_name(scene.stage));
    }
    if let Some(dark) = after.dark {
        gaps.check("dark", &Some(dark), &dark_of(scene.stage));
    }
    if let Some(level) = after.level {
        gaps.check("level", &light_of(level), &scene.light);
    }
}

fn check_admission(
    gaps: &mut Mismatches<'_>,
    vector: &EntryVector,
    run: &EntryRun,
    explosion: &Explosion<'_>,
) {
    let Some(admission) = &vector.after.admission else {
        return;
    };
    assert!(
        matches!(vector.takes.as_slice(), [Take::Admit]),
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
    let Some(station) = &run.station else {
        gaps.check("admitted", &true, &false);
        return;
    };
    let mut station = station.clone();
    let mut finished = run.finished;
    let report = explosion
        .step(&mut station, &mut finished, FrameAdvance::Unfinished)
        .unwrap();
    gaps.check("admission draws", &0, &report.draws.len());
}

fn check_publication(gaps: &mut Mismatches<'_>, after: &EntryAfter, run: &EntryRun) {
    if let Some(rows) = &after.events {
        no_rows(gaps, "event rows", rows);
        gaps.check("events", &Vec::new(), &run.events);
    }
    if let Some(picture) = &after.picture {
        assert_eq!(picture, "none", "the entry vectors publish no picture");
        gaps.check("picture", &vec![None; run.pictures.len()], &run.pictures);
    }
}

fn check_refusal(gaps: &mut Mismatches<'_>, after: &EntryAfter, run: &EntryRun) {
    gaps.check(
        "refused",
        &after.refused.unwrap_or(false),
        &run.refusal.is_some(),
    );
    let (Some(incoming), Some(refusal)) = (&after.incoming, &run.refusal) else {
        return;
    };
    gaps.check("incoming hand-on", &incoming.hand_on(), &refusal.hand_on);
    gaps.check("incoming places", &incoming.capacity(), &refusal.places);
    gaps.check("refused station", &None, &run.station);
}

fn check_reads(gaps: &mut Mismatches<'_>, after: &EntryAfter, reads: &[Observation]) {
    if let Some(observation) = &after.observation {
        let expected = vec![expected_observation(observation, after.flight.as_ref())];
        gaps.check("observation", &expected, &reads.to_vec());
    }
    if let Some(rows) = &after.reads {
        let expected: Vec<Observation> = rows
            .iter()
            .map(|row| expected_observation(&row.observation, row.flight.as_ref()))
            .collect();
        gaps.check("reads", &expected, &reads.to_vec());
    }
}

fn check_each_stage(
    gaps: &mut Mismatches<'_>,
    vector: &EntryVector,
    explosion: &Explosion<'_>,
    stages: &[String],
) {
    let before = vector.before.as_ref().expect("stages are a before field");
    let reads: Vec<Observation> = stages
        .iter()
        .flat_map(|stage| run_entry(vector, explosion, Some(observed_station(before, stage))).reads)
        .collect();
    let expected: Vec<Observation> = vector
        .after
        .observations
        .iter()
        .flatten()
        .map(|observation| expected_observation(observation, None))
        .collect();
    gaps.check("observations", &expected, &reads);
}

fn check_entry_vector(gaps: &mut Mismatches<'_>, vector: &EntryVector, explosion: &Explosion<'_>) {
    let before = vector.before.as_ref();
    if let Some(stages) = before.and_then(|before| before.stages.as_ref()) {
        return check_each_stage(gaps, vector, explosion, stages);
    }
    let station = before
        .map(|before| observed_station(before, before.stage.as_deref().expect("a before stage")));
    let run = run_entry(vector, explosion, station);
    let after = &vector.after;
    if let Some(station) = &run.station {
        check_carries(gaps, after, station, run.finished);
        check_scene(gaps, after, &station.scene);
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
    let mut found = Vec::new();
    for vector in &vectors {
        assert!(
            vector.source == "constructed" || vector.source.starts_with("recorded: "),
            "{}: unknown source {}",
            vector.id,
            vector.source
        );
        let mut gaps = Mismatches {
            id: &vector.id,
            found: &mut found,
        };
        check_entry_vector(&mut gaps, vector, &explosion);
    }
    assert!(
        found.is_empty(),
        "{} mismatches over {} vectors:\n{}",
        found.len(),
        vectors.len(),
        found.join("\n")
    );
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

    let mut station = station;
    station.scene.stage = ExplosionStage::Complete;
    let saved = restored(&station);
    assert_eq!(saved.validate_bursts(None), Ok(()));
    let expected = CarriedRow {
        finished: finished.0,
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
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    cases: Vec<RestoredCut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DuplicateVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    advance: Vec<RestoredCutEnd>,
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
    id: String,
    at: [i16; 2],
    cursor: SavedCursor,
    refusal: Option<BurstRefusalReason>,
    picture: Option<String>,
    described_burst: Option<Vec<DescribedBurst>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoredBurst {
    id: String,
    at: [i16; 2],
    cursor: SavedCursor,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCursor {
    before: Option<program::StepIndex>,
    on: Option<program::StepIndex>,
    hold: program::Frames,
    counter: Option<program::Times>,
}

impl SavedCursor {
    fn cursor(&self) -> program::Cursor {
        let at = match (self.before, self.on) {
            (Some(step), None) => program::At::Before(step),
            (None, Some(step)) => program::At::On(step),
            _ => panic!("a restored cursor is either before or on a step"),
        };
        program::Cursor {
            at,
            hold: self.hold,
            counter: self.counter,
        }
    }

    fn burst(&self, id: &str, [x, y]: [i16; 2]) -> Burst {
        Burst {
            id: burst_id_of(id),
            cursor: self.cursor(),
            position: point(f64::from(x), f64::from(y)),
        }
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
    id: String,
    reason: BurstRefusalReason,
}

fn restore_station(age: u32, bursts: Vec<Burst>) -> Station {
    let mut station = stand_in_station(ExplosionState::begun());
    station.scene.stage = ExplosionStage::Dimming;
    station.scene.light = ScreenLight::FULL;
    station.scene.age = PictureAge(age);
    station.scene.bursts = bursts;
    restored(&station)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(transparent)]
struct RestoredCutEnd(#[serde(deserialize_with = "cut_end")] CutEnd);

fn cut_end<'de, D: Deserializer<'de>>(deserializer: D) -> Result<CutEnd, D::Error> {
    Ok(if bool::deserialize(deserializer)? {
        CutEnd::Finished
    } else {
        CutEnd::Unfinished
    })
}

impl RestoredCutEnd {
    const fn advance(self, music: &MusicReply) -> FrameAdvance<'_> {
        match self.0 {
            CutEnd::Unfinished => FrameAdvance::Unfinished,
            CutEnd::Finished => finished_cut(music),
        }
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
enum Retention {
    Retained,
    Changed,
}

impl From<bool> for Retention {
    fn from(retained: bool) -> Self {
        if retained {
            Self::Retained
        } else {
            Self::Changed
        }
    }
}

fn check_restored_cursors(vector: &CursorVector, explosion: &Explosion<'_>) {
    assert_eq!(vector.source, "constructed", "{}", vector.id);
    for case in &vector.cases {
        check_restored_cut(case, explosion, &vector.id);
    }
}

fn check_restored_cut(case: &RestoredCut, explosion: &Explosion<'_>, id: &str) {
    let music = music_reply(MusicWaiting::Pending);
    let burst = case.cursor.burst(&case.id, case.at);
    let mut station = restore_station(700, vec![burst]);
    let before = station.clone();
    let before_finished = FinishedPasses(300);
    let mut finished = before_finished;
    let result = explosion.step(&mut station, &mut finished, case.advance.advance(&music));
    assert_eq!(station, before);
    assert_eq!(finished, before_finished);
    if let Some(reason) = case.refusal {
        let expected = reason.at(burst.id);
        assert_eq!(result, Err(expected), "{id} {}", case.id);
        assert_eq!(
            explosion.scene.held_draws(&station.scene),
            Err(expected),
            "{id} {}",
            case.id
        );
        assert_eq!(
            station.validate_bursts(Some(&explosion.scene.tracks)),
            Err(expected)
        );
        assert_eq!(
            station.observe(finished, Some(&explosion.scene.tracks)),
            Err(expected)
        );
        return;
    }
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
    let actual = if report.picture.is_some() {
        "draws"
    } else {
        "none"
    };
    assert_eq!(case.picture.as_deref(), Some(actual));
    assert_eq!(
        described_bursts(&report.draws),
        case.described_burst.as_deref().unwrap_or_default()
    );
}

fn check_duplicate(vector: &DuplicateVector, explosion: &Explosion<'_>) {
    assert_eq!(vector.source, "constructed", "{}", vector.id);
    let music = music_reply(MusicWaiting::Pending);
    let mut before_finished = FinishedPasses(300);
    let mut previous = restore_station(700, Vec::new());
    let previous_report = explosion
        .step(&mut previous, &mut before_finished, finished_cut(&music))
        .unwrap();
    let previously_displayed = previous_report
        .picture
        .expect("the previous finished cut publishes");
    let before = restore_station(
        vector.age.unwrap_or(700),
        vector
            .bursts
            .iter()
            .map(|burst| burst.cursor.burst(&burst.id, burst.at))
            .collect(),
    );
    let id = burst_id_of(&vector.refusal.id);
    let expected = vector.refusal.reason.at(id);
    if before
        .scene
        .bursts
        .iter()
        .filter(|burst| burst.id == id)
        .count()
        > 1
    {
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
    for &advance in &vector.advance {
        let mut station = before.clone();
        let mut finished = before_finished;
        let result = explosion.step(&mut station, &mut finished, advance.advance(&music));
        let display = result
            .as_ref()
            .ok()
            .and_then(|report| report.picture.as_ref())
            .unwrap_or(&previously_displayed);
        assert_eq!(
            vector.state_retained,
            Retention::from(station == before),
            "{}",
            vector.id
        );
        assert_eq!(
            vector.completed_retained,
            Retention::from(finished == before_finished),
            "{}",
            vector.id
        );
        assert_eq!(
            vector.display_retained,
            Retention::from(display == &previously_displayed),
            "{}",
            vector.id
        );
        assert_eq!(result, Err(expected), "{}", vector.id);
    }
}

#[test]
fn every_restored_burst_vector_passes() {
    let scene = shipped_scene(None);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let vectors = vector_file().burst_restore;
    assert_eq!(vectors.len(), 3);
    for vector in &vectors {
        match vector {
            BurstRestoreVector::Cursors(vector) => check_restored_cursors(vector, &explosion),
            BurstRestoreVector::Duplicates(vector) => check_duplicate(vector, &explosion),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SavedBurstTrack {
    program: BurstProgram,
    palette: PictureColours,
}

fn burst_repeat(from: usize, times: u16) -> program::Step<clip::Clip<BurstShow>> {
    program::Step::Repeat {
        from: program::StepIndex(from),
        times: program::Times::new(times).unwrap(),
    }
}

type BurstProgram = program::Program<clip::Clip<BurstShow>>;

fn invalid_burst_programs() -> impl IntoIterator<Item = (&'static str, BurstProgram)> {
    let show = || clip::show(BurstShow::Blank, program::Frames::ONE);
    let repeat = || burst_repeat(0, 2);
    [
        ("no rows", vec![]),
        ("no shows", vec![program::Step::End]),
        ("empty repeat", vec![repeat(), program::Step::End]),
        ("no end", vec![show()]),
        ("rows after end", vec![show(), program::Step::End, show()]),
        (
            "second end",
            vec![show(), program::Step::End, program::Step::End],
        ),
        (
            "jump",
            vec![
                show(),
                program::Step::Goto(program::StepIndex(0)),
                program::Step::End,
            ],
        ),
        ("repeat without an end", vec![show(), repeat()]),
        (
            "interior repeat",
            vec![show(), repeat(), show(), program::Step::End],
        ),
        (
            "second repeat",
            vec![show(), repeat(), repeat(), program::Step::End],
        ),
        (
            "repeat from another show",
            vec![show(), show(), burst_repeat(1, 2), program::Step::End],
        ),
    ]
    .map(|(case, rows)| (case, program::Program(rows)))
}

#[test]
fn burst_track_rejects_malformed_construction_and_readback() {
    for (case, program) in invalid_burst_programs() {
        assert!(
            BurstTrack::new(program.clone(), colours("Bursts")).is_err(),
            "{case}"
        );
        let encoded = toml::to_string(&SavedBurstTrack {
            program,
            palette: colours("Bursts"),
        })
        .unwrap();
        assert!(toml::from_str::<BurstTrack>(&encoded).is_err(), "{case}");
    }
}

#[test]
fn burst_track_preserves_valid_authored_content_on_readback() {
    let show = || clip::show(BurstShow::Blank, program::Frames::ONE);
    for rows in [
        vec![show(), program::Step::End],
        vec![show(), burst_repeat(0, 1), program::Step::End],
        vec![
            clip::show(
                BurstShow::Drawing(sprite("picture")),
                program::Frames::of::<2>(),
            ),
            show(),
            burst_repeat(0, 2),
            program::Step::End,
        ],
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

#[test]
fn the_station_admits_every_reachable_burst_sample_through_the_last_pass() {
    let scene = shipped_scene(None);
    let explosion = model(&scene, Rules::SPACE_REFERENCE);
    let music = music_reply(MusicWaiting::Pending);
    for (group, longest_delay, pass_frames, passes) in [
        (BurstGroup::Final, 1, 30, 1),
        (BurstGroup::First, 64, 18, 1),
        (BurstGroup::Middle, 1, 34, 6),
        (BurstGroup::Last, 16, 28, 7),
    ] {
        let id = BurstId {
            group,
            occurrence: num::NonZeroU8::MIN,
        };
        let burst = Burst {
            id,
            cursor: program::Cursor {
                hold: program::Frames::new(longest_delay).unwrap(),
                ..clip::START
            },
            position: point(120.0, 100.0),
        };
        let mut station = restore_station(700, vec![burst]);
        station.scene.stage = ExplosionStage::WaitingForMusic;
        let mut finished = FinishedPasses(300);
        let live_frames = longest_delay + pass_frames * passes;
        for _ in 0..live_frames {
            check_held_sample(&explosion, &mut station, &mut finished, id);
            assert!(
                explosion
                    .step(&mut station, &mut finished, finished_cut(&music))
                    .unwrap()
                    .picture
                    .is_some()
            );
        }
        assert!(
            station.scene.bursts.is_empty(),
            "{group:?} after its final pass"
        );
    }
}

fn check_held_sample(
    explosion: &Explosion<'_>,
    station: &mut Station,
    finished: &mut FinishedPasses,
    id: BurstId,
) {
    let [sample] = &station.scene.bursts[..] else {
        panic!("expected one live {:?} burst", id.group);
    };
    let cursor = sample.cursor;
    let before = *finished;
    let tracks = &explosion.scene.tracks;
    assert_eq!(station.validate_bursts(Some(tracks)), Ok(()));
    let held = explosion
        .step(station, finished, FrameAdvance::Unfinished)
        .unwrap();
    assert_eq!(station.scene.bursts[0].cursor, cursor);
    assert_eq!(*finished, before);
    assert!(held.picture.is_none());
    let drawing = held
        .draws
        .iter()
        .find(|draw| draw.subject == DrawSubject::Burst(id));
    match tracks[id.group].program().showing(cursor) {
        Some(BurstShow::Drawing(expected)) => {
            assert_eq!(drawing.unwrap().drawing, expected.reference);
        }
        Some(BurstShow::Blank) | None => assert!(drawing.is_none()),
    }
}

#[test]
fn the_station_refuses_counters_from_a_different_track() {
    let scene = shipped_scene(None);
    let last = &scene.tracks[BurstGroup::Last];
    for update in [30, 54] {
        let cursor = cursor_at_update(last, update);
        assert_eq!(cursor.counter, program::Times::new(6));
        let mut burst = Burst {
            id: burst_id_of("last-1"),
            cursor,
            position: point(120.0, 100.0),
        };
        let station = restore_station(700, vec![burst]);
        assert_eq!(station.validate_bursts(Some(&scene.tracks)), Ok(()));
        for group in [BurstGroup::Middle, BurstGroup::Final] {
            burst.id.group = group;
            let station = restore_station(700, vec![burst]);
            let without_counter = Burst {
                cursor: program::Cursor {
                    counter: None,
                    ..cursor
                },
                ..burst
            };
            assert_eq!(
                restore_station(700, vec![without_counter]).validate_bursts(Some(&scene.tracks)),
                Ok(())
            );
            assert_eq!(
                station.validate_bursts(Some(&scene.tracks)),
                Err(ExplosionRefusal::InvalidBurstCursor(burst.id))
            );
        }
    }
}
