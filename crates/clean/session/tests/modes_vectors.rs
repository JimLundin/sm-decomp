use serde::Deserialize;
use serde::de::IgnoredAny;
use session::modes::{EarlyMiniMap, RunningTurn, running_frame};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    #[serde(rename = "vector")]
    _vector: IgnoredAny,
    running_frame: Vec<RunningVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunningVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    map: EarlyMiniMap,
    order: Vec<String>,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "first")]
    _first: Option<u32>,
    #[serde(rename = "last")]
    _last: Option<u32>,
    #[serde(rename = "holds")]
    _holds: Option<u32>,
    #[serde(rename = "advances")]
    _advances: Option<u32>,
    #[serde(rename = "contact")]
    _contact: Option<u32>,
    #[serde(rename = "wrap")]
    _wrap: Option<u32>,
    #[serde(rename = "map_position_differs")]
    _map_position_differs: Option<bool>,
    #[serde(rename = "map_cells")]
    _map_cells: Option<u32>,
    #[serde(rename = "previous_position")]
    _previous_position: Option<[i32; 2]>,
    #[serde(rename = "early_position")]
    _early_position: Option<[i32; 2]>,
    #[serde(rename = "completed_position")]
    _completed_position: Option<[i32; 2]>,
    #[serde(rename = "map_position")]
    _map_position: Option<[i32; 2]>,
    #[serde(rename = "camera_position_input")]
    _camera_position_input: Option<[i32; 2]>,
}

fn read_vectors() -> Result<VectorFile, String> {
    let text = vector_file::read("modes")?;
    toml::from_str(&text).map_err(|error| error.to_string())
}

#[test]
fn all_running_frames_select_the_expected_turn_order() -> Result<(), String> {
    for vector in read_vectors()?.running_frame {
        let expected = vector
            .order
            .iter()
            .map(|name| turn_named(name))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("{}: {error}", vector.id))?;
        assert_eq!(running_frame(vector.map), expected, "{}: order", vector.id);
    }
    Ok(())
}

fn turn_named(name: &str) -> Result<RunningTurn, String> {
    Ok(match name {
        "Movement" => RunningTurn::Movement,
        "MiniMap" => RunningTurn::MiniMap,
        "Appearance" => RunningTurn::Appearance,
        "Camera" => RunningTurn::Camera,
        _ => return Err(format!("unknown running turn: {name}")),
    })
}
