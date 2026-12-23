use actors::passage_fade::FadeSteps;
use actors::population::inputs::GameFrames;
use actors::warning::picture::{
    PositionedGlyph, WarningArtUpdate, WarningContent, WarningPictureUpdates, WarningSheet,
    WarningTextWrite,
};
use actors::warning::state::{
    HeadingHold, WarningGlow, WarningPhase, WarningState, WarningTypingProgress,
};
use actors::warning::text::{
    WarningEnglishCell, WarningEnglishProgram, WarningSubtitle, WarningTerminalRest,
};
use actors::warning::{
    WarningEffects, WarningInputs, WarningStroke, WarningTurnMode, step_warning,
};
use serde::{Deserialize, Serialize};
use types::program::{Frames, Program, Step, clip};
use types::{Look, Pair};

use super::{
    GlyphRow, REFERENCE_REST, WarningEffectsRow, WarningLanguage, cell_progress, effects_row,
    foreground, glow_palettes, look,
};
use crate::support::source::Source;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgramVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    restore_after: u16,
    language: WarningLanguage,
    language_after_heading: Option<WarningLanguage>,
    end: u16,
    held: Vec<u16>,
    fade_steps: u8,
    subtitle_runs: Option<Frames>,
    terminal_rest: Option<WarningTerminalRest>,
    cells: Vec<CellRow>,
    #[serde(default)]
    initial_tiles: Vec<GlyphRow>,
    #[serde(default)]
    subtitle_list: Vec<GlyphRow>,
    after: Vec<AfterCut>,
    glyphs: Vec<GlyphOnCut>,
    stroke_on: Vec<usize>,
    subtitle_on: Vec<usize>,
    start_on: Vec<usize>,
    last_tiles: Vec<GlyphRow>,
}

#[derive(Deserialize)]
enum Stroke {
    NoStroke,
    Stroke,
}

#[derive(Deserialize)]
struct CellRow(u16, u16, String, Frames, Stroke);

impl CellRow {
    fn show<'a>(&'a self, names: &mut Vec<&'a str>) -> Step<clip::Clip<WarningEnglishCell>> {
        let Self(x, y, name, hold, stroke) = self;
        let cell = Pair { x: *x, y: *y };
        let selected = match stroke {
            Stroke::NoStroke => None,
            Stroke::Stroke => Some(WarningStroke),
        };
        if name == "blank" {
            assert_eq!(selected, None);
            return clip::show(WarningEnglishCell::Blank(cell), *hold);
        }
        clip::show(
            WarningEnglishCell::Letter {
                glyph: PositionedGlyph {
                    cell,
                    glyph: named_look(name, names),
                },
                stroke: selected,
            },
            *hold,
        )
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
struct AfterCut(u16, super::PhaseName, u16, usize, u16, i32);

#[derive(Deserialize, Debug, PartialEq, Eq)]
struct GlyphOnCut(usize, u16, u16, String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ForegroundTile {
    cell: Pair<u16>,
    glyph: Look,
    palette: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Checkpoint {
    warning: WarningState,
    foreground: Vec<ForegroundTile>,
}

impl Checkpoint {
    fn apply(&mut self, picture: &WarningPictureUpdates<'_, &str>) {
        for write in picture.text() {
            self.write_text(write);
        }
    }

    fn write_text(&mut self, write: WarningTextWrite<'_>) {
        for glyph in write.cells {
            self.write(*glyph, write.palette.number());
        }
    }

    fn write(&mut self, glyph: PositionedGlyph, palette: u8) {
        let tile = ForegroundTile {
            cell: glyph.cell,
            glyph: glyph.glyph,
            palette,
        };
        if let Some(existing) = self
            .foreground
            .iter_mut()
            .find(|item| item.cell == tile.cell)
        {
            *existing = tile;
        } else {
            self.foreground.push(tile);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Frame<'a> {
    after: Checkpoint,
    effects: WarningEffects<'a, &'static str>,
}

impl ProgramVector {
    pub(crate) fn check(&self) {
        let mut names = ::std::vec::Vec::from(["Heading"]);
        let english = self.english(&mut names);
        assert!(
            english.is_admissible(),
            "{} admitted English program",
            self.id
        );
        let subtitle_cells: Vec<PositionedGlyph> = self
            .subtitle_list
            .iter()
            .map(|row| named_glyph(row, &mut names))
            .collect();
        let subtitle = self
            .subtitle_runs
            .map(|runs| WarningSubtitle::new(runs, subtitle_cells.clone()));
        let art = [WarningArtUpdate {
            sheet: WarningSheet::Foreground,
            first_tile: 0,
            tiles: &["BackgroundA"],
        }];
        let heading = [PositionedGlyph {
            cell: Pair { x: 11, y: 6 },
            glyph: look(0),
        }];
        let content = WarningContent {
            schedule: &[&art],
            heading: &heading,
            subtitle: subtitle.as_ref(),
            english: &english,
            glow_palettes: &glow_palettes(),
        };
        let mut start = Checkpoint {
            warning: WarningState {
                phase: WarningPhase::Heading(HeadingHold::new(1).unwrap()),
                glow: WarningGlow::FIRST,
            },
            foreground: Vec::new(),
        };
        start.write(heading[0], 6);
        for tile in &self.initial_tiles {
            start.write(named_glyph(tile, &mut names), 0);
        }
        let trace = self.run_from(0, start, &content);
        self.check_observations(&trace, &names);
        let effects: Vec<_> = trace
            .iter()
            .map(|frame| effects_row(&frame.effects, &content, &names, &subtitle_cells))
            .collect();
        self.check_offers(&effects);
        let checkpoint = &trace[usize::from(self.restore_after)].after;
        let restored: Checkpoint = toml::from_str(&toml::to_string(checkpoint).unwrap()).unwrap();
        assert_eq!(checkpoint, &restored, "{} checkpoint", self.id);
        assert!(
            content.accepts_phase(restored.warning.phase),
            "{} admitted phase",
            self.id
        );
        let next = self.restore_after.checked_add(1).unwrap();
        let resumed = self.run_from(next, restored, &content);
        assert_eq!(
            &trace[usize::from(next)..],
            &resumed,
            "{} resumed suffix",
            self.id
        );
    }

    fn english<'a>(&'a self, names: &mut Vec<&'a str>) -> WarningEnglishProgram {
        let cells = self
            .cells
            .iter()
            .map(|row| row.show(names))
            .chain([Step::End])
            .collect();
        WarningEnglishProgram {
            cells: Program(cells),
            terminal_rest: self.terminal_rest.unwrap_or(REFERENCE_REST),
        }
    }

    fn run_from<'a>(
        &self,
        from: u16,
        mut checkpoint: Checkpoint,
        content: &WarningContent<'a, &'static str>,
    ) -> Vec<Frame<'a>> {
        let mut trace = Vec::new();
        for cut in from..=self.end {
            let effects = step_warning(&mut checkpoint.warning, self.inputs(cut), content);
            checkpoint.apply(&effects.picture);
            trace.push(Frame {
                after: checkpoint.clone(),
                effects,
            });
        }
        trace
    }

    fn inputs(&self, cut: u16) -> WarningInputs {
        let language = if cut == 0 {
            self.language
        } else {
            self.language_after_heading.unwrap_or(self.language)
        };
        WarningInputs {
            mode: if self.held.contains(&cut) {
                WarningTurnMode::Held
            } else {
                WarningTurnMode::Playing
            },
            finished: GameFrames(cut),
            fade_steps: FadeSteps::new(self.fade_steps).unwrap(),
            language: language.into(),
            foreground: foreground(),
        }
    }

    fn check_observations(&self, trace: &[Frame<'_>], names: &[&str]) {
        for expected in &self.after {
            let &AfterCut(cut, ..) = expected;
            let phase = trace[usize::from(cut)].after.warning.phase;
            assert_eq!(
                *expected,
                self.progress(cut, phase),
                "{} cut {}",
                self.id,
                cut
            );
        }
        let tiles = &trace.last().unwrap().after.foreground;
        for GlyphRow(x, y, name) in &self.last_tiles {
            let tile = tiles
                .iter()
                .find(|tile| tile.cell == Pair { x: *x, y: *y })
                .unwrap();
            let actual = names[usize::from(tile.glyph.picture.index())];
            assert_eq!(name, actual, "{} tile ({x}, {y})", self.id);
        }
    }

    fn check_offers(&self, effects: &[WarningEffectsRow]) {
        let cuts = || effects.iter().enumerate();
        let glyphs: Vec<GlyphOnCut> = cuts()
            .filter_map(|(cut, at_cut)| {
                let GlyphRow(x, y, name) = at_cut.glyph.as_ref()?;
                Some(GlyphOnCut(cut, *x, *y, name.clone()))
            })
            .collect();
        let strokes: Vec<usize> = cuts()
            .filter(|(_, at_cut)| at_cut.stroke.is_some())
            .map(|(cut, _)| cut)
            .collect();
        let subtitles: Vec<usize> = cuts()
            .filter(|(_, at_cut)| at_cut.subtitle.is_some())
            .map(|(cut, _)| cut)
            .collect();
        let starts: Vec<usize> = cuts()
            .filter(|(_, at_cut)| at_cut.countdown.is_some())
            .map(|(cut, _)| cut)
            .collect();
        assert_eq!(glyphs, self.glyphs, "{} glyphs", self.id);
        assert_eq!(strokes, self.stroke_on, "{} strokes", self.id);
        assert_eq!(subtitles, self.subtitle_on, "{} subtitles", self.id);
        assert_eq!(starts, self.start_on, "{} starts", self.id);
    }

    fn progress(&self, cut: u16, phase: WarningPhase) -> AfterCut {
        use super::PhaseName;
        match phase {
            WarningPhase::SubtitleWait { subtitle, english } => {
                let super::CellProgress { consumed, hold } = cell_progress(english);
                AfterCut(
                    cut,
                    PhaseName::SubtitleWait,
                    subtitle.hold.get(),
                    consumed,
                    hold,
                    -1,
                )
            }
            WarningPhase::Typing(WarningTypingProgress::Running(english)) => {
                let super::CellProgress { consumed, hold } = cell_progress(english);
                AfterCut(cut, PhaseName::Typing, 0, consumed, hold, -1)
            }
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => AfterCut(
                cut,
                PhaseName::Typing,
                0,
                self.cells.len(),
                0,
                i32::from(rest.get()),
            ),
            WarningPhase::EscapeReady => {
                AfterCut(cut, PhaseName::EscapeReady, 0, self.cells.len(), 0, -1)
            }
            WarningPhase::Escape => AfterCut(cut, PhaseName::Escape, 0, self.cells.len(), 0, -1),
            WarningPhase::WarningReady | WarningPhase::SettingArt(_) | WarningPhase::Heading(_) => {
                panic!("{} got {phase:?} on cut {cut}", self.id)
            }
        }
    }
}

fn named_glyph<'a>(row: &'a GlyphRow, names: &mut Vec<&'a str>) -> PositionedGlyph {
    let GlyphRow(x, y, name) = row;
    PositionedGlyph {
        cell: Pair { x: *x, y: *y },
        glyph: named_look(name, names),
    }
}

fn named_look<'a>(name: &'a str, names: &mut Vec<&'a str>) -> Look {
    let glyph = look(names.len());
    names.push(name);
    glyph
}
