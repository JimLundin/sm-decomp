use serde::Deserialize;
use session::modes::{EarlyMiniMap, Mode, ModeEnd, RunningTurn, next_mode, running_frame};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    takes: Vec<Take>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Take {
    mode: String,
    report: String,
    next: String,
}

fn mode_named(name: &str) -> Result<Mode, String> {
    Ok(match name {
        "PowerOn" => Mode::PowerOn,
        "Title" => Mode::Title,
        "FileSelect" => Mode::FileSelect,
        "Options" => Mode::Options,
        "Intro" => Mode::Intro,
        "FlightToCeres" => Mode::FlightToCeres,
        "Arrival" => Mode::Arrival,
        "Rooms" => Mode::Rooms,
        "Blackout" => Mode::Blackout,
        "Station" => Mode::Station,
        "FlightToZebes" => Mode::FlightToZebes,
        "LandingLoad" => Mode::LandingLoad,
        _ => return Err(format!("unknown scene: {name}")),
    })
}

fn report_named(name: &str) -> Result<Option<ModeEnd>, String> {
    Ok(Some(match name {
        "BootSettled" => ModeEnd::BootSettled,
        "FileSelectReady" => ModeEnd::FileSelectReady,
        "OptionsReady" => ModeEnd::OptionsReady,
        "NewFileReady" => ModeEnd::NewFileReady,
        "IntroFinished" => ModeEnd::IntroFinished,
        "CeresFlightFinished" => ModeEnd::CeresFlightFinished,
        "ArrivalFinished" => ModeEnd::ArrivalFinished,
        "ElevatorLocked" => ModeEnd::ElevatorLocked,
        "StationDispatched" => ModeEnd::StationDispatched,
        "ZebesFlightReady" => ModeEnd::ZebesFlightReady,
        "LandingLoadReady" => ModeEnd::LandingLoadReady,
        "NoReport" => return Ok(None),
        _ => return Err(format!("unknown report: {name}")),
    }))
}

fn read_vectors() -> Result<VectorFile, String> {
    let text = vector_file::read("modes")?;
    toml::from_str(&text).map_err(|error| error.to_string())
}

#[test]
fn all_takes_select_the_expected_owner() -> Result<(), String> {
    for vector in read_vectors()?.vector {
        check_takes(&vector).map_err(|error| format!("{}: {error}", vector.id))?;
    }
    Ok(())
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

fn check_takes(vector: &Vector) -> Result<(), String> {
    let mut carried = None;
    for (index, take) in vector.takes.iter().enumerate() {
        let mode = mode_named(&take.mode)?;
        let current = carried.unwrap_or(mode);
        assert_eq!(current, mode, "{} take {index}: active owner", vector.id);

        let expected = match take.next.as_str() {
            "Unchanged" => None,
            name => Some(mode_named(name)?),
        };
        let incoming = next_mode(current, report_named(&take.report)?);
        assert_eq!(incoming, expected, "{} take {index}: next", vector.id);

        if vector.id == "C-flight-once" {
            carried = Some(incoming.unwrap_or(current));
        }
    }
    if vector.id == "C-flight-once" {
        assert_eq!(
            carried,
            Some(Mode::FlightToCeres),
            "{}: final owner",
            vector.id
        );
    }
    Ok(())
}
