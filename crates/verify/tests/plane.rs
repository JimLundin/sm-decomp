use std::num::Wrapping;

use canonical::{DecodeError, from_raw_bytes, try_to_bytes};
use render::plane::{PlaneAngle, PlaneMatrix, PlanePose, PlaneZoom, transform};
use serde::Deserialize;
use types::{Fixed, Pair};
const VECTORS: &str = include_str!("../../../scenarios/vectors/plane.toml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cases {
    vector: Vec<TransformCase>,
    zoom: Vec<ZoomCase>,
}

#[derive(Deserialize)]
struct TransformCase {
    id: String,
    pose: (u8, u16, i32, i32),
    matrix: [i16; 4],
    scroll: [i16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ZoomCase {
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    id: String,
    input: u16,
    expect: ZoomResult,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum ZoomResult {
    Shifted { shift: i16, result: u16 },
    Accepted(u16),
    Refused,
}

#[test]
fn the_shared_plane_obeys_its_spec() -> Result<(), String> {
    let cases: Cases = toml::from_str(VECTORS).map_err(|error| error.to_string())?;
    for case in &cases.vector {
        case.check()?;
    }
    for case in &cases.zoom {
        case.check()?;
    }
    Ok(())
}

fn first_difference<const N: usize>(actual: &[i16; N], expected: &[i16; N]) -> Option<usize> {
    actual
        .iter()
        .zip(expected)
        .position(|(left, right)| left != right)
}

impl TransformCase {
    fn check(&self) -> Result<(), String> {
        let (angle, zoom, x, y) = self.pose;
        let checked_zoom =
            PlaneZoom::new(zoom).ok_or_else(|| format!("{} invalid pose zoom", self.id))?;
        let fixed = |bits: i32| -> Fixed { Wrapping(bits.cast_unsigned()) };
        let actual = transform(PlanePose {
            angle: PlaneAngle(angle),
            zoom: checked_zoom,
            scroll: Pair {
                x: fixed(x),
                y: fixed(y),
            },
        });
        let PlaneMatrix { a, b, c, d } = actual.matrix;
        let Pair {
            x: horizontal,
            y: vertical,
        } = actual.scroll;
        let matrix = [a, b, c, d];
        let scroll = [horizontal, vertical];
        assert_eq!(
            first_difference(&matrix, &self.matrix),
            None,
            "{} matrix",
            self.id
        );
        assert_eq!(
            first_difference(&scroll, &self.scroll),
            None,
            "{} scroll",
            self.id
        );
        Ok(())
    }
}

impl ZoomCase {
    fn check(&self) -> Result<(), String> {
        let id = &self.id;
        let checked =
            || PlaneZoom::new(self.input).ok_or_else(|| format!("{id} invalid input zoom"));
        match self.expect {
            ZoomResult::Shifted {
                shift,
                result: expected,
            } => {
                let actual = checked()?.shifted(shift);
                assert_eq!(actual.get(), expected, "{id} shifted zoom");
            }
            ZoomResult::Accepted(expected) => {
                let zoom = checked()?;
                assert_eq!(zoom.get(), expected, "{id} checked zoom");
                let bytes = self.input.to_le_bytes();
                let saved = try_to_bytes(&zoom)
                    .map_err(|error| format!("{id} saved zoom failed with {error}"))?;
                assert_eq!(saved.as_slice(), bytes, "{id} saved zoom");
                assert_eq!(
                    from_raw_bytes::<PlaneZoom>(&bytes),
                    Ok(zoom),
                    "{id} restored zoom"
                );
            }
            ZoomResult::Refused => {
                assert_eq!(PlaneZoom::new(self.input), None, "{id} checked zoom");
                assert_eq!(
                    from_raw_bytes::<PlaneZoom>(&self.input.to_le_bytes()),
                    Err(DecodeError::Refused),
                    "{id} restored zoom"
                );
            }
        }
        Ok(())
    }
}
