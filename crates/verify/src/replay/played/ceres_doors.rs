use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::{ceres, data_failure, movement};
use actors::door::DoorProgram;
use game::production::played;
use types::Hitbox;

pub(crate) fn seed(
    seed: &[u8],
    program: &DoorProgram,
) -> Result<Vec<actors::door::CeresDoor>, Outcome> {
    let slots = ceres::doors(seed)?;
    let roster = movement::roster_slots(seed)?;
    if slots.iter().any(|slot| roster.contains(&slot.index())) {
        Err(refused(
            "played seed holds a Ceres door among the held actor boxes",
        ))
    } else {
        Ok(())
    }?;
    let first_door = slots.iter().map(|slot| slot.index()).min();
    if matches!(first_door, Some(door) if roster.iter().any(|&held| held > door)) {
        Err(refused(
            "played seed holds an actor box in a slot after a Ceres door's",
        ))
    } else {
        slots
            .into_iter()
            .map(|slot| ceres::seed(seed, slot, program))
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Roster {
    CeresDoors,
    HeldBoxes,
}

pub(super) struct SlottedDoor {
    pub(super) slot: ceres::Slot,
    pub(super) door: actors::door::CeresDoor,
}

pub(super) struct SeededDoors {
    pub(super) doors: Vec<SlottedDoor>,
    pub(super) roster: Roster,
}

fn refused(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.into(),
    }
}

fn active_roster(
    seed: &[u8],
    return_fetch: Option<&super::seed::ReturnFetch>,
    slots: &[ceres::Slot],
    roster: &[u16],
) -> Result<Roster, Outcome> {
    let active_roster = if slots.iter().any(|slot| roster.contains(&slot.index())) {
        Roster::CeresDoors
    } else {
        Roster::HeldBoxes
    };
    let first_door = slots.iter().map(|slot| slot.index()).min();
    match active_roster {
        Roster::CeresDoors => {
            if (return_fetch.is_none()
                && super::passage::observed(seed)? == super::passage::Observed::Passing)
                || roster
                    .iter()
                    .any(|&index| !slots.iter().any(|slot| slot.index() == index))
                || roster.array_windows().any(|[first, next]| first >= next)
            {
                Err(refused(
                    "played seed holds a Ceres door among the held actor boxes",
                ))
            } else {
                Ok(())
            }
        }
        Roster::HeldBoxes => {
            if matches!(first_door, Some(door) if roster.iter().any(|&held| held > door)) {
                Err(refused(
                    "played seed holds an actor box in a slot after a Ceres door's",
                ))
            } else {
                Ok(())
            }
        }
    }?;
    Ok(active_roster)
}

pub(super) fn seed_with_roster(
    seed: &[u8],
    native_boxes: &[Hitbox],
    return_fetch: Option<&super::seed::ReturnFetch>,
    content: &game::production::RoomAdmission,
) -> Result<SeededDoors, Outcome> {
    let rules = &content.rules().ceres;
    let program = &content.content().door_program;
    let slots = ceres::doors(seed)?;
    let roster = movement::roster_slots(seed)?;
    let active_roster = active_roster(seed, return_fetch, &slots, &roster)?;
    let doors = slots
        .into_iter()
        .map(|slot| ceres::seed(seed, slot, program).map(|door| SlottedDoor { slot, door }))
        .collect::<Result<Vec<SlottedDoor>, Outcome>>()?;
    if active_roster == Roster::CeresDoors
        && return_fetch.is_none()
        && !doors
            .iter()
            .filter_map(|slotted| slotted.door.blocking(rules, program))
            .eq(native_boxes.iter().copied())
    {
        Err(refused(
            "played seed Ceres door boxes differ from the roster",
        ))
    } else {
        Ok(SeededDoors {
            doors,
            roster: active_roster,
        })
    }
}

pub(crate) fn expected(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    Result::and_then(
        ceres::doors(wram)?
            .into_iter()
            .map(|slot| ceres::expected(wram, slot))
            .collect(),
        observations,
    )
}

pub(crate) fn actual(
    station: &played::station::State,
    program: &DoorProgram,
) -> Result<Vec<Observation>, Outcome> {
    station
        .doors()
        .map(|door| ceres::initial(door, program))
        .collect::<Result<_, _>>()
        .and_then(observations)
}

fn observations(doors: Vec<Vec<Observation>>) -> Result<Vec<Observation>, Outcome> {
    let count = i64::try_from(doors.len()).map_err(|_| data_failure(None, "Ceres door count"))?;
    Ok(std::iter::once(Observation::quantity("ceres.doors", count))
        .chain(
            doors
                .into_iter()
                .enumerate()
                .flat_map(|(place, parts)| numbered(place, parts)),
        )
        .collect())
}

fn numbered(place: usize, parts: Vec<Observation>) -> Vec<Observation> {
    parts
        .into_iter()
        .map(|part| Observation {
            field: part.field.replacen("ceres.", &format!("ceres.{place}."), 1),
            bytes: part.bytes,
        })
        .collect()
}
