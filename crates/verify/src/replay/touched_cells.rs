use super::{
    compare::Observation, data_failure, index::NativeProjection, native_search::Coordinates,
    result::Outcome,
};
use player::movement::Direction;
use serde::de::{DeserializeOwned, IgnoredAny};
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
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum MovementSkip {
    Absent,
    Present,
}

impl From<bool> for MovementSkip {
    fn from(present: bool) -> Self {
        if present { Self::Present } else { Self::Absent }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    format: u16,
    id: String,
    source_start: u64,
    source_completion: u64,
    video_frame: u64,
    movement_skip_present: MovementSkip,
    #[serde(default)]
    movement_skip: Option<IgnoredAny>,
    #[serde(rename = "work")]
    _work: IgnoredAny,
    #[serde(default, rename = "collision_tests")]
    _collision_tests: Option<IgnoredAny>,
    #[serde(default)]
    reached: Vec<Reached>,
    inside: Vec<Xy<u16>>,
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
    struct Value<'a, T> {
        value: &'a T,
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
            .reached
            .iter()
            .map(|touch| Reached {
                cell: cell(touch.cell),
                way: way(touch.way),
            })
            .collect(),
        inside: value.inside.iter().copied().map(cell).collect(),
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
        != Some(crate::lock::Sha256::of(&pins))
    {
        return Err(data_failure(
            None,
            "touched cells expectation admission pin",
        ));
    }
    let pins = String::from_utf8(pins)
        .map_err(|_| data_failure(None, "touched cells manifest encoding"))?;
    let bytes = super::native_search::pinned(root, &pins, &projection.member)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| data_failure(None, "touched cells expectation encoding"))?;
    let receipt: Receipt = toml::from_str(&text)
        .map_err(|_| data_failure(None, "touched cells expectation schema"))?;
    if receipt.format != 1
        || receipt.id.is_empty()
        || receipt.source_start != coordinates.source_start_index
        || receipt.source_completion != coordinates.source_completion_index
        || receipt.video_frame != coordinates.video_frame
        || receipt.movement_skip_present != MovementSkip::from(receipt.movement_skip.is_some())
    {
        return Err(data_failure(None, "touched cells expectation coordinates"));
    }
    Body {
        reached: receipt.reached,
        inside: receipt.inside,
    }
    .observations()
}

pub(crate) fn difference(field: &str, expected: &[u8], actual: &[u8]) -> Option<String> {
    match field {
        REACHED => first_difference(expected, actual, reached_difference),
        INSIDE => first_difference(expected, actual, |expected: &Xy<u16>, actual| {
            axis(expected, actual).map(String::from)
        }),
        _ => None,
    }
}

fn reached_difference(expected: &Reached, actual: &Reached) -> Option<String> {
    if let Some(axis) = axis(&expected.cell, &actual.cell) {
        return Some(format!(".cell{axis}"));
    }
    if expected.way != actual.way {
        return Some(String::from(".way"));
    }
    None
}

const fn axis(expected: &Xy<u16>, actual: &Xy<u16>) -> Option<&'static str> {
    if expected.x != actual.x {
        Some(".x")
    } else if expected.y != actual.y {
        Some(".y")
    } else {
        None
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
    let (expected, actual) = (read(expected)?, read(actual)?);
    if expected.len() != actual.len() {
        return Some(String::from(".count"));
    }
    expected
        .iter()
        .zip(&actual)
        .enumerate()
        .find_map(|(index, (expected, actual))| {
            differs(expected, actual).map(|path| format!("[{index}]{path}"))
        })
}
