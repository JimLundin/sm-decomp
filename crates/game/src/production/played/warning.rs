use super::{Fault, frame};
use crate::production::played::station::ActorFault;
use actors::bosses::ridley::outcome::AreaBoss;
use actors::passage_fade::FadeSteps;
use actors::population::inputs::GameFrames;
use actors::warning::picture::{
    PositionedGlyph, WarningArtUpdate, WarningColourPair, WarningColourWrite, WarningContent,
    WarningForeground, WarningPalette, WarningSheet, WarningTextWrite, heading_glow,
};
use actors::warning::schedule::warning_schedule;
use actors::warning::state::WarningState;
use actors::warning::{EscapeActivation, WarningInputs, WarningTurnMode, step_warning};
use data::assets::actors::warning_owner;
use data::assets::art::{BackgroundPriority, Cell, PaletteRow, Tile, TileRef, TileSheet};
use data::assets::ridley_warning::{Art, Letter, Line, Place, SheetPatch};
use render::Palettes;
use render::colour_effects::ColourEffect;
use render::{ColourBand, OwnerSets};
use session::progress::Progress;
use types::options::Language;
use types::{Look, Pair};

use crate::production::shaft::passage_fade;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Content {
    art: Art,
    glow: ColourEffect<ColourBand>,
    heading: Vec<PositionedGlyph>,
    language: Language,
}

impl Content {
    #[must_use]
    pub fn new(art: Art, language: Language) -> Option<Self> {
        if language == Language::English && art.english.is_admissible() {
            Self::admitted(art, language)
        } else {
            None
        }
    }

    fn admitted(art: Art, language: Language) -> Option<Self> {
        let _ = crate::exact::encode::tiles::warning_text_span(
            art.heading.first,
            art.heading.cells.len(),
        )?;
        let heading = positioned_line(&art.heading)?;
        Some(Self {
            glow: heading_glow(warning_owner(WarningPalette::HeadingText), &art.glow).ok()?,
            art,
            heading,
            language,
        })
    }

    pub(crate) fn can_accept(&self, state: WarningState) -> bool {
        self.with_model(|model| model.can_accept(state))
    }

    fn with_model<T>(&self, use_model: impl FnOnce(&WarningContent<'_, Tile>) -> T) -> T {
        let sprites = self
            .art
            .sprites
            .each_ref()
            .map(|patch| update(WarningSheet::Sprites, patch));
        let foreground = self
            .art
            .foreground
            .each_ref()
            .map(|patch| update(WarningSheet::Foreground, &patch.patch));
        let runs: Vec<Vec<_>> = warning_schedule(&sprites, &foreground)
            .map(|run| run.copied().collect())
            .collect();
        let schedule: Vec<&[_]> = runs.iter().map(Vec::as_slice).collect();
        let model = WarningContent {
            schedule: &schedule,
            heading: &self.heading,
            subtitle: None,
            english: &self.art.english,
            glow: &self.glow,
        };
        use_model(&model)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub state: WarningState,
    pub art: Vec<SheetPatch>,
    pub text: Vec<Letter>,
    pub music: Option<sound::MusicRequest>,
    pub stroke: Option<sound::EffectOffer>,
    pub activation: Option<EscapeActivation>,
    pub colours: Vec<actors::ColourRun<ColourBand>>,
}

impl Output {
    #[must_use]
    pub const fn progress_report(&self) -> Option<session::progress::Report> {
        match self.activation {
            Some(activation) => {
                let AreaBoss { area, boss } = activation.defeat.boss();
                Some(session::progress::Report::Defeated { area, boss })
            }
            None => None,
        }
    }
}

impl super::State {
    pub(super) fn record_warning_progress(
        &mut self,
        progress: &mut Progress,
        output: Option<&Output>,
    ) -> Result<(), Fault> {
        let report = output.and_then(Output::progress_report);
        self.record_progress(
            progress,
            &session::progress::Rules::default(),
            report.as_slice(),
        )
    }

    pub(super) fn record_progress(
        &mut self,
        progress: &mut Progress,
        rules: &session::progress::Rules,
        reports: &[session::progress::Report],
    ) -> Result<(), Fault> {
        let asked = super::super::systems::FrameWork::progress(progress, rules, reports)
            .map_err(|_| Fault::ProgressTurn)?;
        if let session::progress::Asked::FillEnergy(capacity) = asked {
            self.health = self.health.refilled(capacity);
        }
        Ok(())
    }
}

pub(super) fn countdown_start(output: Option<&Output>) -> Result<Option<hud::StartTime>, Fault> {
    let Some(activation) = output.and_then(|report| report.activation) else {
        return Ok(None);
    };
    let time = activation.countdown;
    if time.hundredths == 0 {
        hud::StartTime::new(time.minutes, time.seconds)
            .map(Some)
            .ok_or(Fault::Actor(ActorFault::WARNING_STATE))
    } else {
        Err(Fault::Actor(ActorFault::WARNING_STATE))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Turn<'a> {
    pub(super) sets: &'a OwnerSets,
    pub(super) clock: frame::State,
    pub(super) mode: WarningTurnMode,
}

pub(super) fn run(
    state: WarningState,
    content: &Content,
    turn: Turn<'_>,
    room: &super::State,
) -> Result<Output, Fault> {
    let Turn {
        clock: frame,
        mode,
        sets,
    } = turn;
    let doors = &room.passage.doors;
    let fault = Fault::Actor(ActorFault::WARNING_STATE);
    let render::Palette(current) = &room.palette.current;
    let colours = |origin: usize| {
        let &[_, slot_one, _, slot_three] = current.get(origin..)?.first_chunk::<4>()?;
        Some(WarningColourPair {
            slot_one,
            slot_three,
        })
    };
    let foreground = WarningForeground {
        palette_zero: colours(0).ok_or(fault)?,
        palette_one: colours(render::ROW_COLOURS).ok_or(fault)?,
    };
    let inputs = WarningInputs {
        mode,
        finished: GameFrames(frame.finished_frames),
        fade_steps: FadeSteps::taken(passage_fade(doors).map_err(|_| fault)?),
        language: content.language,
        foreground,
    };
    content.with_model(|model| stepped(state, inputs, model, sets))
}

fn stepped(
    mut state: WarningState,
    inputs: WarningInputs,
    model: &WarningContent<'_, Tile>,
    sets: &OwnerSets,
) -> Result<Output, Fault> {
    let effects = step_warning(&mut state, inputs, model);
    publish(state, effects, sets)
}

fn publish(
    state: WarningState,
    effects: actors::warning::WarningEffects<'_, Tile>,
    sets: &OwnerSets,
) -> Result<Output, Fault> {
    let bad = || Fault::Actor(ActorFault::WARNING_STATE);
    let glow = effects.picture.glow.map(actors::ColourRun::from);
    let colours = effects
        .picture
        .colours
        .iter()
        .copied()
        .map(copied_slot)
        .chain(glow.map(Some))
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    let art = effects
        .picture
        .art
        .iter()
        .map(sheet_patch)
        .collect::<Option<Vec<SheetPatch>>>()
        .ok_or_else(bad)?;
    let text = effects
        .picture
        .text()
        .flat_map(|write| write_letters(write, sets))
        .collect::<Option<Vec<Letter>>>()
        .ok_or_else(bad)?;
    Ok(Output {
        state,
        art,
        text,
        music: effects.music,
        stroke: effects.stroke,
        activation: effects.activation,
        colours,
    })
}

fn copied_slot(write: WarningColourWrite) -> Option<actors::ColourRun<ColourBand>> {
    Some(actors::ColourRun {
        over: ColourBand::within_set(warning_owner(write.palette), usize::from(write.slot), 1)?,
        colours: Vec::from([write.colour]),
    })
}

fn sheet_patch(patch: &WarningArtUpdate<'_, Tile>) -> Option<SheetPatch> {
    Some(SheetPatch {
        first: TileRef(u16::try_from(patch.first_tile).ok()?),
        tiles: TileSheet(patch.tiles.to_vec()),
    })
}

fn write_letters(
    write: WarningTextWrite<'_>,
    sets: &OwnerSets,
) -> impl Iterator<Item = Option<Letter>> {
    let palette = sets.tile(warning_owner(write.palette)).ok();
    write
        .cells
        .iter()
        .map(move |&glyph| letter(glyph, palette?))
}

fn letter(glyph: PositionedGlyph, palette: render::TileSet) -> Option<Letter> {
    Some(Letter {
        place: Place {
            column: u8::try_from(glyph.cell.x).ok()?,
            row: u8::try_from(glyph.cell.y).ok()?,
        },
        glyph: Some(cell(glyph.glyph, palette.get())),
    })
}

pub(super) fn show_glow(
    output: &Output,
    sets: &OwnerSets,
    palette: &mut Palettes,
) -> Result<(), Fault> {
    for write in &output.colours {
        super::ridley::show(write, sets, palette)?;
    }
    Ok(())
}

fn update(sheet: WarningSheet, patch: &SheetPatch) -> WarningArtUpdate<'_, Tile> {
    let TileRef(first) = patch.first;
    WarningArtUpdate {
        sheet,
        first_tile: usize::from(first),
        tiles: patch.tiles.as_slice(),
    }
}

fn positioned_line(line: &Line) -> Option<Vec<PositionedGlyph>> {
    let Place {
        column,
        row: first_row,
    } = line.first;
    let first_column = u16::from(column);
    let row = u16::from(first_row);
    line.cells
        .iter()
        .enumerate()
        .map(|(offset, &glyph)| positioned(first_column, row, offset, glyph))
        .collect()
}

fn positioned(first_column: u16, row: u16, offset: usize, glyph: Cell) -> Option<PositionedGlyph> {
    Some(PositionedGlyph {
        cell: Pair {
            x: first_column.checked_add(u16::try_from(offset).ok()?)?,
            y: row,
        },
        glyph: glyph.look()?,
    })
}

const fn cell(look: Look, palette: u8) -> Cell {
    Cell::from_look(look, PaletteRow(palette), BackgroundPriority::Front)
}

#[cfg(test)]
mod tests;
