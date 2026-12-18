use super::{Fault, HudFrame, frame};
use crate::production::played::station::ActorFault;
use actors::ceres::GameFrames;
use actors::ceres::ceres_progress::CeresDefeat;
use actors::ceres::ceres_warning::WarningState;
use actors::ceres::{
    EscapeActivation, FadeSteps, PositionedGlyph, WarningArtUpdate, WarningColourPair,
    WarningContent, WarningEnglishCell, WarningForeground, WarningInputs, WarningSheet,
    WarningStroke, WarningTurnMode, step_warning, warning_schedule,
};
use data::assets::art::{BackgroundPriority, Cell, PaletteRow, Tile, TileRef, TileSheet};
use data::assets::ridley_warning::{Art, Letter, Line, Place, SheetPatch};
use render::Colour;
use render::Palettes;
use rooms::doors::Doors;
use session::progress::Progress;
use types::options::Language;
use types::{Area, BossKind, Look, Pair};

use crate::production::shaft::passage_fade;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Content {
    art: Art,
    #[serde(skip_serializing)]
    heading: Vec<PositionedGlyph>,
    #[serde(skip_serializing)]
    english: Vec<WarningEnglishCell>,
    language: Language,
}

impl Content {
    #[must_use]
    pub fn new(art: Art, language: Language) -> Option<Self> {
        if language != Language::English || art.english.is_empty() {
            return None;
        }
        let heading = positioned_line(&art.heading)?;
        let english = art
            .english
            .iter()
            .map(|letter| {
                Some(WarningEnglishCell {
                    cell: position(letter.place),
                    glyph: match letter.glyph {
                        Some(cell) => Some(cell.look()?),
                        None => None,
                    },
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            art,
            heading,
            english,
            language,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub state: WarningState,
    pub art: Vec<SheetPatch>,
    pub text: Vec<Letter>,
    pub music: Option<sound::MusicRequest>,
    pub stroke: Option<WarningStroke>,
    pub activation: Option<EscapeActivation>,
    pub glow: Vec<(usize, Colour)>,
}

impl Output {
    #[must_use]
    pub const fn progress_report(&self) -> Option<session::progress::Report> {
        match self.activation {
            Some(EscapeActivation {
                defeat: CeresDefeat::MainBoss,
                ..
            }) => Some(session::progress::Report::Defeated {
                area: Area::Ceres,
                boss: BossKind::MainBoss,
            }),
            None => None,
        }
    }

    pub(super) fn countdown_start(&self) -> Result<Option<hud::StartTime>, Fault> {
        let Some(activation) = self.activation else {
            return Ok(None);
        };
        let time = activation.countdown;
        if time.hundredths != 0 {
            return Err(Fault::Actor(ActorFault::WARNING_STATE));
        }
        Ok(Some(
            hud::StartTime::new(time.minutes, time.seconds)
                .ok_or(Fault::Actor(ActorFault::WARNING_STATE))?,
        ))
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

pub(super) fn countdown_input(hud: &HudFrame, output: Option<&Output>) -> Result<HudFrame, Fault> {
    let Some(output) = output else {
        return Ok(*hud);
    };
    Ok(HudFrame {
        countdown_starts: output.countdown_start()?,
        ..*hud
    })
}

pub(super) fn run(
    mut state: WarningState,
    content: &Content,
    (frame, mode): (frame::State, WarningTurnMode),
    (doors, palette): (&Doors, &Palettes),
) -> Result<Output, Fault> {
    let bad = || Fault::Actor(ActorFault::WARNING_STATE);
    let colours = |origin: usize| {
        let [_, slot_one, _, slot_three] = *palette.current.0.get(origin..)?.first_chunk::<4>()?;
        Some(WarningColourPair {
            slot_one,
            slot_three,
        })
    };
    let foreground = WarningForeground {
        palette_zero: colours(0).ok_or_else(bad)?,
        palette_one: colours(16).ok_or_else(bad)?,
    };
    let sprites = content
        .art
        .sprites
        .each_ref()
        .map(|patch| update(WarningSheet::Sprites, patch));
    let lettering_and_doors = content
        .art
        .foreground
        .each_ref()
        .map(|patch| update(WarningSheet::Foreground, &patch.patch));
    let runs: Vec<Vec<_>> = warning_schedule(&sprites, &lettering_and_doors)
        .into_iter()
        .map(|run| run.into_iter().copied().collect())
        .collect();
    let schedule: Vec<&[_]> = runs.iter().map(Vec::as_slice).collect();
    let model = WarningContent {
        schedule: &schedule,
        heading: &content.heading,
        subtitle: &[],
        english: &content.english,
        glow_palettes: &content.art.glow,
    };
    let effects = step_warning(
        &mut state,
        WarningInputs {
            mode,
            finished: GameFrames(frame.finished_frames),
            fade_steps: FadeSteps::taken(passage_fade(doors).map_err(|_| bad())?),
            language: content.language,
            foreground,
        },
        &model,
    );
    let glow = effects
        .picture
        .colours
        .iter()
        .map(|write| {
            let position = usize::from(write.palette.number())
                .saturating_mul(16)
                .saturating_add(usize::from(write.slot));
            (position, write.colour)
        })
        .collect();
    let art = effects
        .picture
        .art
        .iter()
        .map(|patch| {
            Some(SheetPatch {
                first: TileRef(u16::try_from(patch.first_tile).ok()?),
                tiles: TileSheet(patch.tiles.to_vec()),
            })
        })
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    let text = effects
        .picture
        .text()
        .flat_map(|write| {
            write.cells.iter().map(move |glyph| {
                Some(Letter {
                    place: Place {
                        column: u8::try_from(glyph.cell.x).ok()?,
                        row: u8::try_from(glyph.cell.y).ok()?,
                    },
                    glyph: Some(cell(glyph.glyph, write.palette.number())),
                    rest: 0,
                })
            })
        })
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    Ok(Output {
        state,
        art,
        text,
        music: effects.music,
        stroke: effects.stroke,
        activation: effects.activation,
        glow,
    })
}

pub(super) fn show_glow(output: &Output, palette: &mut Palettes) -> Result<(), Fault> {
    for &(position, colour) in &output.glow {
        *palette
            .current
            .0
            .get_mut(position)
            .ok_or(Fault::Actor(ActorFault::WARNING_STATE))? = colour;
    }
    Ok(())
}

fn update(sheet: WarningSheet, patch: &SheetPatch) -> WarningArtUpdate<'_, Tile> {
    WarningArtUpdate {
        sheet,
        first_tile: usize::from(patch.first.0),
        tiles: &patch.tiles.0,
    }
}

fn positioned_line(line: &Line) -> Option<Vec<PositionedGlyph>> {
    line.cells
        .iter()
        .enumerate()
        .map(|(offset, &glyph)| {
            let mut cell = position(line.first);
            cell.x = cell.x.checked_add(u16::try_from(offset).ok()?)?;
            Some(PositionedGlyph {
                cell,
                glyph: glyph.look()?,
            })
        })
        .collect()
}

const fn cell(look: Look, palette: u8) -> Cell {
    Cell::from_look(look, PaletteRow(palette), BackgroundPriority::Front)
}

fn position(place: Place) -> Pair<u16> {
    Pair {
        x: u16::from(place.column),
        y: u16::from(place.row),
    }
}
