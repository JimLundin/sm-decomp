use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, SlotField};
use actors::door::figure::{Figure, FigureLook};
use actors::door::phase::{Phase, Quarter};
use actors::door::{
    CeresDoor, DoorProgram, DoorVariant, Presentation, RidleyDraw, Solidity, Visibility,
};
use core::num::Wrapping;
use types::program::{At, Cursor, Frames, Step, StepIndex};
use types::{Pair, Side};

#[derive(Clone, Copy)]
pub(crate) struct Slot(pub(crate) u16);

impl Slot {
    pub(crate) const fn index(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for Slot {
    type Error = Outcome;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        if value < SLOTS {
            Ok(Self(value))
        } else {
            Err(data_failure(None, "Ceres actor slot"))
        }
    }
}

pub(super) fn word(wram: &[u8], slot: Slot, field: SlotField) -> Result<u16, Outcome> {
    source::ENEMY_DATA
        .word(field, slot.0)
        .and_then(|field| field.read(wram))
        .map_err(|_| data_failure(None, "Ceres actor observation"))
}

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

const SPECIES: u16 = 0xE23F;
const SLOTS: u16 = 32;

const SHAFT_OVERLAY: u16 = 2;
const HIDDEN: u16 = 0x0100;
const INTANGIBLE: u16 = 0x0400;

pub(crate) fn doors(wram: &[u8]) -> Result<Vec<Slot>, Outcome> {
    (0..SLOTS)
        .map(Slot)
        .filter_map(|slot| {
            let door = || {
                Ok(word(wram, slot, source::ENEMY_SPECIES)? == SPECIES
                    && word(wram, slot, source::ENEMY_PARAMETER_1)? != SHAFT_OVERLAY)
            };
            match door() {
                Ok(true) => Some(Ok(slot)),
                Ok(false) => None,
                Err(outcome) => Some(Err(outcome)),
            }
        })
        .collect()
}

pub(super) fn shaft_overlay_slot(wram: &[u8]) -> Result<Option<Slot>, Outcome> {
    for slot in (0..SLOTS).map(Slot) {
        if word(wram, slot, source::ENEMY_SPECIES)? == SPECIES
            && word(wram, slot, source::ENEMY_PARAMETER_1)? == SHAFT_OVERLAY
        {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

#[cfg(test)]
pub(crate) fn shaft_overlay(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(shaft_overlay_slot(wram)?.is_some())
}

fn identity(wram: &[u8], slot: Slot) -> Result<DoorVariant, Outcome> {
    if word(wram, slot, source::ENEMY_SPECIES)? != SPECIES {
        return Err(unsupported("Ceres door actor identity"));
    }
    match word(wram, slot, source::ENEMY_PARAMETER_1)? {
        0 => Ok(DoorVariant::DoorRight),
        1 => Ok(DoorVariant::DoorLeft),
        3 => Ok(DoorVariant::RidleyDoor),
        4 => Ok(DoorVariant::ShaftDoor),
        5 => Ok(DoorVariant::WallLeft),
        6 => Ok(DoorVariant::WallRight),
        _ => Err(unsupported("Ceres actor kind")),
    }
}

fn phase(wram: &[u8], slot: Slot, variant: DoorVariant) -> Result<Phase, Outcome> {
    use DoorVariant::{DoorLeft, DoorRight, RidleyDoor, ShaftDoor, WallLeft, WallRight};
    let instruction = word(wram, slot, source::ENEMY_INSTRUCTION)?;
    let phase = match (variant, instruction) {
        (DoorRight, 0xF56C)
        | (DoorLeft, 0xF5BE)
        | (ShaftDoor, 0xF61A)
        | (RidleyDoor, 0xF53A)
        | (WallLeft, 0xF62A)
        | (WallRight, 0xF634) => Phase::Placed,
        (RidleyDoor, 0xF542) => Phase::Lingering,
        (RidleyDoor, 0xF54A) => Phase::Slamming(Quarter::First),
        (RidleyDoor, 0xF54E) => Phase::Slamming(Quarter::Second),
        (RidleyDoor, 0xF552) => Phase::Slamming(Quarter::Third),
        (RidleyDoor, 0xF556) => Phase::Slamming(Quarter::Fourth),
        (RidleyDoor, 0xF55C) => Phase::Slammed,
        (RidleyDoor, 0xF562) => Phase::Locked,
        (WallLeft, 0xF630) | (WallRight, 0xF63A) => {
            if word(wram, slot, source::ENEMY_PROPERTIES)? & HIDDEN == 0 {
                Phase::Standing
            } else {
                Phase::Unseen
            }
        }
        (ShaftDoor, 0xF626) => Phase::Wall,
        (DoorRight | RidleyDoor, 0xF574..=0xF5B6) | (DoorLeft | ShaftDoor, 0xF5C6..=0xF608) => {
            ordinary_phase(instruction)?
        }
        _ => return Err(unsupported("Ceres phase observation")),
    };
    Ok(phase)
}

fn ordinary_phase(instruction: u16) -> Result<Phase, Outcome> {
    Ok(match instruction {
        0xF574 | 0xF5C6 => Phase::Starting,
        0xF57C | 0xF5CE => Phase::Open,
        0xF58C | 0xF5DE => Phase::Closing(Quarter::First),
        0xF590 | 0xF5E2 => Phase::Closing(Quarter::Second),
        0xF594 | 0xF5E6 => Phase::Closing(Quarter::Third),
        0xF598 | 0xF5EA => Phase::Closing(Quarter::Fourth),
        0xF5A0 | 0xF5F2 => Phase::Closed,
        0xF5AA | 0xF5FC => Phase::Opening(Quarter::First),
        0xF5AE | 0xF600 => Phase::Opening(Quarter::Second),
        0xF5B2 | 0xF604 => Phase::Opening(Quarter::Third),
        0xF5B6 | 0xF608 => Phase::Opening(Quarter::Fourth),
        _ => return Err(unsupported("Ceres phase observation")),
    })
}

pub(super) fn position(wram: &[u8], slot: Slot) -> Result<Pair<types::Px>, Outcome> {
    Ok(Pair {
        x: Wrapping(word(wram, slot, source::ENEMY_X_POS)?),
        y: Wrapping(word(wram, slot, source::ENEMY_Y_POS)?),
    })
}

pub(crate) fn placed_wall(
    wram: &[u8],
    slot: Slot,
) -> Result<Option<(Side, Pair<types::Px>)>, Outcome> {
    let variant = identity(wram, slot)?;
    Ok(
        if matches!(variant, DoorVariant::WallLeft | DoorVariant::WallRight)
            && phase(wram, slot, variant)? == Phase::Placed
        {
            Some((variant.facing(), position(wram, slot)?))
        } else {
            None
        },
    )
}

fn show(program: &DoorProgram, variant: DoorVariant, phase: Phase) -> Result<At, Outcome> {
    if phase == Phase::Placed {
        return Ok(At::Before(program.entry(variant)));
    }
    let mut found = program
        .rows()
        .0
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            let Step::Show { shows, .. } = row else {
                return None;
            };
            if shows.variant.facing() == variant.facing() && shows.presentation.phase == phase {
                Some(At::On(StepIndex(index)))
            } else {
                None
            }
        });
    match (found.next(), found.next()) {
        (Some(at), None) => Ok(at),
        _ => Err(unsupported("Ceres door show identity")),
    }
}

pub(crate) fn seed(wram: &[u8], slot: Slot, program: &DoorProgram) -> Result<CeresDoor, Outcome> {
    let variant = identity(wram, slot)?;
    let presented = read_presentation(wram, slot, variant)?;
    let door = CeresDoor {
        variant,
        position: position(wram, slot)?,
        cursor: Cursor {
            at: show(program, variant, presented.phase)?,
            hold: wait(wram, slot)?,
            counter: None,
        },
    };
    if door.presentation(program) != Some(&presented) {
        return Err(unsupported("Ceres door presentation at seed"));
    }
    Ok(door)
}

fn wait(wram: &[u8], slot: Slot) -> Result<Frames, Outcome> {
    Frames::new(word(wram, slot, source::ENEMY_INSTRUCTION_TIMER)?)
        .ok_or_else(|| data_failure(None, "Ceres nonzero wait"))
}

const fn quarter(value: Quarter) -> i64 {
    match value {
        Quarter::First => 1,
        Quarter::Second => 2,
        Quarter::Third => 3,
        Quarter::Fourth => 4,
    }
}

const fn phase_value(value: Phase) -> i64 {
    match value {
        Phase::Placed => 0,
        Phase::Starting => 1,
        Phase::Open => 2,
        Phase::Closing(part) => 10_i64.saturating_add(quarter(part)),
        Phase::Closed => 3,
        Phase::Opening(part) => 20_i64.saturating_add(quarter(part)),
        Phase::Wall => 4,
        Phase::Lingering => 5,
        Phase::Locked => 6,
        Phase::Slammed => 7,
        Phase::Slamming(part) => 30_i64.saturating_add(quarter(part)),
        Phase::Standing => 8,
        Phase::Unseen => 9,
    }
}

const fn figure_value(figure: Option<Figure>) -> i64 {
    match figure {
        None => 0,
        Some(Figure { look, facing }) => {
            let side: i64 = match facing {
                Side::Left => 0,
                Side::Right => 10,
            };
            side.saturating_add(match look {
                FigureLook::Closed => 1,
                FigureLook::Ajar1 => 2,
                FigureLook::Ajar2 => 3,
                FigureLook::Ajar3 => 4,
                FigureLook::Open => 5,
                FigureLook::Side => 6,
            })
        }
    }
}

fn read_presentation(
    wram: &[u8],
    slot: Slot,
    variant: DoorVariant,
) -> Result<Presentation, Outcome> {
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open, Side as Wall};
    let left = |look| {
        Some(Figure {
            facing: Side::Left,
            look,
        })
    };
    let right = |look| {
        Some(Figure {
            facing: Side::Right,
            look,
        })
    };
    let figure = match word(wram, slot, source::ENEMY_SPRITEMAP)? {
        0x804D => None,
        0xF95F => left(Closed),
        0xF989 => left(Ajar1),
        0xF9B3 => left(Ajar2),
        0xF9D3 => left(Ajar3),
        0xF9F3 => left(Open),
        0xFA13 => right(Closed),
        0xFA3D => right(Ajar1),
        0xFA67 => right(Ajar2),
        0xFA87 => right(Ajar3),
        0xFAA7 => right(Open),
        0xFACE => left(Wall),
        0xFB2F => right(Wall),
        _ => return Err(unsupported("Ceres figure observation")),
    };
    let properties = word(wram, slot, source::ENEMY_PROPERTIES)?;
    Ok(Presentation {
        phase: phase(wram, slot, variant)?,
        figure,
        visibility: if properties & HIDDEN == 0 {
            Visibility::Shown
        } else {
            Visibility::Hidden
        },
        solidity: if properties & INTANGIBLE == 0 {
            Solidity::Solid
        } else {
            Solidity::Passable
        },
        ridley_draw: if word(wram, slot, source::ENEMY_AI_VARIABLES[1])? == 0 {
            RidleyDraw::Separate
        } else {
            RidleyDraw::WithRidley
        },
    })
}

pub(crate) fn expected(wram: &[u8], slot: Slot) -> Result<Vec<Observation>, Outcome> {
    let show = read_presentation(wram, slot, identity(wram, slot)?)?;
    Ok(observations(show, wait(wram, slot)?))
}

pub(crate) fn initial(
    state: &CeresDoor,
    program: &DoorProgram,
) -> Result<Vec<Observation>, Outcome> {
    let show = state
        .presentation(program)
        .ok_or_else(|| unsupported("Ceres door cursor"))?;
    Ok(observations(*show, state.cursor.hold))
}

fn observations(show: Presentation, wait: Frames) -> Vec<Observation> {
    [
        ("ceres.phase", phase_value(show.phase)),
        ("ceres.wait", i64::from(wait.get())),
        ("ceres.figure", figure_value(show.figure)),
        (
            "ceres.shown",
            i64::from(show.visibility == Visibility::Shown),
        ),
        ("ceres.solid", i64::from(show.solidity == Solidity::Solid)),
        (
            "ceres.drawn-with-ridley",
            i64::from(show.ridley_draw == RidleyDraw::WithRidley),
        ),
    ]
    .into_iter()
    .map(|(field, value)| Observation::quantity(field, value))
    .collect()
}

#[cfg(test)]
mod tests;
