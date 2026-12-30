use std::num::Wrapping;

use canonical::{DecodeError, from_raw_bytes, try_to_bytes};
use render::plane::{PlaneAngle, PlaneMatrix, PlanePose, PlaneTransform, PlaneZoom, transform};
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
    pose: Pose,
    matrix: Matrix,
    scroll: Pair<i16>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pose {
    angle: u8,
    zoom: u16,
    scroll: Pair<i32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Matrix {
    a: i16,
    b: i16,
    c: i16,
    d: i16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ZoomCase {
    entries: Vec<String>,
    source: Source,
    id: String,
    input: u16,
    expect: ZoomResult,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
    Recorded,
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

impl TransformCase {
    fn check(&self) -> Result<(), String> {
        let Pose {
            angle,
            zoom,
            scroll: Pair { x, y },
        } = self.pose;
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
        let Matrix { a, b, c, d } = self.matrix;
        let expected = PlaneTransform {
            matrix: PlaneMatrix { a, b, c, d },
            scroll: self.scroll,
        };
        assert_eq!(actual, expected, "{} transform", self.id);
        Ok(())
    }
}

impl ZoomCase {
    fn check_provenance(&self) {
        let id = &self.id;
        assert_ne!(self.entries.len(), 0, "{id} cites its spec entries");
        let source = if id.starts_with("C-") {
            Source::Constructed
        } else {
            Source::Recorded
        };
        assert_eq!(self.source, source, "{id} source");
    }

    fn check(&self) -> Result<(), String> {
        let id = &self.id;
        self.check_provenance();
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
