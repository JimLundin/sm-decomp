#![cfg(test)]

use core::fmt::Debug;
use core::num::Wrapping;
use std::collections::BTreeMap;

use enum_map::EnumMap;
use render::light::{FadeCount, Level, ScreenLight};
use render::{Colour, Palette};
use scenes::intro::state::{
    Baby, BabyScript, Caret, CaretScript, ClickTurn, ColourSet, EyesScript, FadeChannel,
    FadingColour, FadingColours, FightVisibility, Glow, Glows, Hold, IntroPaletteSlot, IntroStage,
    IntroState, PageScript, Pan, RoomTurnCheckpoint, Script, ScriptPlace, StageWait, TextPlace,
};
use scenes::intro::{
    AdvancePress, DiscoveryReply, DiscoveryRequest, Dissolve, DissolveSets, EncounterReplies,
    FightReply, FlashbackRequest, FrameInputs, IndexedColour, InterruptedIntroFrame, IntroContent,
    IntroEvent, IntroReport, LENT_EQUIPMENT, PictureLayout, RETURNED_EQUIPMENT, RoomTurnAwaited,
    Rules, ScenePicture, ScriptContext, TextTiles, begin_frame, step,
};
use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOffer, MusicHeard, MusicReply, MusicRequest, MusicWaiting};
use types::Pair;
use types::program::{At, Cursor, Frames, Program, Times};

const BABY_X: u16 = 112;
const FULL_LIGHT: u8 = Level::FULL.get();

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: vector_file::NonEmpty<Vector>,
    #[serde(rename = "timing_vector")]
    _timing: serde::de::IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    rules: Option<RulesPart>,
    phase: Option<Phase>,
    continues: Option<String>,
    before: Option<Part>,
    inputs: Option<Inputs>,
    after: Part,
    output: Option<Output>,
    absent_output: Option<Vec<OutputField>>,
    gone: Option<Vec<Gone>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Setup,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum OutputField {
    Discovery,
    SceneSelected,
    Picture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesPart {
    rhythm: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    stage: Option<IntroStage>,
    dissolve: Option<u16>,
    wait: Option<u16>,
    colours: Option<vector_file::Indexed<[[u16; 3]; 2]>>,
    pan: Option<u16>,
    height: Option<i16>,
    fight: Option<FightVisibility>,
    baby: Option<Placed<BabyScript>>,
    page: Option<Placed<PageScript>>,
    eyes: Option<Placed<EyesScript>>,
    caret: Option<Placed<CaretScript>>,
    glows: Option<Vec<[u16; 4]>>,
    click: Option<ClickTurn>,
    level: Option<u8>,
    screen: Option<ScreenRow>,
    count: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placed<S> {
    x: Option<u16>,
    y: Option<u16>,
    script: Option<S>,
    step: Option<At>,
    hold: Option<Frames>,
    count: Option<Times>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inputs {
    press: Option<AdvancePress>,
    track_waits: Option<MusicWaiting>,
    fight: Option<FightReply>,
    discovery: Option<DiscoveryReply>,
    scene: Option<Scene>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scene {
    scripts: Option<BTreeMap<ScriptKey, Script>>,
    sets: Option<Sets>,
    full: Option<vector_file::Indexed<[u16; 3]>>,
    caret_colours: Option<vector_file::Indexed<Colour>>,
    caret_home: Option<[u16; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sets {
    to_scene: Option<SetsOfDissolve>,
    to_text: Option<SetsOfDissolve>,
    into_fight: Option<SetsOfDissolve>,
    out_of_fight: Option<SetsOfDissolve>,
    text: Option<Vec<IntroPaletteSlot>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetsOfDissolve {
    dims: Vec<IntroPaletteSlot>,
    brightens: Vec<IntroPaletteSlot>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum TextClear {
    Cleared,
    Kept,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum CaretPublication {
    Shown,
    Hidden,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum EquipmentReport {
    Lent,
    Returned,
    ReturnNotOffered,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum FightLights {
    Begin,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    shown: Option<vector_file::Indexed<Colour>>,
    typed: Option<Vec<Typed>>,
    clicks: Option<usize>,
    text_clear: Option<TextClear>,
    caret: Option<CaretPublication>,
    equipment: Option<EquipmentReport>,
    music: Option<Vec<MusicRequest>>,
    encounter: Option<Encounter>,
    picture: Option<Picture>,
    fight_lights: Option<FightLights>,
    text_updates: Option<TextTiles>,
    discovery: Option<DiscoveryAsked>,
    scene_selected: Option<Selected>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Encounter {
    Start,
    End,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum DiscoveryAsked {
    Start,
    Finish,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Selected {
    Discovery,
    Delivery,
    Examination,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Picture {
    Blend,
    Fight,
    Scene,
    Text,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Typed {
    letter: char,
    column: u16,
    row: u16,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Gone {
    Baby,
    Page,
    Eyes,
    Caret,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum ScriptKey {
    Page1,
    Page2,
    Page3,
    Page4,
    Page5,
    Page6,
    Eyes,
    EyesSix,
    Baby,
    Delivery,
    CaretSteady,
    CaretBlink,
}

fn cursor<S>(placed: &Placed<S>) -> Cursor {
    Cursor {
        at: placed.step.expect("a script's step"),
        hold: placed.hold.expect("a script's hold"),
        counter: placed.count,
    }
}

fn glow([column, row, next, left]: [u16; 4]) -> Glow {
    Glow {
        at: TextPlace { column, row },
        next: ColourSet::new(u8::try_from(next).unwrap()).unwrap(),
        left,
    }
}

#[derive(Serialize)]
struct ColourWords {
    levels: [u16; 3],
    steps: [u16; 3],
}

impl ColourWords {
    const fn colour(&self) -> FadingColour {
        let [red, green, blue] = self.levels;
        let [red_step, green_step, blue_step] = self.steps;
        FadingColour {
            red: FadeChannel::from_words(red, red_step),
            green: FadeChannel::from_words(green, green_step),
            blue: FadeChannel::from_words(blue, blue_step),
        }
    }
}

fn colours(part: &Part) -> FadingColours {
    let FadingColours(black) = FadingColours::still_black();
    let mut colours = black;
    for (&key, &[levels, steps]) in part
        .colours
        .iter()
        .flat_map(|vector_file::Indexed(entries)| entries)
    {
        colours[key] = ColourWords { levels, steps }.colour();
    }
    FadingColours(colours)
}

fn placed_baby(baby: &Placed<BabyScript>) -> Baby {
    Baby {
        place: Pair {
            x: Wrapping(baby.x.unwrap_or(BABY_X)),
            y: Wrapping(baby.y.expect("the baby's y")),
        },
        script: ScriptPlace {
            script: baby.script.expect("a placed baby names its script"),
            cursor: cursor(baby),
        },
    }
}

fn placed_caret(caret: &Placed<CaretScript>) -> Caret {
    Caret {
        place: Pair {
            x: Wrapping(caret.x.expect("the caret's x")),
            y: Wrapping(caret.y.expect("the caret's y")),
        },
        script: ScriptPlace {
            script: caret.script.expect("a placed caret names its script"),
            cursor: cursor(caret),
        },
    }
}

fn build(part: &Part) -> IntroState {
    IntroState {
        stage: part.stage.expect("before names the stage"),
        wait: StageWait::new(part.wait.unwrap_or(0)).unwrap(),
        colours: colours(part),
        dissolve: part.dissolve.unwrap_or(0),
        pan: Pan::new(part.pan.unwrap_or(0)).unwrap(),
        height: part.height.unwrap_or(0),
        fight: part.fight.unwrap_or(FightVisibility::Hidden),
        baby: part.baby.as_ref().map(placed_baby),
        page: part.page.as_ref().map(|page| ScriptPlace {
            script: page.script.expect("a placed page names its script"),
            cursor: cursor(page),
        }),
        eyes: part.eyes.as_ref().map(|eyes| ScriptPlace {
            script: eyes.script.expect("a placed eyes names its script"),
            cursor: cursor(eyes),
        }),
        caret: part.caret.as_ref().map(placed_caret),
        glows: Glows::new(part.glows.iter().flatten().copied().map(glow).collect()).unwrap(),
        click: part.click.unwrap_or(ClickTurn::Off),
        brightness: part
            .screen
            .unwrap_or(ScreenRow::Shown)
            .at(Level::new(part.level.unwrap_or(FULL_LIGHT)).unwrap()),
        fade: FadeCount::new(part.count.unwrap_or(0)).unwrap(),
    }
}

fn no_sets() -> DissolveSets {
    DissolveSets {
        dims: Vec::new(),
        brightens: Vec::new(),
    }
}

fn sets(part: Option<&SetsOfDissolve>) -> DissolveSets {
    let Some(selected) = part else {
        return no_sets();
    };
    DissolveSets {
        dims: selected.dims.clone(),
        brightens: selected.brightens.clone(),
    }
}

fn scripted(scene: Option<&Scene>, key: ScriptKey) -> Script {
    match scene
        .and_then(|given| given.scripts.as_ref())
        .and_then(|scripts| scripts.get(&key))
    {
        Some(script) => script.clone(),
        None => Program(Vec::new()),
    }
}

const fn page_key(page: PageScript) -> ScriptKey {
    match page {
        PageScript::One => ScriptKey::Page1,
        PageScript::Two => ScriptKey::Page2,
        PageScript::Three => ScriptKey::Page3,
        PageScript::Four => ScriptKey::Page4,
        PageScript::Five => ScriptKey::Page5,
        PageScript::Six => ScriptKey::Page6,
    }
}

const fn eyes_key(eyes: EyesScript) -> ScriptKey {
    match eyes {
        EyesScript::Blinking => ScriptKey::Eyes,
        EyesScript::Staring => ScriptKey::EyesSix,
    }
}

const fn baby_key(baby: BabyScript) -> ScriptKey {
    match baby {
        BabyScript::Examination => ScriptKey::Baby,
        BabyScript::Delivery => ScriptKey::Delivery,
    }
}

const fn caret_key(caret: CaretScript) -> ScriptKey {
    match caret {
        CaretScript::Steady => ScriptKey::CaretSteady,
        CaretScript::Blinking => ScriptKey::CaretBlink,
    }
}

fn authored_sets(given: Option<&Sets>, kind: Dissolve) -> Option<&SetsOfDissolve> {
    given.and_then(|table| match kind {
        Dissolve::ToScene => table.to_scene.as_ref(),
        Dissolve::ToText => table.to_text.as_ref(),
        Dissolve::IntoFight => table.into_fight.as_ref(),
        Dissolve::OutOfFight => table.out_of_fight.as_ref(),
    })
}

fn full(scene: &Scene) -> Palette {
    let mut full = Palette::BLACK;
    for (&key, &channels) in scene
        .full
        .iter()
        .flat_map(|vector_file::Indexed(entries)| entries)
    {
        full.lay_from(usize::from(key), &[Colour::from_channels(channels)]);
    }
    full
}

fn content(scene: Option<&Scene>) -> IntroContent {
    let given = scene.and_then(|provided| provided.sets.as_ref());
    let caret_colours = scene
        .and_then(|provided| provided.caret_colours.as_ref())
        .iter()
        .flat_map(|vector_file::Indexed(rows)| rows)
        .map(|(&index, &colour)| IndexedColour { index, colour })
        .collect();
    let [x, y] = scene
        .and_then(|provided| provided.caret_home)
        .unwrap_or_default();
    IntroContent {
        pages: EnumMap::from_fn(|page| scripted(scene, page_key(page))),
        eyes: EnumMap::from_fn(|eyes| scripted(scene, eyes_key(eyes))),
        baby: EnumMap::from_fn(|baby| scripted(scene, baby_key(baby))),
        caret: EnumMap::from_fn(|caret| scripted(scene, caret_key(caret))),
        full: match scene {
            Some(provided) => full(provided),
            None => Palette::BLACK,
        },
        sets: EnumMap::from_fn(|kind| sets(authored_sets(given, kind))),
        text: given.and_then(|sets| sets.text.clone()).unwrap_or_default(),
        caret_colours,
        caret_home: Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        },
    }
}

#[derive(Default)]
struct Failures {
    found: Vec<String>,
}

impl Failures {
    fn check<T: PartialEq + Debug + Copy>(&mut self, what: &str, expected: Option<T>, actual: T) {
        if let Some(wanted) = expected.filter(|&wanted| wanted != actual) {
            self.found
                .push(format!("{what}: expected {wanted:?}, got {actual:?}"));
        }
    }

    fn missing(&mut self, what: &str) {
        self.found.push(format!("{what}: expected there, absent"));
    }

    fn script<S>(&mut self, what: &str, expected: &Placed<S>, actual: Cursor) {
        self.check(&format!("{what} step"), expected.step, actual.at);
        self.check(&format!("{what} hold"), expected.hold, actual.hold);
        self.check(
            &format!("{what} count"),
            Some(expected.count),
            actual.counter,
        );
    }
}

fn check_scripts(failures: &mut Failures, after: &Part, state: &IntroState) {
    if let Some(expected) = &after.baby {
        match state.baby {
            Some(baby) => {
                failures.check("baby x", expected.x.map(Wrapping), baby.place.x);
                failures.check("baby y", expected.y.map(Wrapping), baby.place.y);
                let script = expected.script;
                failures.check("baby script", script, baby.script.script);
                failures.script("baby", expected, baby.script.cursor);
            }
            None => failures.missing("baby"),
        }
    }
    if let Some(expected) = &after.page {
        match state.page {
            Some(page) => {
                let script = expected.script;
                failures.check("page script", script, page.script);
                failures.script("page", expected, page.cursor);
            }
            None => failures.missing("page"),
        }
    }
    if let Some(expected) = &after.eyes {
        match state.eyes {
            Some(eyes) => {
                let script = expected.script;
                failures.check("eyes script", script, eyes.script);
                failures.script("eyes", expected, eyes.cursor);
            }
            None => failures.missing("eyes"),
        }
    }
}

fn check_caret(failures: &mut Failures, after: &Part, state: &IntroState) {
    if let Some(expected) = &after.caret {
        match state.caret {
            None => failures.missing("caret"),
            Some(caret) => check_caret_place(failures, expected, caret),
        }
    }
}

fn check_caret_place(failures: &mut Failures, expected: &Placed<CaretScript>, caret: Caret) {
    failures.check("caret x", expected.x.map(Wrapping), caret.place.x);
    failures.check("caret y", expected.y.map(Wrapping), caret.place.y);
    let script = expected.script;
    failures.check("caret script", script, caret.script.script);
    failures.script("caret", expected, caret.script.cursor);
}

fn check_colours(failures: &mut Failures, after: &Part, state: &IntroState) {
    let FadingColours(colours) = &state.colours;
    for (&key, &[levels, steps]) in after
        .colours
        .iter()
        .flat_map(|vector_file::Indexed(entries)| entries)
    {
        let colour = colours[key];
        failures.check(
            &format!("colour {key} levels"),
            Some(levels),
            colour.levels(),
        );
        failures.check(&format!("colour {key} steps"), Some(steps), colour.steps());
    }
}

fn check_after(failures: &mut Failures, after: &Part, state: &IntroState) {
    failures.check("stage", after.stage, state.stage);
    failures.check("dissolve", after.dissolve, state.dissolve);
    failures.check("pan", after.pan, state.pan.px());
    failures.check("wait", after.wait, state.wait.frames());
    failures.check("height", after.height, state.height);
    failures.check("fight visible", after.fight, state.fight);
    check_colours(failures, after, state);
    check_scripts(failures, after, state);
    check_caret(failures, after, state);
    let glows: Option<Vec<Glow>> =
        (after.glows.as_ref()).map(|glows| glows.iter().copied().map(glow).collect());
    failures.check("glows", glows.as_deref(), state.glows.as_slice());
    failures.check("click", after.click, state.click);
    let level = after.level.map(|level| Level::new(level).unwrap());
    failures.check("level", level, state.brightness.level());
    failures.check("screen", after.screen, ScreenRow::of(state.brightness));
    failures.check("fade count", after.count, state.fade.get());
}

fn check_gone(failures: &mut Failures, gone: &[Gone], state: &IntroState) {
    for part in gone {
        match part {
            Gone::Baby => failures.check("baby gone", Some(None), state.baby),
            Gone::Page => failures.check("page gone", Some(None), state.page),
            Gone::Eyes => failures.check("eyes gone", Some(None), state.eyes),
            Gone::Caret => failures.check("caret gone", Some(None), state.caret),
        }
    }
}

fn check_shown(
    failures: &mut Failures,
    shown: &vector_file::Indexed<Colour>,
    report: &IntroReport,
) {
    let vector_file::Indexed(entries) = shown;
    if entries.is_empty() {
        failures.check("colours taken", Some(0), report.colours.iter().len());
    } else {
        match &report.colours {
            None => failures.missing("colours shown"),
            Some(palette) => check_shown_palette(failures, shown, palette),
        }
    }
}

fn check_shown_palette(
    failures: &mut Failures,
    shown: &vector_file::Indexed<Colour>,
    palette: &Palette,
) {
    let vector_file::Indexed(entries) = shown;
    let Palette(slots) = palette;
    for (&key, &colour) in entries {
        let actual = slots
            .get(usize::from(key))
            .copied()
            .expect("a listed palette slot");
        failures.check(&format!("shown {key}"), Some(colour), actual);
    }
}

fn has_intro_event(report: &IntroReport, event: IntroEvent) -> bool {
    report.events.contains(&event)
}

const fn effect_offer(event: IntroEvent) -> Option<EffectOffer> {
    match event {
        IntroEvent::Effect(offer) => Some(offer),
        IntroEvent::TextCleared
        | IntroEvent::EquipmentSet(_)
        | IntroEvent::Flashback(_)
        | IntroEvent::Discovery(_)
        | IntroEvent::PictureSelected(_)
        | IntroEvent::FlashingLightsBegin
        | IntroEvent::Layout(_)
        | IntroEvent::TextUpdates(_) => None,
    }
}

fn typed(report: &IntroReport) -> Vec<Typed> {
    report
        .typed
        .iter()
        .map(|letter| Typed {
            letter: letter.glyph,
            column: letter.at.column,
            row: letter.at.row,
        })
        .collect()
}

fn equipment(expected: EquipmentReport, report: &IntroReport) -> Option<EquipmentReport> {
    match expected {
        EquipmentReport::Lent
            if has_intro_event(report, IntroEvent::EquipmentSet(LENT_EQUIPMENT)) =>
        {
            Some(EquipmentReport::Lent)
        }
        EquipmentReport::Returned | EquipmentReport::ReturnNotOffered => Some(
            if has_intro_event(report, IntroEvent::EquipmentSet(RETURNED_EQUIPMENT)) {
                EquipmentReport::Returned
            } else {
                EquipmentReport::ReturnNotOffered
            },
        ),
        EquipmentReport::Lent => None,
    }
}

fn check_output(
    failures: &mut Failures,
    output: &Output,
    report: &IntroReport,
    publications: &Publications,
) {
    if let Some(shown) = &output.shown {
        check_shown(failures, shown, report);
    }
    failures.check("typed", output.typed.as_ref(), &typed(report));
    let clicks: Vec<EffectOffer> = report
        .events
        .iter()
        .copied()
        .filter_map(effect_offer)
        .collect();
    for &offer in &clicks {
        assert_eq!(offer, EffectOffer::usual(CueId::IntroClick));
    }
    failures.check("clicks", output.clicks, clicks.len());
    let text_clear = if has_intro_event(report, IntroEvent::TextCleared) {
        TextClear::Cleared
    } else {
        TextClear::Kept
    };
    failures.check("text_clear", output.text_clear, text_clear);
    let caret = match &report.caret {
        Some(_) => CaretPublication::Shown,
        None => CaretPublication::Hidden,
    };
    failures.check("caret", output.caret, caret);
    if let Some(expected) = output.equipment {
        let actual = equipment(expected, report);
        failures.check("equipment", Some(Some(expected)), actual);
    }
    failures.check("music", output.music.as_ref(), &report.music);
    publications.check(failures, output, report);
}

impl Encounter {
    const fn request(self) -> FlashbackRequest {
        match self {
            Self::Start => FlashbackRequest::StartZebesFight,
            Self::End => FlashbackRequest::HideFightActors,
        }
    }
}

impl Picture {
    const fn layout(self) -> PictureLayout {
        match self {
            Self::Blend => PictureLayout::SplitBlend,
            Self::Fight => PictureLayout::PlainFight,
            Self::Scene => PictureLayout::PlainScene,
            Self::Text => PictureLayout::PlainText,
        }
    }
}

impl DiscoveryAsked {
    const fn request(self) -> DiscoveryRequest {
        match self {
            Self::Start => DiscoveryRequest::StartDiscovery,
            Self::Finish => DiscoveryRequest::FinishDiscovery,
        }
    }
}

impl Selected {
    const fn picture(self) -> ScenePicture {
        match self {
            Self::Discovery => ScenePicture::Discovery,
            Self::Delivery => ScenePicture::Delivery,
            Self::Examination => ScenePicture::Examination,
        }
    }
}

#[derive(Default)]
struct Publications {
    encounters: Vec<FlashbackRequest>,
    layouts: Vec<PictureLayout>,
    discoveries: Vec<DiscoveryRequest>,
    selections: Vec<ScenePicture>,
    first_text_update: Option<TextTiles>,
}

impl Publications {
    fn observe(events: &[IntroEvent]) -> Self {
        let mut seen = Self::default();
        for &event in events {
            seen.observe_event(event);
        }
        seen
    }

    fn observe_event(&mut self, event: IntroEvent) {
        match event {
            IntroEvent::Flashback(request) => self.encounters.push(request),
            IntroEvent::Layout(layout) => self.layouts.push(layout),
            IntroEvent::Discovery(request) => self.discoveries.push(request),
            IntroEvent::PictureSelected(picture) => self.selections.push(picture),
            IntroEvent::TextUpdates(tiles) => {
                let _ = self.first_text_update.get_or_insert(tiles);
            }
            IntroEvent::TextCleared
            | IntroEvent::Effect(_)
            | IntroEvent::EquipmentSet(_)
            | IntroEvent::FlashingLightsBegin => {}
        }
    }

    fn check(&self, failures: &mut Failures, output: &Output, report: &IntroReport) {
        failures.check(
            "encounter",
            output
                .encounter
                .map(Encounter::request)
                .as_ref()
                .map(core::slice::from_ref),
            self.encounters.as_slice(),
        );
        failures.check(
            "picture",
            output
                .picture
                .map(Picture::layout)
                .as_ref()
                .map(core::slice::from_ref),
            self.layouts.as_slice(),
        );
        self.check_asked(failures, output);
        let lights = if has_intro_event(report, IntroEvent::FlashingLightsBegin) {
            Some(FightLights::Begin)
        } else {
            None
        };
        failures.check("fight lights", output.fight_lights.map(Some), lights);
        failures.check(
            "text updates",
            output.text_updates.map(Some),
            self.first_text_update,
        );
    }

    fn check_asked(&self, failures: &mut Failures, output: &Output) {
        failures.check(
            "discovery",
            output
                .discovery
                .map(DiscoveryAsked::request)
                .as_ref()
                .map(core::slice::from_ref),
            self.discoveries.as_slice(),
        );
        failures.check(
            "scene selected",
            output
                .scene_selected
                .map(Selected::picture)
                .as_ref()
                .map(core::slice::from_ref),
            self.selections.as_slice(),
        );
    }

    fn check_absent(&self, failures: &mut Failures, absent: &[OutputField]) {
        for field in absent {
            match field {
                OutputField::Discovery => failures.check(
                    "discovery absent",
                    Some(None),
                    self.discoveries.first().copied().map(IntroEvent::Discovery),
                ),
                OutputField::SceneSelected => failures.check(
                    "scene selected absent",
                    Some(None),
                    self.selections
                        .first()
                        .copied()
                        .map(IntroEvent::PictureSelected),
                ),
                OutputField::Picture => failures.check(
                    "picture absent",
                    Some(None),
                    self.layouts.first().copied().map(IntroEvent::Layout),
                ),
            }
        }
    }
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

fn rules(vector: &Vector) -> Rules {
    let Some(rules) = &vector.rules else {
        return Rules::REFERENCE;
    };
    Rules {
        rhythm: FadeCount::new(rules.rhythm).unwrap(),
    }
}

fn frame_inputs(inputs: Option<&Inputs>) -> FrameInputs {
    FrameInputs {
        pressed: inputs
            .and_then(|given| given.press)
            .unwrap_or(AdvancePress::None),
        music: MusicReply {
            waiting: inputs
                .and_then(|given| given.track_waits)
                .unwrap_or(MusicWaiting::Ready),
            set: None,
            track: MusicHeard::Silence,
        },
        encounters: EncounterReplies {
            fight: inputs
                .and_then(|given| given.fight)
                .unwrap_or(FightReply::Fighting),
            discovery: inputs
                .and_then(|given| given.discovery)
                .unwrap_or(DiscoveryReply::Playing),
        },
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCut {
    state: IntroState,
    turn: RoomTurnCheckpoint,
}

fn save(state: IntroState, turn: &RoomTurnAwaited) -> String {
    let saved = SavedCut {
        state,
        turn: turn.checkpoint(),
    };
    toml::to_string(&saved).expect("the cut saves")
}

struct RestoredCut {
    state: IntroState,
    turn: RoomTurnAwaited,
}

fn load(saved: &str) -> RestoredCut {
    let restored: SavedCut = toml::from_str(saved).expect("the saved cut reads");
    RestoredCut {
        state: restored.state,
        turn: RoomTurnAwaited::restore(restored.turn),
    }
}

#[test]
fn intro_quantities_keep_their_saved_bounds_and_expired_wait() {
    #[derive(Serialize, Deserialize)]
    struct SavedQuantities {
        pan: Pan,
        colours: ColourSet,
        wait: StageWait,
    }

    let advance = StageWait::ZERO.counted_down();
    let wait = advance.wait;
    assert_eq!(wait, StageWait::ExpiredFromZero);
    assert_eq!(advance.hold, Hold::RanOut);
    let expired = wait.counted_down();
    assert_eq!((expired.wait, expired.hold), (wait, Hold::RanOut));
    assert_eq!(StageWait::new(65_535), Some(wait));
    assert_ne!(
        StageWait::new(32_768),
        None,
        "StageWait::new(32_768) must not be None"
    );
    assert_eq!(StageWait::new(32_769), None);
    assert_eq!(Pan::AT_REST.narrower(), None);
    assert_eq!(Pan::WIDEST.narrower().map(Pan::px), Some(31));
    assert_eq!(Pan::new(33), None);
    let colours = ColourSet::new(3).unwrap();
    assert_eq!(ColourSet::FIRST.after().map(ColourSet::number), Some(1));
    assert_eq!(colours.after(), None);
    assert_eq!(ColourSet::new(4), None);
    let text = "pan = 32\ncolours = 3\nwait = 65535\n";
    let saved: SavedQuantities = toml::from_str(text).unwrap();
    assert_eq!(saved.pan, Pan::WIDEST);
    assert_eq!(saved.colours, colours);
    assert_eq!(saved.wait, wait);
    assert_eq!(toml::to_string(&saved).unwrap(), text);
}

fn index_words(index: u8) -> ColourWords {
    let low = u16::from(index);
    ColourWords {
        levels: [low, low | 0x0100, low | 0x8000],
        steps: [0, low | 0x1000, u16::MAX],
    }
}

fn index_colour(index: u8) -> FadingColour {
    index_words(index).colour()
}

#[test]
fn intro_colours_cover_each_byte_index_and_serialize_in_array_order() {
    #[derive(Serialize, Deserialize)]
    struct Saved<T> {
        colours: T,
    }

    let colours = FadingColours(EnumMap::from_fn(index_colour));
    let ordered: Vec<ColourWords> = (0..=u8::MAX).map(index_words).collect();
    let actual = toml::to_string(&Saved { colours: &colours }).unwrap();
    let expected = toml::to_string(&Saved { colours: &ordered }).unwrap();
    assert_eq!(actual, expected);
    let decoded: Saved<FadingColours> = toml::from_str(&expected).unwrap();
    assert_eq!(decoded.colours, colours);
}

struct Checkpoint {
    saved: String,
    scene: IntroContent,
    rules: Rules,
    frame: FrameInputs,
    whole: IntroState,
}

fn check_vector(
    failures: &mut Failures,
    vector: &Vector,
    state: &IntroState,
    report: &IntroReport,
) {
    check_after(failures, &vector.after, state);
    check_gone(failures, vector.gone.as_deref().unwrap_or_default(), state);
    let publications = Publications::observe(&report.events);
    if let Some(output) = &vector.output {
        check_output(failures, output, report, &publications);
    }
    publications.check_absent(
        failures,
        vector.absent_output.as_deref().unwrap_or_default(),
    );
}

#[derive(Default)]
struct Checkpoints {
    waiting: BTreeMap<String, Checkpoint>,
}

impl Checkpoints {
    fn take(&mut self, setup: &str) -> Option<Checkpoint> {
        self.waiting.remove(setup)
    }

    fn save(&mut self, id: String, cut: Checkpoint) {
        let _ = self.waiting.insert(id, cut);
    }

    fn is_waiting(&self, id: &str) -> bool {
        self.waiting.contains_key(id)
    }
}

fn run(vector: &Vector, checkpoints: &mut Checkpoints) -> Vec<String> {
    match vector
        .continues
        .as_ref()
        .map(|setup| checkpoints.take(setup))
    {
        Some(Some(cut)) => resumed(vector, &cut),
        Some(None) => missing_checkpoint(),
        None => run_fresh(vector, checkpoints),
    }
}

fn missing_checkpoint() -> Vec<String> {
    let mut failures = Failures::default();
    failures.missing("the checkpoint it continues");
    failures.found
}

fn resumed(vector: &Vector, cut: &Checkpoint) -> Vec<String> {
    let mut failures = Failures::default();
    let RestoredCut { mut state, turn } = load(&cut.saved);
    let report = turn.resume(
        &mut state,
        ScriptContext {
            content: &cut.scene,
            rules: cut.rules,
        },
        cut.frame.encounters,
    );
    failures.check("resumed frame's state", Some(&cut.whole), &state);
    check_vector(&mut failures, vector, &state, &report);
    failures.found
}

fn checked_save(failures: &mut Failures, state: &IntroState, turn: &RoomTurnAwaited) -> String {
    let saved = save(state.clone(), turn);
    let RestoredCut {
        state: restored_state,
        turn: restored_turn,
    } = &load(&saved);
    failures.check("restored state", Some(state), restored_state);
    failures.check("restored turn", Some(turn), restored_turn);
    saved
}

fn reloaded_frame(before: &Part, frame: &FrameInputs, script: ScriptContext<'_>) -> IntroState {
    let mut restored_state = build(before);
    let InterruptedIntroFrame { turn, .. } =
        begin_frame(&mut restored_state, frame.pressed, &frame.music, script).interrupt();
    let RestoredCut {
        state: mut reloaded,
        turn: resumed,
    } = load(&save(restored_state, &turn));
    let _ = resumed.resume(&mut reloaded, script, frame.encounters);
    reloaded
}

fn vector_content(vector: &Vector) -> IntroContent {
    content(
        vector
            .inputs
            .as_ref()
            .and_then(|inputs| inputs.scene.as_ref()),
    )
}

fn run_fresh(vector: &Vector, checkpoints: &mut Checkpoints) -> Vec<String> {
    let mut failures = Failures::default();
    let before = vector.before.as_ref().expect("a vector builds its state");
    let mut state = build(before);
    let frame = frame_inputs(vector.inputs.as_ref());
    let scene = vector_content(vector);
    let rules = rules(vector);
    let mut split_state = state.clone();
    let report = step(&mut state, &frame, &scene, rules);
    let script = ScriptContext {
        content: &scene,
        rules,
    };
    let split = begin_frame(&mut split_state, frame.pressed, &frame.music, script);
    if vector.phase == Some(Phase::Setup) {
        let InterruptedIntroFrame {
            report: interrupted_report,
            turn,
        } = split.interrupt();
        check_vector(&mut failures, vector, &split_state, &interrupted_report);
        let saved = checked_save(&mut failures, &split_state, &turn);
        let cut = Checkpoint {
            saved,
            scene,
            rules,
            frame,
            whole: state,
        };
        checkpoints.save(vector.id.clone(), cut);
    } else {
        let split_report = split.finish(frame.encounters);
        failures.check("two-part frame's state", Some(&state), &split_state);
        failures.check("two-part frame's report", Some(&report), &split_report);
        let reloaded = reloaded_frame(before, &frame, script);
        failures.check("restored frame's state", Some(&state), &reloaded);
        check_vector(&mut failures, vector, &state, &report);
    }
    failures.found
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    let file: VectorFile = vector_file::load("screens-intro").expect("the vector file reads");
    file.vector
}

struct IntroVectorResult {
    id: String,
    differences: Vec<String>,
}

#[test]
fn every_vector_passes() {
    let mut checkpoints = Checkpoints::default();
    let results: Vec<IntroVectorResult> = vectors()
        .into_iter()
        .map(|vector| vector_result(vector, &mut checkpoints))
        .collect();
    let _ = vector_file::check_cases(
        results
            .into_iter()
            .map(|result| continued_case(result, &checkpoints)),
    )
    .expect("every vector case passes");
}

fn vector_result(vector: Vector, checkpoints: &mut Checkpoints) -> IntroVectorResult {
    let differences = run(&vector, checkpoints);
    IntroVectorResult {
        id: vector.id,
        differences,
    }
}

fn continued_case(result: IntroVectorResult, checkpoints: &Checkpoints) -> Result<(), String> {
    let IntroVectorResult { id, differences } = result;
    let unfinished = if checkpoints.is_waiting(&id) {
        Some("setup was never continued".to_owned())
    } else {
        None
    };
    let found: Vec<String> = differences.into_iter().chain(unfinished).collect();
    vector_file::case_result(&id, &found)
}
