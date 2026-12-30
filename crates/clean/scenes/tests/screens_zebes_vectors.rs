#![cfg(test)]

use core::ops::ControlFlow;
use enum_map::EnumMap;

use render::colour_effects::ColourEffectRef;
use render::light::{FadeCount, Level, ScreenLight};
use render::plane::{PlanePose, transform};
use scenes::zebes::content::{
    CaptionContent, DrawingPages, PixelPoint, PlacedPicture, PlanetPictures, SpritePictureRef,
    StarField, SubtitleChoice, ZebesScene,
};
use scenes::zebes::report::SpriteDraw;
use scenes::zebes::{
    CaptionAge, CinematicView, ColourEffectRequest, FrameAdvance, MosaicWidth, PictureMotion,
    QuarterBeat, Rules, StartingPalette, ZebesPicture, ZebesReport, ZebesStage, ZebesState,
};
use serde::Deserialize;
use types::bounded::Bounded;
use types::program::Frames;
use types::{Pair, Parts};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    scene: ZebesScene,
    vector: vector_file::NonEmpty<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    before: Snapshot,
    after: Snapshot,
    output: Option<Output>,
    subtitles: Option<SubtitleChoice>,
    rules: Option<VectorRules>,
    last_field: Option<StarField>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorRules {
    hold_frames: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    stage: Stage,
    view: Option<CinematicView>,
    level: Option<u8>,
    block: Option<u8>,
    beat: Option<u8>,
    fade: Option<Bounded<u8, 0, 1>>,
    age: Option<u16>,
    hold: Option<u16>,
    pose: Option<PlanePose>,
    pictures: Option<PictureList>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    events: Option<Vec<CaptionEvent>>,
    install: Option<DrawingPages>,
    palette_replace: Option<PaletteReplace>,
    handoff: Option<LandingHandoff>,
    matrix: Option<[i32; 4]>,
    scroll: Option<[i16; 2]>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum LandingHandoff {
    LoadingLandingSite,
    InFlight,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteReplace {
    effect: ColourEffectRef,
    starting_palette: StartingPalette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Stage {
    Pending,
    Revealing,
    Caption,
    Rightward,
    Banking,
    Leftward,
    Still,
    Sliding,
    Leaving,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum CaptionEvent {
    CaptionBrightens,
    CaptionDims,
}

#[derive(Clone, Copy, Deserialize)]
struct PictureRow {
    picture: ZebesPicture,
    motion: PictureMotion,
}

#[derive(Deserialize, Debug, PartialEq)]
#[serde(try_from = "Vec<PictureRow>")]
struct PictureList(EnumMap<ZebesPicture, Option<PictureMotion>>);

impl TryFrom<Vec<PictureRow>> for PictureList {
    type Error = String;

    fn try_from(rows: Vec<PictureRow>) -> Result<Self, Self::Error> {
        pictures(rows).map(Self)
    }
}

fn pictures(rows: Vec<PictureRow>) -> Result<EnumMap<ZebesPicture, Option<PictureMotion>>, String> {
    rows.into_iter().try_fold(
        EnumMap::<ZebesPicture, Option<PictureMotion>>::default(),
        |mut pictures, row| match pictures[row.picture].replace(row.motion) {
            Some(_) => Err(String::from("repeated picture")),
            None => Ok(pictures),
        },
    )
}

#[test]
fn one_picture_cannot_have_two_motions() {
    let one = PictureRow {
        picture: ZebesPicture::Planet,
        motion: PictureMotion::placed(point([1, 3])),
    };
    let other = PictureRow {
        picture: ZebesPicture::Planet,
        motion: PictureMotion::placed(point([4, 5])),
    };
    assert_ne!(PictureList::try_from(vec![one, other]).err(), None);
    assert_ne!(PictureList::try_from(vec![one]).ok(), None);
}

const fn point([x, y]: [i16; 2]) -> PixelPoint {
    PixelPoint { x, y }
}

fn stage(snapshot: &Snapshot) -> ZebesStage {
    match snapshot.stage {
        Stage::Pending => ZebesStage::Pending,
        Stage::Revealing => ZebesStage::Revealing {
            fade: FadeCount::from(snapshot.fade.unwrap_or(Bounded::LOWEST).get()),
            beat: QuarterBeat::new(snapshot.beat.unwrap_or(0)).unwrap(),
        },
        Stage::Caption => ZebesStage::Caption {
            age: CaptionAge(snapshot.age.unwrap_or(0)),
        },
        Stage::Rightward => ZebesStage::Rightward,
        Stage::Banking => ZebesStage::Banking,
        Stage::Leftward => ZebesStage::Leftward,
        Stage::Still => ZebesStage::Still {
            hold: Frames::new(snapshot.hold.unwrap()).unwrap(),
        },
        Stage::Sliding => ZebesStage::Sliding,
        Stage::Leaving => ZebesStage::Leaving,
        Stage::Complete => ZebesStage::Complete,
    }
}

fn light(level: u8) -> ScreenLight {
    match Level::new(level).unwrap() {
        Level::BLACK => ScreenLight::BLACK,
        shown => ScreenLight::Lit(shown),
    }
}

fn state(before: &Snapshot) -> ZebesState {
    ZebesState {
        stage: stage(before),
        view: before.view.unwrap_or(CinematicView::MosaicPage),
        light: light(before.level.unwrap_or(0)),
        mosaic: MosaicWidth::new(before.block.unwrap_or(1)).unwrap(),
        pose: before.pose.unwrap_or(PlanePose::CLEARED),
        pictures: before
            .pictures
            .as_ref()
            .map(|&PictureList(rows)| rows)
            .unwrap_or_default(),
    }
}

struct StageFields {
    stage: Stage,
    beat: u8,
    fade: u8,
    age: u16,
    hold: u16,
}

impl StageFields {
    const fn of(stage: Stage) -> Self {
        Self {
            stage,
            beat: 0,
            fade: 0,
            age: 0,
            hold: 0,
        }
    }
}

fn stage_fields(stage: ZebesStage) -> StageFields {
    match stage {
        ZebesStage::Revealing { fade, beat } => StageFields {
            beat: beat.get(),
            fade: u8::try_from(fade.get()).unwrap(),
            ..StageFields::of(Stage::Revealing)
        },
        ZebesStage::Caption {
            age: CaptionAge(age),
        } => StageFields {
            age,
            ..StageFields::of(Stage::Caption)
        },
        ZebesStage::Still { hold } => StageFields {
            hold: hold.get(),
            ..StageFields::of(Stage::Still)
        },
        ZebesStage::Pending => StageFields::of(Stage::Pending),
        ZebesStage::Rightward => StageFields::of(Stage::Rightward),
        ZebesStage::Banking => StageFields::of(Stage::Banking),
        ZebesStage::Leftward => StageFields::of(Stage::Leftward),
        ZebesStage::Sliding => StageFields::of(Stage::Sliding),
        ZebesStage::Leaving => StageFields::of(Stage::Leaving),
        ZebesStage::Complete => StageFields::of(Stage::Complete),
    }
}

fn check_state(id: &str, after: &Snapshot, actual: &ZebesState) {
    let StageFields {
        stage,
        beat,
        fade,
        age,
        hold,
    } = stage_fields(actual.stage);
    assert_eq!(stage, after.stage, "{id}: stage");
    check_counter(id, "beat", after.beat.map(u16::from), u16::from(beat));
    check_counter(
        id,
        "fade",
        after.fade.map(|wait| u16::from(wait.get())),
        u16::from(fade),
    );
    check_counter(id, "age", after.age, age);
    check_counter(id, "hold", after.hold, hold);
    if let Some(expected) = after.view {
        assert_eq!(actual.view, expected, "{id}: view");
    }
    if let Some(level) = after.level {
        assert_eq!(actual.light, light(level), "{id}: level");
    }
    if let Some(block) = after.block {
        assert_eq!(actual.mosaic.get(), block, "{id}: block");
    }
    if let Some(expected) = after.pose {
        assert_eq!(actual.pose, expected, "{id}: pose");
    }
    if let Some(expected) = &after.pictures {
        assert_eq!(actual.pictures, expected.0, "{id}: pictures");
    }
}

fn check_counter(id: &str, field: &str, expected: Option<u16>, got: u16) {
    if let Some(wanted) = expected {
        assert_eq!(got, wanted, "{id}: {field}");
    }
}

fn caption_events(report: &ZebesReport, scene: &ZebesScene) -> Vec<CaptionEvent> {
    match report.requests.colour_effect {
        Some(ColourEffectRequest::CaptionBrightens(effect)) => {
            assert_eq!(effect, scene.caption.brightening);
            Vec::from([CaptionEvent::CaptionBrightens])
        }
        Some(ColourEffectRequest::CaptionDims(effect)) => {
            assert_eq!(effect, scene.caption.dimming);
            Vec::from([CaptionEvent::CaptionDims])
        }
        Some(ColourEffectRequest::ReplaceActive { .. }) | None => Vec::new(),
    }
}

fn check_requests(id: &str, output: &Output, report: &ZebesReport, scene: &ZebesScene) {
    if let Some(events) = &output.events {
        assert_eq!(&caption_events(report, scene), events, "{id}: events");
    }
    if let Some(install) = output.install {
        let expected = DrawingPages {
            ship_origin: scene.pages.ship_origin,
            ..install
        };
        assert_eq!(report.requests.pages, Some(expected), "{id}: install");
    }
    if let Some(replace) = &output.palette_replace {
        let expected = ColourEffectRequest::ReplaceActive {
            accent: replace.effect,
            starting_palette: replace.starting_palette,
        };
        assert_eq!(
            report.requests.colour_effect,
            Some(expected),
            "{id}: palette"
        );
    }
    if let Some(expected) = &output.handoff {
        let handoff = match report.requests.handoff {
            Some(_) => LandingHandoff::LoadingLandingSite,
            None => LandingHandoff::InFlight,
        };
        assert_eq!(&handoff, expected, "{id}: handoff");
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

fn has_sprite_of(report: &ZebesReport, picture: SpritePictureRef) -> bool {
    report
        .picture
        .sprites
        .iter()
        .any(|sprite| sprite.picture == picture)
}

fn expected_draw(
    which: ZebesPicture,
    placed: Option<&PictureMotion>,
    scene: &ZebesScene,
) -> Option<SpriteDraw> {
    let content = which.content(scene)?;
    let motion = placed?;
    let x = motion.position.x.words().pixel;
    let y = motion.position.y.words().pixel;
    Some(SpriteDraw {
        which,
        picture: content.picture,
        palette: content.palette,
        anchor: PixelPoint {
            x: x.cast_signed(),
            y: y.cast_signed(),
        },
    })
}

fn check_sprites(id: &str, report: &ZebesReport, state: &ZebesState, scene: &ZebesScene) {
    let expected = Vec::from_iter(
        state
            .pictures
            .iter()
            .filter_map(|(which, placed)| expected_draw(which, placed.as_ref(), scene)),
    );
    let drawn = report.picture.sprites.as_slice();
    assert_eq!(drawn, expected, "{id}: sprites");
}

#[test]
fn published_pictures_follow_compositing_order() {
    let file = load();
    let scene = file.scene;
    let state = ZebesState {
        pictures: EnumMap::<ZebesPicture, Option<PictureMotion>>::from_array(std::array::repeat(
            Some(PictureMotion::placed(point([0, 0]))),
        )),
        ..ZebesState::pending()
    };
    let expected = [6, 7, 8, 9, 10, 11, 12].map(SpritePictureRef);
    let drawn = |current: &ZebesScene| {
        scenes::zebes::report::publish(&state, current)
            .sprites
            .into_iter()
            .map(|sprite| sprite.picture)
            .collect::<Vec<SpritePictureRef>>()
    };
    assert_eq!(drawn(&scene), expected);
    let caption = scene.caption;
    let english_only = ZebesScene {
        caption: CaptionContent {
            japanese: None,
            ..caption
        },
        ..scene
    };
    let (_, english) = expected.split_last().expect("a Japanese caption picture");
    assert_eq!(drawn(&english_only), english);
}

fn sliding_state(zero: PictureMotion, before_subpixel: u16) -> ZebesState {
    let start = zero.position;
    let motion = PictureMotion {
        position: Pair {
            y: start.y.with_sub(before_subpixel),
            ..start
        },
        ..zero
    };
    ZebesState {
        stage: ZebesStage::Sliding,
        pictures: EnumMap::<ZebesPicture, Option<PictureMotion>>::from_fn(|kind| match kind {
            ZebesPicture::Planet => Some(motion),
            ZebesPicture::Stars(_) | ZebesPicture::English | ZebesPicture::Japanese => None,
        }),
        ..ZebesState::pending()
    }
}

#[test]
fn sliding_planet_publishes_signed_whole_pixel_anchor() {
    let file = load();
    let scene = file.scene;
    let planet = scene.planet.planet;
    let quarter_pixel = 16_384;
    let zero = PictureMotion::placed(point([planet.anchor.x, 0]));
    for (before_subpixel, expected_y) in [
        (quarter_pixel - 1, -1),
        (quarter_pixel + 1, 0),
        (quarter_pixel, 0),
    ] {
        let mut state = sliding_state(zero, before_subpixel);

        let report = scenes::zebes::step(
            &mut state,
            &scene,
            FrameAdvance::Finished {
                rules: Rules::PLANET_REFERENCE,
                subtitles: SubtitleChoice::EnglishOnly,
            },
        );
        let [sprite] = report
            .picture
            .sprites
            .as_array::<1>()
            .expect("expected just the sliding planet");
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

fn run(sample: ZebesScene, vector: &Vector) {
    let planet = sample.planet;
    let scene = ZebesScene {
        planet: PlanetPictures {
            last_field: vector.last_field.unwrap_or(planet.last_field),
            ..planet
        },
        ..sample
    };
    let rules = Rules {
        hold_frames: match &vector.rules {
            Some(adjusted) => Frames::new(adjusted.hold_frames).unwrap(),
            None => Rules::PLANET_REFERENCE.hold_frames,
        },
    };
    let subtitles = vector.subtitles.unwrap_or(SubtitleChoice::EnglishOnly);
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
    for vector in &file.vector {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        vector_file::check_source(&vector.id, &vector.source)
            .expect("the case source is recognized");
        run(file.scene, vector);
    }
}

struct Turn {
    stage: Stage,
    report: ZebesReport,
}

fn fly(subtitles: SubtitleChoice, rules: Rules) -> Vec<Turn> {
    let scene = load().scene;
    let start = Flying {
        state: ZebesState::pending(),
        turns: Vec::new(),
    };
    match (0..20_000).try_fold(start, |flying, _| flying.step(&scene, rules, subtitles)) {
        ControlFlow::Break(turns) | ControlFlow::Continue(Flying { turns, .. }) => turns,
    }
}

struct Flying {
    state: ZebesState,
    turns: Vec<Turn>,
}

impl Flying {
    fn step(
        self,
        scene: &ZebesScene,
        rules: Rules,
        subtitles: SubtitleChoice,
    ) -> ControlFlow<Vec<Turn>, Self> {
        let Self {
            mut state,
            mut turns,
        } = self;
        let report = scenes::zebes::step(
            &mut state,
            scene,
            FrameAdvance::Finished { rules, subtitles },
        );
        turns.push(Turn {
            stage: stage_fields(state.stage).stage,
            report,
        });
        if turns
            .iter()
            .rev()
            .take(3)
            .all(|turn| turn.stage == Stage::Complete)
        {
            ControlFlow::Break(turns)
        } else {
            ControlFlow::Continue(Self { state, turns })
        }
    }
}

#[test]
fn a_flight_is_seen_in_order_with_one_handoff_on_its_last_cut() {
    let turns = fly(SubtitleChoice::EnglishOnly, Rules::PLANET_REFERENCE);
    let order = [
        Stage::Revealing,
        Stage::Caption,
        Stage::Rightward,
        Stage::Banking,
        Stage::Leftward,
        Stage::Still,
        Stage::Sliding,
        Stage::Leaving,
        Stage::Complete,
    ];
    let stages = turns
        .chunk_by(|before, after| before.stage == after.stage)
        .filter_map(|run| run.first())
        .map(|turn| turn.stage)
        .collect::<Vec<Stage>>();
    assert_eq!(stages, order);
    let handoffs: Vec<usize> = turns
        .iter()
        .enumerate()
        .filter(|(_, turn)| turn.report.requests.handoff.is_some())
        .map(|(frame, _)| frame)
        .collect();
    let first_complete = turns
        .iter()
        .position(|turn| turn.stage == Stage::Complete)
        .unwrap();
    assert_eq!(handoffs, [first_complete]);
    let last = &turns.get(first_complete).expect("the complete turn").report;
    assert_eq!(last.picture.light, ScreenLight::BLACK);
    assert_eq!(last.picture.sprites.len(), 0);
    assert_eq!(last.picture.view, CinematicView::SpritesOnly);
    assert_eq!(last.picture.plane, transform(PlanePose::CLEARED));
}

#[test]
fn the_subtitle_shows_only_when_chosen() {
    let japanese = |subtitles| {
        let turns = fly(subtitles, Rules::PLANET_REFERENCE);
        let file = load();
        let scene = file.scene;
        let subtitle = scene.caption.japanese.unwrap().picture;
        turns
            .iter()
            .filter(|turn| has_sprite_of(&turn.report, subtitle))
            .count()
    };
    let file = load();
    let full_caption = file.scene.caption.holds.full_caption.get();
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
        let turns = fly(SubtitleChoice::EnglishOnly, rules);
        let still = turns
            .iter()
            .filter(|turn| turn.stage == Stage::Still)
            .count();
        assert_eq!(still, usize::from(frames), "hold of {frames}");
    }
}

const fn next_pack(scene: ZebesScene) -> ZebesScene {
    let ZebesScene { pages, planet, .. } = scene;
    let shipped_planet = planet.planet;
    ZebesScene {
        pages: DrawingPages {
            ship_origin: point([-17, 23]),
            ..pages
        },
        planet: PlanetPictures {
            planet: PlacedPicture {
                picture: SpritePictureRef(22),
                ..shipped_planet
            },
            ..planet
        },
        ..scene
    }
}

#[test]
fn a_borrowed_lag_cut_holds_the_picture_and_sends_nothing() {
    let file = load();
    let scene = file.scene;
    let mut state = ZebesState::pending();
    let subtitles = SubtitleChoice::WithJapanese;
    let next_pack = next_pack(scene);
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
