pub(crate) mod program;

use core::fmt;

use actors::bosses::ridley::outcome::CeresDefeat;
use actors::population::stage::Stage;
use actors::warning::picture::{
    PositionedGlyph, WarningArtUpdate, WarningColourPair, WarningColourWrite, WarningContent,
    WarningForeground, WarningPalette, WarningSheet,
};
use actors::warning::state::{
    HeadingHold, WARNING_GLOW_LOOKS, WarningArtProgress, WarningPhase, WarningState,
    WarningTypingProgress,
};
use actors::warning::text::{
    WarningEnglishCell, WarningEnglishProgram, WarningSubtitle, WarningTerminalRest,
};
use actors::warning::{
    CountdownStart, EscapeActivation, WarningEffects, WarningInputs, WarningStroke,
};
use render::Colour;
use serde::Deserialize;
use sound::{MusicAdmission, MusicChange, MusicPasses, MusicRequest, MusicTrack};
use types::options::Language;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, clip};
use types::{Look, Pair, Picture};

#[derive(Clone, Copy, Deserialize)]
pub(crate) enum WarningLanguage {
    English,
    JapaneseSubtitle,
}

impl WarningLanguage {
    pub(crate) const fn language(self) -> Language {
        match self {
            Self::English => Language::English,
            Self::JapaneseSubtitle => Language::Japanese,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PhaseName {
    WarningReady,
    SettingArt,
    Heading,
    SubtitleWait,
    Typing,
    EscapeReady,
    Escape,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WarningRow {
    phase: PhaseName,
    glow: u8,
    loaded: Option<usize>,
    left: Option<u16>,
    consumed: Option<usize>,
    wait: Option<u16>,
    beat: Option<StrokeBeat>,
    typing: Option<TypingProgress>,
}

impl WarningRow {
    fn build(
        &self,
        content: &WarningContent<'_, Art>,
        lettering: &CompactLettering,
    ) -> WarningState {
        let phase = self.restored_phase(content);
        let state = WarningState {
            phase,
            glow: Cursor {
                at: At::On(StepIndex(usize::from(self.glow))),
                ..clip::START
            },
        };
        assert_eq!(
            Some(state).filter(|&saved| content.can_accept(saved)),
            Some(state)
        );
        assert_eq!(
            self,
            &Self::record(state, lettering),
            "only fields of the restored phase belong in the row"
        );
        state
    }

    fn restored_phase(&self, content: &WarningContent<'_, Art>) -> WarningPhase {
        match self.phase {
            PhaseName::WarningReady => WarningPhase::WarningReady,
            PhaseName::SettingArt => WarningPhase::SettingArt(
                WarningArtProgress::new(self.loaded.unwrap(), content.schedule.len()).unwrap(),
            ),
            PhaseName::Heading => WarningPhase::Heading(
                HeadingHold::new(u8::try_from(self.left.unwrap()).unwrap()).unwrap(),
            ),
            PhaseName::SubtitleWait => WarningPhase::SubtitleWait {
                subtitle: Cursor {
                    hold: Frames::new(self.left.unwrap()).unwrap(),
                    ..content.subtitle.unwrap().start()
                },
                english: self.english_cursor(),
            },
            PhaseName::Typing => WarningPhase::Typing(self.typing_progress()),
            PhaseName::EscapeReady => WarningPhase::EscapeReady,
            PhaseName::Escape => WarningPhase::Escape,
        }
    }

    fn typing_progress(&self) -> WarningTypingProgress {
        match self.typing {
            Some(TypingProgress::EarlyEnd) => WarningTypingProgress::EarlyEnd(
                WarningTerminalRest::new(self.wait.unwrap()).unwrap(),
            ),
            Some(TypingProgress::Running) | None => {
                WarningTypingProgress::Running(self.english_cursor())
            }
        }
    }

    fn english_cursor(&self) -> Cursor {
        let consumed = self.consumed.unwrap();
        let Some(last) = consumed.checked_sub(1) else {
            return clip::START;
        };
        Cursor {
            at: At::On(StepIndex(last)),
            hold: Frames::new(self.wait.unwrap().checked_add(1).unwrap()).unwrap(),
            counter: None,
        }
    }

    fn blank(state: WarningState) -> Self {
        let index = match state.glow.at {
            At::On(StepIndex(index)) => Some(index),
            At::Before(_) => None,
        }
        .unwrap();
        Self {
            phase: PhaseName::WarningReady,
            glow: u8::try_from(index).unwrap(),
            loaded: None,
            left: None,
            consumed: None,
            wait: None,
            beat: None,
            typing: None,
        }
    }

    const fn named(self, phase: PhaseName) -> Self {
        Self { phase, ..self }
    }

    fn early_end(self, rest: WarningTerminalRest, lettering: &CompactLettering) -> Self {
        Self {
            phase: PhaseName::Typing,
            consumed: Some(lettering.english.cells().steps().len().saturating_sub(1)),
            wait: Some(rest.get()),
            beat: lettering.silent_after.last().copied(),
            typing: Some(TypingProgress::EarlyEnd),
            ..self
        }
    }

    fn record(state: WarningState, lettering: &CompactLettering) -> Self {
        let blank = Self::blank(state);
        match state.phase {
            WarningPhase::WarningReady => blank,
            WarningPhase::SettingArt(progress) => Self {
                phase: PhaseName::SettingArt,
                loaded: Some(progress.get()),
                ..blank
            },
            WarningPhase::Heading(left) => Self {
                phase: PhaseName::Heading,
                left: Some(u16::from(left.get())),
                ..blank
            },
            WarningPhase::SubtitleWait { subtitle, english } => {
                let left = Some(subtitle.hold.get());
                Self {
                    phase: PhaseName::SubtitleWait,
                    left,
                    ..blank
                }
                .with_english(english, lettering)
            }
            WarningPhase::Typing(WarningTypingProgress::Running(english)) => blank
                .named(PhaseName::Typing)
                .with_english(english, lettering),
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => {
                blank.early_end(rest, lettering)
            }
            WarningPhase::EscapeReady => blank.named(PhaseName::EscapeReady),
            WarningPhase::Escape => blank.named(PhaseName::Escape),
        }
    }

    fn with_english(self, cursor: Cursor, lettering: &CompactLettering) -> Self {
        let CellProgress { consumed, hold } = cell_progress(cursor);
        Self {
            consumed: Some(consumed),
            wait: Some(hold.saturating_sub(1)),
            beat: Some(
                lettering
                    .silent_after
                    .get(consumed)
                    .copied()
                    .expect("a stroke beat follows each consumed cell"),
            ),
            ..self
        }
    }
}

struct CellProgress {
    consumed: usize,
    hold: u16,
}

fn cell_progress(cursor: Cursor) -> CellProgress {
    match cursor.at {
        At::Before(_) => CellProgress {
            consumed: 0,
            hold: 0,
        },
        At::On(step) => {
            let StepIndex(consumed) = step.next();
            CellProgress {
                consumed,
                hold: cursor.hold.get(),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
struct GlyphRow {
    x: u16,
    y: u16,
    name: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum EnglishCellRow {
    Letter(u16, u16, String),
    Blank(u16, u16),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
enum EscapeStageRow {
    Escape,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WarningEffectsRow {
    colour_copy: Option<Vec<[u8; 4]>>,
    art: Option<Vec<String>>,
    heading: Option<TextWrite>,
    subtitle: Option<TextWrite>,
    glyph: Option<GlyphRow>,
    glow_palette: Option<u8>,
    music_delay: Option<u16>,
    music_track: Option<String>,
    defeat_area: Option<types::Area>,
    stroke: Option<StrokeOffer>,
    stage: Option<EscapeStageRow>,
    pub(crate) defeat: Option<CeresDefeat>,
    countdown: Option<[u8; 2]>,
}

impl WarningEffectsRow {
    pub(crate) fn expand_reference(&mut self) {
        if self.music_delay.is_some() && self.music_track.is_none() {
            self.music_track = Some(MusicTrack::ESCAPE.name().to_owned());
        }
        if self.defeat.is_some() && self.defeat_area.is_none() {
            self.defeat_area = Some(types::Area::Ceres);
        }
    }
}

#[test]
fn companion_fields_require_observed_reference_values() {
    for actual in [
        WarningEffectsRow {
            music_delay: Some(8),
            ..Default::default()
        },
        WarningEffectsRow {
            defeat: Some(CeresDefeat::MainBoss),
            ..Default::default()
        },
    ] {
        let mut expected = actual.clone();
        expected.expand_reference();
        assert_ne!(actual, expected);
    }
}

pub(crate) const fn foreground() -> WarningForeground {
    WarningForeground {
        palette_zero: WarningColourPair {
            slot_one: Colour::new(1).unwrap(),
            slot_three: Colour::new(3).unwrap(),
        },
        palette_one: WarningColourPair {
            slot_one: Colour::new(11).unwrap(),
            slot_three: Colour::new(13).unwrap(),
        },
    }
}

pub(crate) fn look(index: usize) -> Look {
    Look::unflipped(Picture::new(u16::try_from(index).unwrap()).unwrap())
}

const REFERENCE_REST: WarningTerminalRest = WarningTerminalRest::new(2).unwrap();
const REFERENCE_SUBTITLE_DELAY: Frames = Frames::of::<32>();

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WarningReference {
    pub text: Vec<EnglishCellRow>,
}

pub(crate) struct CompactLettering {
    pub(crate) english: WarningEnglishProgram,
    glyph_names: Vec<String>,
    silent_after: Vec<StrokeBeat>,
}

struct Lettering {
    glyph_names: Vec<String>,
    silent_after: Vec<StrokeBeat>,
    cells: Vec<Step<clip::Clip<WarningEnglishCell>>>,
}

impl Lettering {
    fn with_row(mut self, index: usize, row: &EnglishCellRow) -> Self {
        let cell = row.cell();
        let shows = match row.name() {
            None => WarningEnglishCell::Blank(cell),
            Some(name) => {
                let glyph = look(self.glyph_names.len());
                let stroke = alternating_stroke(self.glyph_names.len());
                self.glyph_names.push(name.clone());
                WarningEnglishCell::Letter {
                    glyph: PositionedGlyph { cell, glyph },
                    stroke,
                }
            }
        };
        self.silent_after
            .push(match alternating_stroke(self.glyph_names.len()) {
                WarningStroke::Offered => StrokeBeat::Audible,
                WarningStroke::Silent => StrokeBeat::Silent,
            });
        let hold = if index == 0 {
            Frames::ONE
        } else {
            Frames::of::<3>()
        };
        self.cells.push(clip::show(shows, hold));
        self
    }
}

impl EnglishCellRow {
    const fn cell(&self) -> Pair<u16> {
        match self {
            &(Self::Letter(x, y, _) | Self::Blank(x, y)) => Pair { x, y },
        }
    }

    const fn name(&self) -> Option<&String> {
        match self {
            Self::Letter(_, _, name) => Some(name),
            Self::Blank(..) => None,
        }
    }
}

pub(crate) fn english_cells(rows: &[EnglishCellRow]) -> CompactLettering {
    let start = Lettering {
        glyph_names: Vec::new(),
        silent_after: Vec::from([StrokeBeat::Silent]),
        cells: Vec::new(),
    };
    let Lettering {
        glyph_names,
        silent_after,
        cells,
    } = rows
        .iter()
        .enumerate()
        .fold(start, |acc, (index, row)| acc.with_row(index, row));
    let ended = cells.into_iter().chain([Step::End]).collect();
    let english = WarningEnglishProgram::new(Program(ended), REFERENCE_REST).unwrap();
    assert_eq!(
        WarningEnglishProgram::new(english.cells().clone(), english.terminal_rest())
            .as_ref()
            .ok(),
        Some(&english)
    );
    CompactLettering {
        english,
        glyph_names,
        silent_after,
    }
}

const fn alternating_stroke(printed: usize) -> WarningStroke {
    if printed.is_multiple_of(2) {
        WarningStroke::Silent
    } else {
        WarningStroke::Offered
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) enum Art {
    SpriteA,
    SpriteB,
    BackgroundA,
    BackgroundB,
    DoorA,
}

impl Art {
    const fn label(&self) -> &str {
        match self {
            Self::SpriteA => "SpriteA",
            Self::SpriteB => "SpriteB",
            Self::BackgroundA => "BackgroundA",
            Self::BackgroundB => "BackgroundB",
            Self::DoorA => "DoorA",
        }
    }
}

impl fmt::Debug for Art {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.label(), formatter)
    }
}

pub(crate) fn art_run(names: &[Art]) -> Vec<WarningArtUpdate<'_, Art>> {
    names
        .iter()
        .enumerate()
        .map(|(first_tile, name)| match name {
            Art::SpriteA => WarningArtUpdate {
                sheet: WarningSheet::Sprites,
                first_tile,
                tiles: &[Art::SpriteA],
            },
            Art::SpriteB => WarningArtUpdate {
                sheet: WarningSheet::Sprites,
                first_tile,
                tiles: &[Art::SpriteB],
            },
            Art::BackgroundA => WarningArtUpdate {
                sheet: WarningSheet::Foreground,
                first_tile,
                tiles: &[Art::BackgroundA],
            },
            Art::BackgroundB => WarningArtUpdate {
                sheet: WarningSheet::Foreground,
                first_tile,
                tiles: &[Art::BackgroundB],
            },
            Art::DoorA => WarningArtUpdate {
                sheet: WarningSheet::Foreground,
                first_tile,
                tiles: &[Art::DoorA],
            },
        })
        .collect()
}

pub(crate) fn glow() -> render::colour_effects::ColourEffect<render::ColourBand> {
    actors::warning::picture::heading_glow(render::ActorOwner(7), &glow_palettes()).unwrap()
}

fn glow_palettes() -> [[Colour; 3]; WARNING_GLOW_LOOKS] {
    core::array::from_fn(glow_palette)
}

fn glow_palette(look: usize) -> [Colour; 3] {
    [0, 1, 2].map(|slot| glow_colour(look, slot))
}

fn glow_colour(look: usize, slot: usize) -> Colour {
    let index = look.saturating_mul(10).saturating_add(slot);
    Colour::new(100u16.saturating_add(u16::try_from(index).unwrap())).unwrap()
}

enum RecordedColours {
    Unchanged,
    Glow(u8),
    Copy(Vec<[u8; 4]>),
}

fn copied_colour(write: WarningColourWrite) -> [u8; 4] {
    let colour = u8::try_from(write.colour.bits()).unwrap();
    [colour / 10, colour % 10, write.palette.number(), write.slot]
}

fn record_colours(
    picture: &actors::warning::picture::WarningPictureUpdates<'_, Art>,
    content: &WarningContent<'_, Art>,
) -> RecordedColours {
    match picture.glow {
        Some(sample) => {
            assert_eq!(picture.colours, []);
            assert_eq!(
                sample.target().owner(),
                render::ColourOwner::Actor(render::ActorOwner(7))
            );
            let StepIndex(look) = sample.step;
            assert_eq!(sample.colours(), glow_palette(look));
            assert_eq!(content.glow.sample(sample.step), Some(sample));
            RecordedColours::Glow(u8::try_from(look).unwrap())
        }
        None if picture.colours.is_empty() => RecordedColours::Unchanged,
        None => {
            assert_eq!(picture.colours.len(), 4);
            RecordedColours::Copy(picture.colours.iter().copied().map(copied_colour).collect())
        }
    }
}

struct WarningWords<'content> {
    heading: &'content [PositionedGlyph],
    subtitle: &'content [PositionedGlyph],
}

fn record_words(
    effects: &WarningEffects<'_, Art>,
    words: &WarningWords<'_>,
    glyph_names: &[String],
    row: &mut WarningEffectsRow,
) {
    for write in effects.picture.text() {
        assert_eq!(row.glyph, None, "nothing follows the letter write");
        match write.palette {
            WarningPalette::HeadingText => {
                assert_eq!(write.palette.number(), 6);
                assert_eq!(write.cells, words.heading);
                assert_eq!(
                    row.heading.replace(TextWrite::Written),
                    None,
                    "row.heading.replace(TextWrite::Written) must be None"
                );
            }
            WarningPalette::Japanese => {
                assert_eq!(write.palette.number(), 7);
                assert_eq!(write.cells, words.subtitle);
                assert_eq!(
                    row.subtitle.replace(TextWrite::Written),
                    None,
                    "row.subtitle.replace(TextWrite::Written) must be None"
                );
            }
            WarningPalette::English => {
                assert_eq!(write.palette.number(), 5);
                assert_eq!(
                    row.glyph.replace(english_letter(write.cells, glyph_names)),
                    None,
                    "row.glyph.replace(english_letter(..)) must be None"
                );
            }
        }
    }
}

fn english_letter(cells: &[PositionedGlyph], glyph_names: &[String]) -> GlyphRow {
    let [letter] = cells.as_array::<1>().expect("expected one letter");
    let name = glyph_names
        .get(usize::from(letter.glyph.picture.index()))
        .expect("the letter glyph is named");
    assert_eq!(letter.glyph, Look::unflipped(letter.glyph.picture));
    GlyphRow {
        x: letter.cell.x,
        y: letter.cell.y,
        name: name.clone(),
    }
}

pub(crate) fn track_name(request: &MusicRequest) -> &str {
    let track = match &request.change {
        MusicChange::Track(track) => Some(track),
        MusicChange::Silence | MusicChange::Set(_) | MusicChange::SelectedTrack(_) => None,
    };
    track.expect("warning music is a track").name()
}
fn record_music(request: &MusicRequest) -> u16 {
    assert_eq!(
        request,
        &MusicRequest {
            change: request.change.clone(),
            delay: MusicPasses::new(8).expect("the usual delay"),
            admission: MusicAdmission::DropAtSeven,
        }
    );
    request.delay.get()
}

fn record_stroke(offer: sound::EffectOffer) -> StrokeOffer {
    let result = super::effects::resolve(offer, sound::CueId::WarningStroke);
    assert_eq!(
        (result.queue, result.allowance.cues()),
        (sound::SoundGroup::Ambient, 3)
    );
    StrokeOffer::Offered
}

fn colour_labels(
    effects: &WarningEffects<'_, Art>,
    content: &WarningContent<'_, Art>,
) -> WarningEffectsRow {
    match record_colours(&effects.picture, content) {
        RecordedColours::Unchanged => WarningEffectsRow::default(),
        RecordedColours::Glow(look) => WarningEffectsRow {
            glow_palette: Some(look),
            ..WarningEffectsRow::default()
        },
        RecordedColours::Copy(writes) => WarningEffectsRow {
            colour_copy: Some(writes),
            ..WarningEffectsRow::default()
        },
    }
}

fn art_labels(effects: &WarningEffects<'_, Art>) -> Option<Vec<String>> {
    if effects.picture.art.is_empty() {
        None
    } else {
        Some(
            effects
                .picture
                .art
                .iter()
                .flat_map(|update| update.tiles.iter().map(|name| name.label().to_owned()))
                .collect(),
        )
    }
}

fn effects_row(
    effects: &WarningEffects<'_, Art>,
    content: &WarningContent<'_, Art>,
    glyph_names: &[String],
    subtitle: &[PositionedGlyph],
) -> WarningEffectsRow {
    let mut labels = colour_labels(effects, content);
    record_words(
        effects,
        &WarningWords {
            heading: content.heading,
            subtitle,
        },
        glyph_names,
        &mut labels,
    );
    let row = WarningEffectsRow {
        art: art_labels(effects),
        ..labels
    };
    let music_delay = effects.music.as_ref().map(record_music);
    let stroke = effects.stroke.map(record_stroke);
    let offered = WarningEffectsRow {
        music_delay,
        music_track: effects
            .music
            .as_ref()
            .map(|request| track_name(request).to_owned()),
        stroke,
        ..row
    };
    match effects.activation {
        Some(activation) => escape_row(activation, offered),
        None => offered,
    }
}

fn escape_row(activation: EscapeActivation, row: WarningEffectsRow) -> WarningEffectsRow {
    assert_eq!(activation.stage, Stage::Escape);
    let CountdownStart {
        minutes,
        seconds,
        hundredths,
    } = activation.countdown;
    assert_eq!(hundredths, 0);
    WarningEffectsRow {
        stage: Some(EscapeStageRow::Escape),
        defeat: Some(activation.defeat),
        defeat_area: Some(activation.defeat.boss().area),
        countdown: Some([minutes, seconds]),
        ..row
    }
}

struct SubtitleLine {
    width: u16,
    y: u16,
}

const SUBTITLE_LINES: [SubtitleLine; 4] = [
    SubtitleLine { width: 12, y: 20 },
    SubtitleLine { width: 12, y: 21 },
    SubtitleLine { width: 11, y: 22 },
    SubtitleLine { width: 11, y: 23 },
];

pub(crate) struct WarningTurnObservation {
    pub state: WarningRow,
    pub effects: WarningEffectsRow,
}

fn line_glyphs(SubtitleLine { width, y }: SubtitleLine) -> Vec<PositionedGlyph> {
    (10..10u16.saturating_add(width))
        .map(|x| PositionedGlyph {
            cell: Pair { x, y },
            glyph: look(1),
        })
        .collect()
}

pub(crate) fn fallback_art() -> [Vec<Art>; 1] {
    [Vec::from([Art::SpriteA])]
}

pub(crate) struct WarningTurn {
    pub inputs: WarningInputs,
    pub rules: actors::warning::WarningRules,
}
impl WarningTurn {
    pub(crate) fn run(
        self,
        before: &WarningRow,
        art: &[Vec<Art>],
        text: &[EnglishCellRow],
    ) -> WarningTurnObservation {
        let Self { inputs, rules } = self;
        let pictures = Vec::from_iter(art.iter().map(|batch| art_run(batch)));
        let schedule = Vec::from_iter(pictures.iter().map(Vec::as_slice));
        let lettering = english_cells(text);
        let heading = [PositionedGlyph {
            cell: Pair { x: 11, y: 6 },
            glyph: look(0),
        }];
        let subtitle: Vec<PositionedGlyph> =
            SUBTITLE_LINES.into_iter().flat_map(line_glyphs).collect();
        let subtitle_program = WarningSubtitle::new(REFERENCE_SUBTITLE_DELAY, subtitle.clone());
        let content = WarningContent {
            schedule: &schedule,
            heading: &heading,
            subtitle: Some(&subtitle_program),
            english: &lettering.english,
            glow: &glow(),
        };
        let state = before.build(&content, &lettering);
        let saved = toml::to_string(&state).unwrap();
        let mut restored = toml::from_str::<WarningState>(&saved).unwrap();
        assert_eq!(restored, state);
        let effects = actors::warning::step_with_rules(&mut restored, inputs, &content, rules);
        if let Some(request) = &effects.music {
            assert_eq!(request.change, MusicChange::Track(rules.track().clone()));
        }
        WarningTurnObservation {
            state: WarningRow::record(restored, &lettering),
            effects: effects_row(&effects, &content, &lettering.glyph_names, &subtitle),
        }
    }
}
const SPRITE_ART: [WarningArtUpdate<Art>; 1] = [WarningArtUpdate {
    sheet: WarningSheet::Sprites,
    first_tile: 0,
    tiles: &[Art::SpriteA],
}];

pub(crate) fn assert_escape_once() {
    let heading = [PositionedGlyph {
        cell: Pair { x: 11, y: 6 },
        glyph: look(0),
    }];
    let rows = [EnglishCellRow::Letter(5, 8, "A".to_owned())];
    let english = english_cells(&rows);
    let content = WarningContent {
        schedule: &[&SPRITE_ART],
        heading: &heading,
        subtitle: None,
        english: &english.english,
        glow: &glow(),
    };
    let playing = WarningInputs {
        mode: actors::warning::WarningTurnMode::Playing,
        finished: actors::population::inputs::GameFrames(0),
        fade_steps: actors::passage_fade::FadeSteps::NONE,
        language: Language::English,
        foreground: foreground(),
    };
    let start = EscapeRun {
        warning: WarningState::ready(),
        activations: Vec::new(),
    };
    let EscapeRun {
        warning,
        activations,
    } = (0..150).fold(start, |run, frame| run.played(frame, playing, &content));
    assert_eq!(warning.phase, WarningPhase::Escape);
    assert_eq!(activations.len(), 1);
    assert_eq!(activations.first().unwrap().defeat, CeresDefeat::MainBoss);
}

struct EscapeRun {
    warning: WarningState,
    activations: Vec<EscapeActivation>,
}

impl EscapeRun {
    fn played(self, frame: u16, playing: WarningInputs, content: &WarningContent<'_, Art>) -> Self {
        let inputs = WarningInputs {
            finished: actors::population::inputs::GameFrames(frame),
            ..playing
        };
        let mut warning = self.warning;
        let effects = actors::warning::step_warning(&mut warning, inputs, content);
        match effects.activation {
            Some(activation) => {
                let saved = toml::to_string(&warning).unwrap();
                Self {
                    warning: toml::from_str(&saved).unwrap(),
                    activations: self.activations.into_iter().chain([activation]).collect(),
                }
            }
            None => Self {
                warning,
                activations: self.activations,
            },
        }
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScheduleAfter {
    schedule: Vec<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScheduleVector {
    pub id: String,
    pub entries: Vec<String>,
    sprites: Vec<String>,
    foreground: Vec<String>,
    after: ScheduleAfter,
}

impl ScheduleVector {
    pub(crate) fn check(&self) -> Option<String> {
        let actual = ScheduleAfter {
            schedule: actors::warning::schedule::warning_schedule(&self.sprites, &self.foreground)
                .map(|run| run.cloned().collect())
                .collect(),
        };
        if actual == self.after {
            None
        } else {
            Some(format!(
                "{}: expected {:?}, got {actual:?}",
                self.id, self.after
            ))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum StrokeBeat {
    Silent,
    Audible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum TypingProgress {
    Running,
    EarlyEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum TextWrite {
    Unchanged,
    Written,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum StrokeOffer {
    Quiet,
    Offered,
}
