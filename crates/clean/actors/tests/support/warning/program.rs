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
    Art, GlyphRow, REFERENCE_REST, WarningEffectsRow, WarningLanguage, cell_progress, effects_row,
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
struct CellRow {
    x: u16,
    y: u16,
    name: String,
    hold: Frames,
    stroke: Stroke,
}

impl CellRow {
    fn show(&self, names: &mut GlyphNames) -> Step<clip::Clip<WarningEnglishCell>> {
        let cell = Pair {
            x: self.x,
            y: self.y,
        };
        let name = &self.name;
        let selected = match self.stroke {
            Stroke::NoStroke => WarningStroke::Silent,
            Stroke::Stroke => WarningStroke::Offered,
        };
        let shows = if name == "blank" {
            assert_eq!(selected, WarningStroke::Silent);
            WarningEnglishCell::Blank(cell)
        } else {
            WarningEnglishCell::Letter {
                glyph: PositionedGlyph {
                    cell,
                    glyph: names.look(name),
                },
                stroke: selected,
            }
        };
        clip::show(shows, self.hold)
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
struct AfterCut {
    cut: u16,
    phase: super::PhaseName,
    subtitle_hold: u16,
    consumed: usize,
    cell_hold: u16,
    early_end: i32,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
struct GlyphOnCut {
    cut: usize,
    x: u16,
    y: u16,
    name: String,
}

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
    fn advanced<'a>(
        &mut self,
        inputs: WarningInputs,
        content: &'a WarningContent<'a, Art>,
    ) -> Frame<'a> {
        let effects = step_warning(&mut self.warning, inputs, content);
        self.apply(&effects.picture);
        Frame {
            after: self.clone(),
            effects,
        }
    }

    fn apply(&mut self, picture: &WarningPictureUpdates<'_, Art>) {
        for write in picture.text() {
            self.write_text(write);
        }
    }

    fn write_text(&mut self, write: WarningTextWrite<'_>) {
        for &glyph in write.cells {
            self.write(glyph, write.palette.number());
        }
    }

    fn write(&mut self, glyph: PositionedGlyph, palette: u8) {
        let tile = ForegroundTile {
            cell: glyph.cell,
            glyph: glyph.glyph,
            palette,
        };
        let matching = self
            .foreground
            .iter()
            .position(|item| item.cell == tile.cell);
        match matching {
            Some(existing) => self.foreground[existing] = tile,
            None => self.foreground.push(tile),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Frame<'a> {
    after: Checkpoint,
    effects: WarningEffects<'a, Art>,
}

const BACKGROUND_ART: [WarningArtUpdate<Art>; 1] = [WarningArtUpdate {
    sheet: WarningSheet::Foreground,
    first_tile: 0,
    tiles: &[Art::BackgroundA],
}];

impl ProgramVector {
    pub(crate) fn check(&self) {
        let mut names = GlyphNames::heading_first();
        let english = self.english(&mut names);
        assert_eq!(
            Some(&english).filter(|program| program.is_admissible()),
            Some(&english),
            "{} admitted English program",
            self.id
        );
        let subtitle_cells: Vec<PositionedGlyph> = self
            .subtitle_list
            .iter()
            .map(|row| names.glyph(row))
            .collect();
        let subtitle = self
            .subtitle_runs
            .map(|runs| WarningSubtitle::new(runs, subtitle_cells.clone()));
        let heading = [PositionedGlyph {
            cell: Pair { x: 11, y: 6 },
            glyph: look(0),
        }];
        let content = WarningContent {
            schedule: &[&BACKGROUND_ART],
            heading: &heading,
            subtitle: subtitle.as_ref(),
            english: &english,
            glow_palettes: &glow_palettes(),
        };
        let [heading_glyph] = heading;
        let start = self.start(heading_glyph, &mut names);
        let trace = self.run_from(0, start, &content);
        self.check_observations(&trace, &names.names);
        let effects = Vec::from_iter(
            trace
                .iter()
                .map(|frame| effects_row(&frame.effects, &content, &names.names, &subtitle_cells)),
        );
        self.check_offers(&effects);
        self.check_resume(&trace, &content);
    }

    fn start(&self, heading: PositionedGlyph, names: &mut GlyphNames) -> Checkpoint {
        let mut start = Checkpoint {
            warning: WarningState {
                phase: WarningPhase::Heading(HeadingHold::new(1).unwrap()),
                glow: WarningGlow::FIRST,
            },
            foreground: Vec::new(),
        };
        start.write(heading, 6);
        for tile in &self.initial_tiles {
            start.write(names.glyph(tile), 0);
        }
        start
    }

    fn check_resume(&self, trace: &[Frame<'_>], content: &WarningContent<'_, Art>) {
        let checkpoint = &trace
            .get(usize::from(self.restore_after))
            .expect("the restore cut is traced")
            .after;
        let restored: Checkpoint = toml::from_str(&toml::to_string(checkpoint).unwrap()).unwrap();
        assert_eq!(checkpoint, &restored, "{} checkpoint", self.id);
        let phase = restored.warning.phase;
        assert_eq!(
            Some(phase).filter(|&saved| content.can_accept_phase(saved)),
            Some(phase),
            "{} admitted phase",
            self.id
        );
        let next = self.restore_after.checked_add(1).unwrap();
        let resumed = self.run_from(next, restored, content);
        assert_eq!(
            trace
                .get(usize::from(next)..)
                .expect("the resumed cuts are traced"),
            &resumed,
            "{} resumed suffix",
            self.id
        );
    }

    fn english(&self, names: &mut GlyphNames) -> WarningEnglishProgram {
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
        content: &'a WarningContent<'a, Art>,
    ) -> Vec<Frame<'a>> {
        (from..=self.end)
            .map(|cut| checkpoint.advanced(self.inputs(cut), content))
            .collect()
    }

    fn inputs(&self, cut: u16) -> WarningInputs {
        let language = match (cut, self.language_after_heading) {
            (0, _) | (_, None) => self.language,
            (_, Some(after)) => after,
        };
        WarningInputs {
            mode: if self.held.contains(&cut) {
                WarningTurnMode::Held
            } else {
                WarningTurnMode::Playing
            },
            finished: GameFrames(cut),
            fade_steps: FadeSteps::new(self.fade_steps).unwrap(),
            language: language.language(),
            foreground: foreground(),
        }
    }

    fn check_observations(&self, trace: &[Frame<'_>], names: &[String]) {
        for expected in &self.after {
            let cut = expected.cut;
            let phase = trace
                .get(usize::from(cut))
                .expect("the observed cut is traced")
                .after
                .warning
                .phase;
            assert_eq!(
                expected,
                &self.progress(cut, phase),
                "{} cut {}",
                self.id,
                cut
            );
        }
        let tiles = &trace.last().unwrap().after.foreground;
        for row in &self.last_tiles {
            let cell = Pair { x: row.x, y: row.y };
            let tile = tiles.iter().find(|tile| tile.cell == cell).unwrap();
            let actual = names
                .get(usize::from(tile.glyph.picture.index()))
                .expect("the tile glyph is named");
            assert_eq!(&row.name, actual, "{} tile ({}, {})", self.id, row.x, row.y);
        }
    }

    fn check_offers(&self, effects: &[WarningEffectsRow]) {
        let cuts = || effects.iter().enumerate();
        let glyphs: Vec<GlyphOnCut> = cuts()
            .filter_map(|(cut, at_cut)| at_cut.glyph.clone().map(|glyph| glyph_on_cut(cut, glyph)))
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

    fn finished(&self, cut: u16, phase: super::PhaseName) -> AfterCut {
        AfterCut {
            cut,
            phase,
            subtitle_hold: 0,
            consumed: self.cells.len(),
            cell_hold: 0,
            early_end: -1,
        }
    }

    fn progress(&self, cut: u16, phase: WarningPhase) -> AfterCut {
        use super::PhaseName;
        match phase {
            WarningPhase::SubtitleWait { subtitle, english } => {
                let super::CellProgress { consumed, hold } = cell_progress(english);
                AfterCut {
                    cut,
                    phase: PhaseName::SubtitleWait,
                    subtitle_hold: subtitle.hold.get(),
                    consumed,
                    cell_hold: hold,
                    early_end: -1,
                }
            }
            WarningPhase::Typing(WarningTypingProgress::Running(english)) => {
                let super::CellProgress { consumed, hold } = cell_progress(english);
                AfterCut {
                    cut,
                    phase: PhaseName::Typing,
                    subtitle_hold: 0,
                    consumed,
                    cell_hold: hold,
                    early_end: -1,
                }
            }
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(rest)) => AfterCut {
                cut,
                phase: PhaseName::Typing,
                subtitle_hold: 0,
                consumed: self.cells.len(),
                cell_hold: 0,
                early_end: i32::from(rest.get()),
            },
            WarningPhase::EscapeReady => self.finished(cut, PhaseName::EscapeReady),
            other @ (WarningPhase::Escape
            | WarningPhase::WarningReady
            | WarningPhase::SettingArt(_)
            | WarningPhase::Heading(_)) => self.escaped(cut, other),
        }
    }

    fn escaped(&self, cut: u16, phase: WarningPhase) -> AfterCut {
        assert_eq!(
            phase,
            WarningPhase::Escape,
            "{} got {phase:?} on cut {cut}",
            self.id
        );
        self.finished(cut, super::PhaseName::Escape)
    }
}

fn glyph_on_cut(cut: usize, GlyphRow { x, y, name }: GlyphRow) -> GlyphOnCut {
    GlyphOnCut { cut, x, y, name }
}

struct GlyphNames {
    names: Vec<String>,
}

impl GlyphNames {
    fn heading_first() -> Self {
        Self {
            names: Vec::from(["Heading".to_owned()]),
        }
    }

    fn glyph(&mut self, row: &GlyphRow) -> PositionedGlyph {
        PositionedGlyph {
            cell: Pair { x: row.x, y: row.y },
            glyph: self.look(&row.name),
        }
    }

    fn look(&mut self, name: &str) -> Look {
        let glyph = look(self.names.len());
        self.names.push(name.to_owned());
        glyph
    }
}
