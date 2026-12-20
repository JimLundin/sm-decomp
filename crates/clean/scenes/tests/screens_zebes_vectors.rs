#![cfg(test)]

use std::collections::BTreeMap;

use enum_map::EnumMap;
use render::colour_effects::ColourEffectRef;
use render::light::{FadeCount, Level, ScreenLight};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom, transform};
use scenes::zebes::content::{
    CaptionContent, CaptionHolds, DrawingPages, PageRefs, PaletteRef, PixelPoint, PlacedPicture,
    PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField, SubtitleChoice,
    TileGraphicsRef, TileMapRef, ZebesScene,
};
use scenes::zebes::{
    CaptionAge, ColourEffectRequest, FrameAdvance, MosaicWidth, PictureMotion, PlacedPictures,
    QuarterBeat, Rules, StartingPalette, UpwardSpeed, ZebesPicture, ZebesReport, ZebesStage,
    ZebesState, ZebesView,
};
use serde::{Deserialize, Deserializer};
use types::program::Frames;
use types::{Fixed, Pair, Parts};

const NAMES: [&str; 23] = [
    "Grid",
    "FlatTiles",
    "Scout",
    "ShipTiles",
    "NightSky",
    "AmberPulse",
    "Planet",
    "UpperLeft",
    "UpperRight",
    "LowerLeft",
    "LowerRight",
    "English",
    "Japanese",
    "PlanetPalette",
    "UpperLeftPalette",
    "UpperRightPalette",
    "LowerLeftPalette",
    "LowerRightPalette",
    "EnglishPalette",
    "JapanesePalette",
    "CaptionBrightening",
    "CaptionDimming",
    "Spare",
];

const STAR_LABELS: [(&str, StarField); 4] = [
    ("UpperLeft", StarField::First),
    ("UpperRight", StarField::Second),
    ("LowerLeft", StarField::Third),
    ("LowerRight", StarField::Fourth),
];

const SHIP_ORIGIN: PixelPoint = PixelPoint { x: 64, y: 48 };

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    scene: SampleScene,
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleScene {
    places: BTreeMap<String, [i16; 2]>,
    last_field: String,
    engine_accent: String,
    graphics: PageNames,
    holds: [u16; 4],
    english: [i16; 2],
    japanese: [i16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageNames {
    flat_map: String,
    flat_tiles: String,
    ship_map: String,
    ship_tiles: String,
    sprite_graphics: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Snapshot,
    after: Snapshot,
    output: Option<Output>,
    subtitle: Option<bool>,
    rules: Option<VectorRules>,
    last_field: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorRules {
    hold_frames: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    stage: String,
    view: Option<String>,
    level: Option<u8>,
    block: Option<u8>,
    beat: Option<u8>,
    fade: Option<u8>,
    age: Option<u16>,
    hold: Option<u16>,
    pose: Option<[Number; 4]>,
    pictures: Option<BTreeMap<String, [Number; 3]>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    events: Option<Vec<String>>,
    install: Option<PageNames>,
    palette_replace: Option<PaletteReplace>,
    restore_full_energy: Option<bool>,
    begin_landing_site_load: Option<bool>,
    matrix: Option<[i32; 4]>,
    scroll: Option<[i16; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteReplace {
    effect: String,
    #[serde(rename = "retain_colours", deserialize_with = "starting_palette")]
    starting_palette: StartingPalette,
}

fn starting_palette<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<StartingPalette, D::Error> {
    if bool::deserialize(deserializer)? {
        return Ok(StartingPalette::ColoursOnScreen);
    }
    Err(serde::de::Error::custom(
        "only carried colours are modelled",
    ))
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum Number {
    Whole(i64),
    Decimal(f64),
}

impl Number {
    fn in_65536ths(self) -> i32 {
        let scaled = match self {
            Self::Whole(whole) => whole.checked_mul(65_536).unwrap(),
            Self::Decimal(decimal) => format!("{}", decimal * 65_536.0)
                .parse()
                .expect("a position is a whole number of 65,536ths"),
        };
        i32::try_from(scaled).expect("a position fits")
    }

    fn whole(self) -> i64 {
        match self {
            Self::Whole(whole) => whole,
            Self::Decimal(decimal) => panic!("expected a whole number, got {decimal}"),
        }
    }
}

fn content_id(name: &str) -> u16 {
    let Some(place) = NAMES.iter().position(|known| *known == name) else {
        panic!("unknown content name {name}");
    };
    u16::try_from(place).unwrap()
}

fn label(name: &str) -> ZebesPicture {
    match name {
        "Planet" => ZebesPicture::Planet,
        "English" => ZebesPicture::English,
        "Japanese" => ZebesPicture::Japanese,
        star => ZebesPicture::Stars(star_field(star)),
    }
}

fn star_field(name: &str) -> StarField {
    let Some((_, field)) = STAR_LABELS.iter().find(|(known, _)| *known == name) else {
        panic!("unknown picture label {name}");
    };
    *field
}

const fn point([x, y]: [i16; 2]) -> PixelPoint {
    PixelPoint { x, y }
}

fn placed(name: &str, anchor: [i16; 2]) -> PlacedPicture {
    PlacedPicture {
        picture: SpritePictureRef(content_id(name)),
        palette: PaletteRef(content_id(&format!("{name}Palette"))),
        anchor: point(anchor),
    }
}

fn hold(frames: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(frames).expect("a caption hold is positive")
}

fn pages(graphics: &PageNames) -> DrawingPages {
    DrawingPages {
        flat: PageRefs {
            map: TileMapRef(content_id(&graphics.flat_map)),
            graphics: TileGraphicsRef(content_id(&graphics.flat_tiles)),
        },
        ship: PageRefs {
            map: TileMapRef(content_id(&graphics.ship_map)),
            graphics: TileGraphicsRef(content_id(&graphics.ship_tiles)),
        },
        ship_origin: SHIP_ORIGIN,
        sprite_graphics: SpriteGraphicsRef(content_id(&graphics.sprite_graphics)),
    }
}

fn scene(sample: &SampleScene, last_field: Option<&str>) -> ZebesScene {
    let star_fields = EnumMap::from_fn(|field| {
        let (name, _) = STAR_LABELS.iter().find(|(_, f)| *f == field).unwrap();
        placed(name, sample.places[*name])
    });
    let [hidden_lead, english_lead, full_caption, fading_caption] = sample.holds.map(hold);
    ZebesScene {
        pages: pages(&sample.graphics),
        planet: PlanetPictures {
            planet: placed("Planet", sample.places["Planet"]),
            star_fields,
            last_field: star_field(last_field.unwrap_or(&sample.last_field)),
        },
        caption: CaptionContent {
            english: placed("English", sample.english),
            japanese: Some(placed("Japanese", sample.japanese)),
            holds: CaptionHolds {
                hidden_lead,
                english_lead,
                full_caption,
                fading_caption,
            },
            brightening: ColourEffectRef(content_id("CaptionBrightening")),
            dimming: ColourEffectRef(content_id("CaptionDimming")),
        },
        engine_accent: ColourEffectRef(content_id(&sample.engine_accent)),
    }
}

fn stage(snapshot: &Snapshot) -> ZebesStage {
    match snapshot.stage.as_str() {
        "Pending" => ZebesStage::Pending,
        "Revealing" => ZebesStage::Revealing {
            fade: if snapshot.fade == Some(1) {
                FadeCount::ONE
            } else {
                FadeCount::ZERO
            },
            beat: QuarterBeat::new(snapshot.beat.unwrap_or(0)).unwrap(),
        },
        "Caption" => ZebesStage::Caption {
            age: CaptionAge(snapshot.age.unwrap_or(0)),
        },
        "Rightward" => ZebesStage::Rightward,
        "Banking" => ZebesStage::Banking,
        "Leftward" => ZebesStage::Leftward,
        "Still" => ZebesStage::Still {
            hold: Frames::new(snapshot.hold.unwrap()).unwrap(),
        },
        "Sliding" => ZebesStage::Sliding,
        "Leaving" => ZebesStage::Leaving,
        "Complete" => ZebesStage::Complete,
        other => panic!("unknown stage {other}"),
    }
}

fn view(name: &str) -> ZebesView {
    match name {
        "MosaicPage" => ZebesView::MosaicPage,
        "ShipAndSprites" => ZebesView::ShipAndSprites,
        "SpritesOnly" => ZebesView::SpritesOnly,
        other => panic!("unknown view {other}"),
    }
}

fn light(level: u8) -> ScreenLight {
    match Level::new(level).unwrap() {
        Level::BLACK => ScreenLight::BLACK,
        shown => ScreenLight::Lit(shown),
    }
}

fn position(x: Number, y: Number) -> Pair<Fixed> {
    Pair {
        x: std::num::Wrapping(x.in_65536ths().cast_unsigned()),
        y: std::num::Wrapping(y.in_65536ths().cast_unsigned()),
    }
}

fn pose([angle, zoom, x, y]: [Number; 4]) -> PlanePose {
    PlanePose {
        angle: PlaneAngle(u8::try_from(angle.whole()).unwrap()),
        zoom: PlaneZoom::new(u16::try_from(zoom.whole()).unwrap()).expect("a valid plane zoom"),
        scroll: position(x, y),
    }
}

fn pictures(listed: &BTreeMap<String, [Number; 3]>) -> PlacedPictures {
    let mut pictures = PlacedPictures::default();
    for (name, [x, y, speed]) in listed {
        pictures[label(name)] = Some(PictureMotion {
            position: position(*x, *y),
            speed: UpwardSpeed(u16::try_from(speed.whole()).unwrap()),
        });
    }
    pictures
}

const fn zero_pose() -> [Number; 4] {
    [Number::Whole(0); 4]
}

fn state(before: &Snapshot) -> ZebesState {
    ZebesState {
        stage: stage(before),
        view: view(before.view.as_deref().unwrap_or("MosaicPage")),
        light: light(before.level.unwrap_or(0)),
        mosaic: MosaicWidth::new(before.block.unwrap_or(1)).unwrap(),
        pose: pose(before.pose.unwrap_or(zero_pose())),
        pictures: before.pictures.as_ref().map(pictures).unwrap_or_default(),
    }
}

fn stage_fields(stage: ZebesStage) -> (String, u8, u8, u16, u16) {
    let name = format!("{stage:?}");
    let name = name.split([' ', '{']).next().unwrap().to_owned();
    match stage {
        ZebesStage::Revealing { fade, beat } => {
            (name, beat.get(), u8::try_from(fade.get()).unwrap(), 0, 0)
        }
        ZebesStage::Caption { age } => (name, 0, 0, age.0, 0),
        ZebesStage::Still { hold } => (name, 0, 0, 0, hold.get()),
        ZebesStage::Pending
        | ZebesStage::Rightward
        | ZebesStage::Banking
        | ZebesStage::Leftward
        | ZebesStage::Sliding
        | ZebesStage::Leaving
        | ZebesStage::Complete => (name, 0, 0, 0, 0),
    }
}

fn check_state(id: &str, after: &Snapshot, actual: &ZebesState) {
    let (stage_name, beat, fade, age, hold) = stage_fields(actual.stage);
    assert_eq!(stage_name, after.stage, "{id}: stage");
    let counters = [
        (after.beat.map(u16::from), u16::from(beat), "beat"),
        (after.fade.map(u16::from), u16::from(fade), "fade"),
        (after.age, age, "age"),
        (after.hold, hold, "hold"),
    ];
    for (expected, got, field) in counters {
        if let Some(expected) = expected {
            assert_eq!(got, expected, "{id}: {field}");
        }
    }
    if let Some(name) = &after.view {
        assert_eq!(actual.view, view(name), "{id}: view");
    }
    if let Some(level) = after.level {
        assert_eq!(actual.light, light(level), "{id}: level");
    }
    if let Some(block) = after.block {
        assert_eq!(actual.mosaic.get(), block, "{id}: block");
    }
    if let Some(expected) = after.pose {
        assert_eq!(actual.pose, pose(expected), "{id}: pose");
    }
    if let Some(expected) = &after.pictures {
        assert_eq!(actual.pictures, pictures(expected), "{id}: pictures");
    }
}

fn caption_events(report: &ZebesReport, scene: &ZebesScene) -> Vec<String> {
    match report.requests.colour_effect {
        Some(ColourEffectRequest::CaptionBrightens(effect)) => {
            assert_eq!(effect, scene.caption.brightening);
            Vec::from(["CaptionBrightens".to_owned()])
        }
        Some(ColourEffectRequest::CaptionDims(effect)) => {
            assert_eq!(effect, scene.caption.dimming);
            Vec::from(["CaptionDims".to_owned()])
        }
        Some(ColourEffectRequest::ReplaceActive { .. }) | None => Vec::new(),
    }
}

fn check_requests(id: &str, output: &Output, report: &ZebesReport, scene: &ZebesScene) {
    if let Some(events) = &output.events {
        assert_eq!(&caption_events(report, scene), events, "{id}: events");
    }
    if let Some(install) = &output.install {
        let mut expected = pages(install);
        expected.ship_origin = scene.pages.ship_origin;
        assert_eq!(report.requests.pages, Some(expected), "{id}: install");
    }
    if let Some(replace) = &output.palette_replace {
        let expected = ColourEffectRequest::ReplaceActive {
            accent: ColourEffectRef(content_id(&replace.effect)),
            starting_palette: replace.starting_palette,
        };
        assert_eq!(
            report.requests.colour_effect,
            Some(expected),
            "{id}: palette"
        );
    }
    let handoff = report.requests.handoff.is_some();
    for (expected, field) in [
        (output.restore_full_energy, "restore_full_energy"),
        (output.begin_landing_site_load, "begin_landing_site_load"),
    ] {
        if let Some(expected) = expected {
            assert_eq!(handoff, expected, "{id}: {field}");
        }
    }
}

fn check_plane(id: &str, output: &Output, report: &ZebesReport) {
    let plane = report.picture.plane;
    if let Some(matrix) = output.matrix {
        let m = plane.matrix;
        assert_eq!([m.a, m.b, m.c, m.d].map(i32::from), matrix, "{id}: matrix");
    }
    if let Some(scroll) = output.scroll {
        assert_eq!([plane.scroll.x, plane.scroll.y], scroll, "{id}: scroll");
    }
}

fn check_sprites(id: &str, report: &ZebesReport, state: &ZebesState, scene: &ZebesScene) {
    let expected: Vec<_> = state
        .pictures
        .iter()
        .filter_map(|(which, motion)| Some((which.content(scene)?, (*motion)?)))
        .map(|(content, motion)| {
            (
                content.picture,
                content.palette,
                point([
                    motion.position.x.words().0.cast_signed(),
                    motion.position.y.words().0.cast_signed(),
                ]),
            )
        })
        .collect();
    let drawn: Vec<_> = report
        .picture
        .sprites
        .iter()
        .map(|sprite| (sprite.picture, sprite.palette, sprite.anchor))
        .collect();
    assert_eq!(drawn, expected, "{id}: sprites");
}

#[test]
fn published_pictures_follow_compositing_order() {
    let file = load();
    let mut scene = scene(&file.scene, None);
    let mut state = ZebesState::pending();
    for motion in state.pictures.values_mut() {
        *motion = Some(PictureMotion::placed(point([0, 0])));
    }
    let expected = [
        "Planet",
        "UpperLeft",
        "UpperRight",
        "LowerLeft",
        "LowerRight",
        "English",
        "Japanese",
    ]
    .map(|name| SpritePictureRef(content_id(name)));
    let drawn = |scene: &ZebesScene| {
        scenes::zebes::report::publish(&state, scene)
            .sprites
            .into_iter()
            .map(|sprite| sprite.picture)
            .collect::<Vec<_>>()
    };
    assert_eq!(drawn(&scene), expected);
    scene.caption.japanese = None;
    assert_eq!(drawn(&scene), expected[..expected.len() - 1]);
}

#[test]
fn sliding_planet_publishes_signed_whole_pixel_anchor() {
    let file = load();
    let scene = scene(&file.scene, None);
    let planet = scene.planet.planet;
    // The first sliding frame moves the planet upward by one quarter pixel.
    let quarter_pixel = 16_384;
    let zero = PictureMotion::placed(point([planet.anchor.x, 0]));
    for (before_subpixel, expected_y) in [
        (quarter_pixel - 1, -1),
        (quarter_pixel + 1, 0),
        (quarter_pixel, 0),
    ] {
        let mut state = ZebesState::pending();
        state.stage = ZebesStage::Sliding;
        state.pictures[ZebesPicture::Planet] = Some(PictureMotion {
            position: Pair {
                y: zero.position.y.with_sub(before_subpixel),
                ..zero.position
            },
            ..zero
        });

        let report = scenes::zebes::step(
            &mut state,
            &scene,
            FrameAdvance::Finished {
                rules: Rules::PLANET_REFERENCE,
                subtitles: SubtitleChoice::EnglishOnly,
            },
        );
        let [sprite] = report.picture.sprites.as_slice() else {
            panic!("expected just the sliding planet");
        };
        assert_eq!(sprite.picture, planet.picture);
        assert_eq!(
            sprite.anchor,
            point([planet.anchor.x, expected_y]),
            "starting y: {before_subpixel}/65536 px",
        );
    }
}

fn load() -> VectorFile {
    vector_file::load("screens-zebes").expect("the vector file reads")
}

fn run(sample: &SampleScene, vector: &Vector) {
    let scene = scene(sample, vector.last_field.as_deref());
    let mut rules = Rules::PLANET_REFERENCE;
    if let Some(adjusted) = &vector.rules {
        rules.hold_frames = Frames::new(adjusted.hold_frames).unwrap();
    }
    let subtitles = if vector.subtitle == Some(true) {
        SubtitleChoice::WithJapanese
    } else {
        SubtitleChoice::EnglishOnly
    };
    let mut state = state(&vector.before);
    let report = scenes::zebes::step(
        &mut state,
        &scene,
        FrameAdvance::Finished { rules, subtitles },
    );
    check_state(&vector.id, &vector.after, &state);
    check_sprites(&vector.id, &report, &state, &scene);
    assert_eq!(
        report.picture.origin, scene.pages.ship_origin,
        "{}: origin",
        vector.id
    );
    assert_eq!(
        report.picture.plane,
        transform(state.pose),
        "{}: plane",
        vector.id
    );
    if let Some(output) = &vector.output {
        check_requests(&vector.id, output, &report, &scene);
        check_plane(&vector.id, output, &report);
    }
}

#[test]
fn every_vector_passes() {
    let file = load();
    vector_file::for_each_case(&file.vector, |vector| {
        vector_file::check_source(&vector.id, &vector.source);
        run(&file.scene, vector);
    });
}

fn fly(subtitles: SubtitleChoice, rules: Rules) -> (Vec<String>, Vec<ZebesReport>) {
    let file = load();
    let scene = scene(&file.scene, None);
    let mut state = ZebesState::pending();
    let mut stages = Vec::new();
    let mut reports = Vec::new();
    for _ in 0..20_000 {
        let report = scenes::zebes::step(
            &mut state,
            &scene,
            FrameAdvance::Finished { rules, subtitles },
        );
        stages.push(stage_fields(state.stage).0);
        reports.push(report);
        if stages.iter().rev().take(3).all(|name| name == "Complete") {
            break;
        }
    }
    (stages, reports)
}

fn seen_in_order(stages: &[String]) -> Vec<String> {
    let mut seen = stages.to_vec();
    seen.dedup();
    seen
}

#[test]
fn a_flight_is_seen_in_order_with_one_handoff_on_its_last_cut() {
    let (stages, reports) = fly(SubtitleChoice::EnglishOnly, Rules::PLANET_REFERENCE);
    let order = [
        "Revealing",
        "Caption",
        "Rightward",
        "Banking",
        "Leftward",
        "Still",
        "Sliding",
        "Leaving",
        "Complete",
    ];
    assert_eq!(seen_in_order(&stages), order);
    let handoffs: Vec<usize> = reports
        .iter()
        .enumerate()
        .filter(|(_, report)| report.requests.handoff.is_some())
        .map(|(frame, _)| frame)
        .collect();
    let first_complete = stages.iter().position(|name| name == "Complete").unwrap();
    assert_eq!(handoffs, [first_complete]);
    let last = &reports[first_complete];
    assert_eq!(last.picture.light, ScreenLight::BLACK);
    assert_eq!(last.picture.sprites.len(), 0);
    assert_eq!(last.picture.view, ZebesView::SpritesOnly);
    assert_eq!(last.picture.plane, transform(PlanePose::CLEARED));
}

#[test]
fn the_subtitle_shows_only_when_chosen() {
    let japanese = |subtitles| {
        let (_, reports) = fly(subtitles, Rules::PLANET_REFERENCE);
        let file = load();
        let scene = scene(&file.scene, None);
        let subtitle = scene.caption.japanese.unwrap().picture;
        reports
            .iter()
            .filter(|report| report.picture.sprites.iter().any(|s| s.picture == subtitle))
            .count()
    };
    let file = load();
    let [_, _, full_caption, _] = file.scene.holds;
    assert_eq!(
        japanese(SubtitleChoice::WithJapanese),
        usize::from(full_caption)
    );
    assert_eq!(japanese(SubtitleChoice::EnglishOnly), 0);
}

#[test]
fn the_hold_lasts_the_adjusted_frames() {
    for frames in [1, 3, 64, 200] {
        let rules = Rules {
            hold_frames: Frames::new(frames).unwrap(),
        };
        let (stages, _) = fly(SubtitleChoice::EnglishOnly, rules);
        let still = stages.iter().filter(|name| *name == "Still").count();
        assert_eq!(still, usize::from(frames), "hold of {frames}");
    }
}

#[test]
fn a_borrowed_lag_cut_holds_the_picture_and_sends_nothing() {
    let file = load();
    let scene = scene(&file.scene, None);
    let mut state = ZebesState::pending();
    let subtitles = SubtitleChoice::WithJapanese;
    let mut next_pack = scene;
    next_pack.pages.ship_origin = point([-17, 23]);
    next_pack.planet.planet.picture = SpritePictureRef(content_id("Spare"));
    for _ in 0..400 {
        let published = scenes::zebes::step(
            &mut state,
            &scene,
            FrameAdvance::Finished {
                rules: Rules::PLANET_REFERENCE,
                subtitles,
            },
        );
        let before = state;
        let lag = scenes::zebes::step(
            &mut state,
            &next_pack,
            FrameAdvance::BorrowedLag(&published.picture),
        );
        assert_eq!(state, before);
        assert_eq!(lag.picture, published.picture);
        assert_eq!(lag.requests, scenes::zebes::Requests::NONE);
    }

    let finished = scenes::zebes::step(
        &mut state,
        &next_pack,
        FrameAdvance::Finished {
            rules: Rules::PLANET_REFERENCE,
            subtitles,
        },
    );
    assert_eq!(finished.picture.origin, next_pack.pages.ship_origin);
    assert_eq!(
        finished.picture.sprites.first().unwrap().picture,
        next_pack.planet.planet.picture
    );
}
