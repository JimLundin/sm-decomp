use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, SlotField};
use actors::door::figure::{Figure, FigureLook};
use actors::door::phase::{Phase, Quarter};
use actors::door::{
    CeresDoor, DoorFamily, DoorProgram, DoorVariant, Presentation, RidleyDraw, Solidity, Visibility,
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
        .word(field, slot.index())
        .and_then(|definition| definition.read(wram))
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
        .map(|slot| match word(wram, slot, source::ENEMY_SPECIES)? {
            SPECIES => Ok(match word(wram, slot, source::ENEMY_PARAMETER_1)? {
                SHAFT_OVERLAY => None,
                _ => Some(slot),
            }),
            _ => Ok(None),
        })
        .filter_map(Result::transpose)
        .collect()
}

pub(super) fn shaft_overlay_slot(wram: &[u8]) -> Result<Option<Slot>, Outcome> {
    (0..SLOTS)
        .map(Slot)
        .find_map(|slot| overlay_at(wram, slot).transpose())
        .transpose()
}

fn overlay_at(wram: &[u8], slot: Slot) -> Result<Option<Slot>, Outcome> {
    if word(wram, slot, source::ENEMY_SPECIES)? == SPECIES
        && word(wram, slot, source::ENEMY_PARAMETER_1)? == SHAFT_OVERLAY
    {
        Ok(Some(slot))
    } else {
        Ok(None)
    }
}

fn identity(wram: &[u8], slot: Slot) -> Result<DoorVariant, Outcome> {
    if word(wram, slot, source::ENEMY_SPECIES)? == SPECIES {
        Ok(())
    } else {
        Err(unsupported("Ceres door actor identity"))
    }?;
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
    match (variant, instruction) {
        (DoorRight, 0xF56C)
        | (DoorLeft, 0xF5BE)
        | (ShaftDoor, 0xF61A)
        | (RidleyDoor, 0xF53A)
        | (WallLeft, 0xF62A)
        | (WallRight, 0xF634) => Ok(Phase::Placed),
        (RidleyDoor, 0xF542) => Ok(Phase::Lingering),
        (RidleyDoor, 0xF54A) => Ok(Phase::Slamming(Quarter::First)),
        (RidleyDoor, 0xF54E) => Ok(Phase::Slamming(Quarter::Second)),
        (RidleyDoor, 0xF552) => Ok(Phase::Slamming(Quarter::Third)),
        (RidleyDoor, 0xF556) => Ok(Phase::Slamming(Quarter::Fourth)),
        (RidleyDoor, 0xF55C) => Ok(Phase::Slammed),
        (RidleyDoor, 0xF562) => Ok(Phase::Locked),
        (WallLeft, 0xF630) | (WallRight, 0xF63A) => {
            if word(wram, slot, source::ENEMY_PROPERTIES)? & HIDDEN == 0 {
                Ok(Phase::Standing)
            } else {
                Ok(Phase::Unseen)
            }
        }
        (ShaftDoor, 0xF626) => Ok(Phase::Wall),
        (DoorRight | RidleyDoor, 0xF574..=0xF5B6) | (DoorLeft | ShaftDoor, 0xF5C6..=0xF608) => {
            ordinary_phase(instruction)
        }
        _ => Err(unsupported("Ceres phase observation")),
    }
}

fn ordinary_phase(instruction: u16) -> Result<Phase, Outcome> {
    match instruction {
        0xF574 | 0xF5C6 => Ok(Phase::Starting),
        0xF57C | 0xF5CE => Ok(Phase::Open),
        0xF58C | 0xF5DE => Ok(Phase::Closing(Quarter::First)),
        0xF590 | 0xF5E2 => Ok(Phase::Closing(Quarter::Second)),
        0xF594 | 0xF5E6 => Ok(Phase::Closing(Quarter::Third)),
        0xF598 | 0xF5EA => Ok(Phase::Closing(Quarter::Fourth)),
        0xF5A0 | 0xF5F2 => Ok(Phase::Closed),
        0xF5AA | 0xF5FC => Ok(Phase::Opening(Quarter::First)),
        0xF5AE | 0xF600 => Ok(Phase::Opening(Quarter::Second)),
        0xF5B2 | 0xF604 => Ok(Phase::Opening(Quarter::Third)),
        0xF5B6 | 0xF608 => Ok(Phase::Opening(Quarter::Fourth)),
        _ => Err(unsupported("Ceres phase observation")),
    }
}

pub(super) fn position(wram: &[u8], slot: Slot) -> Result<Pair<types::Px>, Outcome> {
    Ok(Pair {
        x: Wrapping(word(wram, slot, source::ENEMY_X_POS)?),
        y: Wrapping(word(wram, slot, source::ENEMY_Y_POS)?),
    })
}

pub(crate) struct PlacedWall {
    pub(crate) side: Side,
    pub(crate) at: Pair<types::Px>,
}

pub(crate) fn placed_wall(wram: &[u8], slot: Slot) -> Result<Option<PlacedWall>, Outcome> {
    let variant = identity(wram, slot)?;
    Ok(
        if matches!(variant, DoorVariant::WallLeft | DoorVariant::WallRight)
            && phase(wram, slot, variant)? == Phase::Placed
        {
            Some(PlacedWall {
                side: variant.facing(),
                at: position(wram, slot)?,
            })
        } else {
            None
        },
    )
}

fn show(program: &DoorProgram, variant: DoorVariant, phase: Phase) -> Result<At, Outcome> {
    if phase == Phase::Placed {
        Ok(At::Before(program.entry(variant)))
    } else {
        shown_step(program, variant, phase)
    }
}

fn shown_step(program: &DoorProgram, variant: DoorVariant, phase: Phase) -> Result<At, Outcome> {
    let found: Vec<At> = program
        .rows()
        .steps()
        .iter()
        .enumerate()
        .filter(|(_, row)| is_show_of(row, variant, phase))
        .map(|(index, _)| At::On(StepIndex(index)))
        .take(2)
        .collect();
    let single: Result<[At; 1], Vec<At>> = found.try_into();
    match single {
        Ok([at]) => Ok(at),
        Err(_) => Err(unsupported("Ceres door show identity")),
    }
}

fn is_show_of(row: &Step<DoorFamily>, variant: DoorVariant, phase: Phase) -> bool {
    matches!(row, Step::Show { shows, .. }
        if shows.variant().facing() == variant.facing() && shows.presentation().phase == phase)
}

pub(crate) fn seed(wram: &[u8], slot: Slot, program: &DoorProgram) -> Result<CeresDoor, Outcome> {
    let variant = identity(wram, slot)?;
    let observed = read_presentation(wram, slot, variant)?;
    let door = CeresDoor {
        variant,
        position: position(wram, slot)?,
        cursor: Cursor {
            at: show(program, variant, observed.presentation.phase)?,
            hold: wait(wram, slot)?,
            counter: None,
        },
    };
    if modeled_presentation(&door, program) == Some(observed) {
        Ok(door)
    } else {
        Err(unsupported("Ceres door presentation at seed"))
    }
}

fn wait(wram: &[u8], slot: Slot) -> Result<Frames, Outcome> {
    Frames::new(word(wram, slot, source::ENEMY_INSTRUCTION_TIMER)?)
        .ok_or_else(|| data_failure(None, "Ceres nonzero wait"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct DoorObservation {
    presentation: Presentation,
    ridley_draw: RidleyDraw,
}

fn figure(spritemap: u16) -> Result<Option<Figure>, Outcome> {
    use FigureLook::{Ajar1, Ajar2, Ajar3, Closed, Open};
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
    match spritemap {
        0x804D => Ok(None),
        0xF95F => Ok(left(Closed)),
        0xF989 => Ok(left(Ajar1)),
        0xF9B3 => Ok(left(Ajar2)),
        0xF9D3 => Ok(left(Ajar3)),
        0xF9F3 => Ok(left(Open)),
        0xFA13 => Ok(right(Closed)),
        0xFA3D => Ok(right(Ajar1)),
        0xFA67 => Ok(right(Ajar2)),
        0xFA87 => Ok(right(Ajar3)),
        0xFAA7 => Ok(right(Open)),
        0xFACE => Ok(left(FigureLook::Side)),
        0xFB2F => Ok(right(FigureLook::Side)),
        _ => Err(unsupported("Ceres figure observation")),
    }
}

fn read_presentation(
    wram: &[u8],
    slot: Slot,
    variant: DoorVariant,
) -> Result<DoorObservation, Outcome> {
    let figure = figure(word(wram, slot, source::ENEMY_SPRITEMAP)?)?;
    let properties = word(wram, slot, source::ENEMY_PROPERTIES)?;
    Ok(DoorObservation {
        presentation: Presentation {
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
    observations(show, wait(wram, slot)?)
}

pub(crate) fn initial(
    state: &CeresDoor,
    program: &DoorProgram,
) -> Result<Vec<Observation>, Outcome> {
    let show =
        modeled_presentation(state, program).ok_or_else(|| unsupported("Ceres door cursor"))?;
    observations(show, state.cursor.hold)
}

fn modeled_presentation(door: &CeresDoor, program: &DoorProgram) -> Option<DoorObservation> {
    let show = door.presentation(program).copied()?;
    Some(DoorObservation {
        presentation: show,
        ridley_draw: show.ridley_draw(door.kind()),
    })
}

fn observations(observed: DoorObservation, wait: Frames) -> Result<Vec<Observation>, Outcome> {
    let show = observed.presentation;
    Ok(Vec::from([
        Observation::encoded("ceres.phase", &show.phase)?,
        Observation::quantity("ceres.wait", i64::from(wait.get())),
        Observation::encoded("ceres.figure", &show.figure)?,
        Observation::encoded("ceres.shown", &show.visibility)?,
        Observation::encoded("ceres.solid", &show.solidity)?,
        Observation::encoded("ceres.drawn-with-ridley", &observed.ridley_draw)?,
    ]))
}

#[cfg(test)]
mod tests;
