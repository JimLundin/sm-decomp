use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::{ceres, movement};
use game::production::played;
use types::Hitbox;

pub(crate) fn seed(seed: &[u8]) -> Result<Vec<actors::door::CeresDoor>, Outcome> {
    let slots = ceres::doors(seed)?;
    let roster = movement::roster_slots(seed)?;
    let refuse = |dependency: &str| Outcome::Unsupported {
        cut: None,
        dependency: dependency.into(),
    };
    if slots.iter().any(|slot| roster.contains(&slot.index())) {
        return Err(refuse(
            "played seed holds a Ceres door among the held actor boxes",
        ));
    }
    let first_door = slots.iter().map(|slot| slot.index()).min();
    if matches!(first_door, Some(door) if roster.iter().any(|&held| held > door)) {
        return Err(refuse(
            "played seed holds an actor box in a slot after a Ceres door's",
        ));
    }
    slots
        .into_iter()
        .map(|slot| ceres::seed(seed, slot))
        .collect()
}

pub(crate) fn seed_with_roster(
    seed: &[u8],
    native_boxes: &[Hitbox],
    return_fetch: Option<&super::seed::ReturnFetch>,
    rules: &actors::population::rules::Rules,
) -> Result<(Vec<actors::door::CeresDoor>, bool), Outcome> {
    let slots = ceres::doors(seed)?;
    let roster = movement::roster_slots(seed)?;
    let refuse = |dependency: &str| Outcome::Unsupported {
        cut: None,
        dependency: dependency.into(),
    };
    let owns_roster = slots.iter().any(|slot| roster.contains(&slot.index()));
    let first_door = slots.iter().map(|slot| slot.index()).min();
    if owns_roster {
        if (return_fetch.is_none() && super::passage::passing(seed)?)
            || roster
                .iter()
                .any(|&index| !slots.iter().any(|slot| slot.index() == index))
            || roster.array_windows().any(|[first, next]| first >= next)
        {
            return Err(refuse(
                "played seed holds a Ceres door among the held actor boxes",
            ));
        }
    } else if matches!(first_door, Some(door) if roster.iter().any(|&held| held > door)) {
        return Err(refuse(
            "played seed holds an actor box in a slot after a Ceres door's",
        ));
    }
    let doors = slots
        .into_iter()
        .map(|slot| ceres::seed(seed, slot))
        .collect::<Result<Vec<_>, _>>()?;
    if owns_roster
        && return_fetch.is_none()
        && !doors
            .iter()
            .filter_map(|door| door.blocking(rules))
            .eq(native_boxes.iter().copied())
    {
        return Err(refuse(
            "played seed Ceres door boxes differ from the roster",
        ));
    }
    Ok((doors, owns_roster))
}

pub(crate) fn expected(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    Ok(observations(
        ceres::doors(wram)?
            .into_iter()
            .map(|slot| {
                let mut parts = ceres::expected(wram, slot)?;
                parts.push(ceres::drawn_with_ridley(wram, slot)?);
                Ok(parts)
            })
            .collect::<Result<_, _>>()?,
    ))
}

pub(crate) fn actual(station: &played::station::State) -> Vec<Observation> {
    observations(
        station
            .doors()
            .map(|door| {
                let mut parts = ceres::initial(door);
                parts.push(ceres::drawn_with_ridley_observation(i64::from(
                    ceres::drawn_with_ridley_of(door),
                )));
                parts
            })
            .collect(),
    )
}

fn observations(doors: Vec<Vec<Observation>>) -> Vec<Observation> {
    let count = i64::try_from(doors.len()).unwrap_or(i64::MAX);
    let mut fields = Vec::from([Observation::quantity("ceres.doors", count)]);
    for (place, parts) in doors.into_iter().enumerate() {
        fields.extend(parts.into_iter().map(|part| Observation {
            field: part.field.replacen("ceres.", &format!("ceres.{place}."), 1),
            bytes: part.bytes,
        }));
    }
    fields
}
