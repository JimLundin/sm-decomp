use super::{
    compare::Observation, data_failure, index::NativeProjection, native_search::Coordinates,
    result::Outcome,
};
use player::movement::Direction;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::Path;

const REACHED: &str = "movement.reached.complete";
const INSIDE: &str = "movement.inside";
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Xy<T> {
    x: T,
    y: T,
}
#[derive(PartialEq, Eq, Serialize, Deserialize)]
enum Way {
    Down,
    Left,
    Right,
    Up,
    Look,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reached {
    cell: Xy<u16>,
    way: Way,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum MovementSkip {
    Absent,
    Present,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum SkipReason {
    FacingPlayer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    format: u16,
    id: String,
    source_start: u64,
    source_completion: u64,
    video_frame: u64,
    movement_skip_status: MovementSkip,
    movement_skip: Option<SkipReason>,
    #[serde(default)]
    reached: Vec<Reached>,
    inside: Vec<Xy<u16>>,
}
impl Receipt {
    const fn has_consistent_skip(&self) -> bool {
        matches!(
            (self.movement_skip_status, &self.movement_skip),
            (MovementSkip::Absent, None) | (MovementSkip::Present, Some(_))
        )
    }
}

struct Body {
    reached: Vec<Reached>,
    inside: Vec<Xy<u16>>,
}
const fn cell(value: types::Cell) -> Xy<u16> {
    Xy {
        x: value.x,
        y: value.y,
    }
}
const fn way(value: types::Way) -> Way {
    match value {
        types::Way::Look => Way::Look,
        types::Way::Move(direction) => match direction {
            Direction::Down => Way::Down,
            Direction::Left => Way::Left,
            Direction::Right => Way::Right,
            Direction::Up => Way::Up,
        },
    }
}
fn observation<T: Serialize>(field: &str, value: &T) -> Result<Observation, Outcome> {
    #[derive(Serialize)]
    struct Value<T> {
        value: T,
    }
    let bytes = toml::to_string(&Value { value })
        .map_err(|_| data_failure(None, "touched cells receipt encoding"))?
        .into_bytes();
    Ok(Observation {
        field: field.to_owned(),
        bytes,
    })
}
impl Body {
    fn observations(&self) -> Result<Vec<Observation>, Outcome> {
        Ok(Vec::from([
            observation(REACHED, &self.reached)?,
            observation(INSIDE, &self.inside)?,
        ]))
    }
}
pub(crate) fn actual(value: &player::movement::Outcome) -> Result<Vec<Observation>, Outcome> {
    Body {
        reached: value
            .reached_touches()
            .into_iter()
            .map(|touch| Reached {
                cell: cell(touch.cell),
                way: way(touch.way),
            })
            .collect(),
        inside: value.inside_cells().into_iter().map(cell).collect(),
    }
    .observations()
}
pub(crate) fn initial() -> Result<Vec<Observation>, Outcome> {
    Body {
        reached: Vec::new(),
        inside: Vec::new(),
    }
    .observations()
}
pub(crate) fn expected(
    root: &Path,
    projection: &NativeProjection,
    coordinates: Coordinates,
) -> Result<Vec<Observation>, Outcome> {
    let pins = std::fs::read(root.join("packet-pins.txt"))
        .map_err(|_| data_failure(None, "touched cells expectation manifest"))?;
    if crate::lock::Sha256::try_from(projection.sha256.as_str()).ok()
        == Some(crate::lock::Sha256::of(&pins))
    {
        pinned_expected(root, pins, projection, coordinates)
    } else {
        Err(data_failure(
            None,
            "touched cells expectation admission pin",
        ))
    }
}

fn pinned_expected(
    root: &Path,
    pins: Vec<u8>,
    projection: &NativeProjection,
    coordinates: Coordinates,
) -> Result<Vec<Observation>, Outcome> {
    let pin_text = String::from_utf8(pins)
        .map_err(|_| data_failure(None, "touched cells manifest encoding"))?;
    let bytes = super::native_search::pinned(root, &pin_text, &projection.member)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| data_failure(None, "touched cells expectation encoding"))?;
    let receipt: Receipt = toml::from_str(&text)
        .map_err(|_| data_failure(None, "touched cells expectation schema"))?;
    if receipt.format != 1
        || receipt.id.is_empty()
        || receipt.source_start != coordinates.source_start_index
        || receipt.source_completion != coordinates.source_completion_index
        || receipt.video_frame != coordinates.video_frame
        || !receipt.has_consistent_skip()
    {
        Err(data_failure(None, "touched cells expectation coordinates"))
    } else {
        Body {
            reached: receipt.reached,
            inside: receipt.inside,
        }
        .observations()
    }
}

pub(crate) fn difference(field: &str, expected: &[u8], actual: &[u8]) -> Option<String> {
    match field {
        REACHED => first_difference(expected, actual, reached_difference),
        INSIDE => first_difference(expected, actual, axis),
        _ => None,
    }
}

fn reached_difference(expected: &Reached, actual: &Reached) -> Option<String> {
    match axis(&expected.cell, &actual.cell) {
        Some(axis) => Some(format!(".cell{axis}")),
        None => {
            if expected.way == actual.way {
                None
            } else {
                Some(String::from(".way"))
            }
        }
    }
}

fn axis(expected: &Xy<u16>, actual: &Xy<u16>) -> Option<String> {
    if expected.x == actual.x {
        vertical(expected, actual)
    } else {
        Some(String::from(".x"))
    }
}

fn vertical(expected: &Xy<u16>, actual: &Xy<u16>) -> Option<String> {
    if expected.y == actual.y {
        None
    } else {
        Some(String::from(".y"))
    }
}

fn first_difference<T: DeserializeOwned>(
    expected: &[u8],
    actual: &[u8],
    differs: impl Fn(&T, &T) -> Option<String>,
) -> Option<String> {
    #[derive(Deserialize)]
    struct Value<T> {
        value: Vec<T>,
    }
    let read = |bytes| {
        toml::from_str::<Value<T>>(std::str::from_utf8(bytes).ok()?)
            .ok()
            .map(|document| document.value)
    };
    let expected_value = read(expected)?;
    let actual_value = read(actual)?;
    if expected_value.len() == actual_value.len() {
        expected_value
            .iter()
            .zip(&actual_value)
            .enumerate()
            .find_map(|(index, (expected_item, actual_item))| {
                differs(expected_item, actual_item).map(|path| format!("[{index}]{path}"))
            })
    } else {
        Some(String::from(".count"))
    }
}

#[cfg(test)]
mod tests;
