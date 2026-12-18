#![cfg(test)]

use flow::SelectedFrame;
use play::SelectedSystems;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    #[serde(rename = "frame_room")]
    _frame_room: Vec<toml::Table>,
    #[serde(rename = "frame_clock")]
    _frame_clock: Vec<toml::Table>,
    selected_systems: Vec<SelectedVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Owner {
    Movement,
    Appearance,
    Camera,
    Progress,
    Audio,
    Projectiles,
    Scene,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectedVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cuts")]
    _cuts: Option<Vec<u32>>,
    #[serde(rename = "preceding_owner")]
    _preceding_owner: Option<Owner>,
    #[serde(rename = "reader")]
    _reader: Option<String>,
    selected: Option<Vec<Owner>>,
    visited: Option<Vec<Owner>>,
    refusal: Option<Owner>,
}

fn constructed(source: &str) -> bool {
    source.starts_with("constructed")
}

fn vectors() -> Result<VectorFile, String> {
    toml::from_str(&vector_file::read("room-work")?).map_err(|error| error.to_string())
}

fn selected_frame(selected: &[Owner]) -> SelectedFrame<Owner> {
    let chosen = |owner: Owner| {
        if selected.contains(&owner) {
            Some(owner)
        } else {
            None
        }
    };
    SelectedFrame {
        systems: SelectedSystems {
            movement: chosen(Owner::Movement),
            appearance: chosen(Owner::Appearance),
            camera: chosen(Owner::Camera),
            progress: chosen(Owner::Progress),
            audio: chosen(Owner::Audio),
            projectiles: chosen(Owner::Projectiles),
        },
        scene: chosen(Owner::Scene),
    }
}

fn selected_case(vector: &SelectedVector) -> Result<(), String> {
    let (Some(selected), Some(expected)) = (&vector.selected, &vector.visited) else {
        return Err(format!("{}: needs selected and visited owners", vector.id));
    };
    let mut visited = Vec::new();
    let result = selected_frame(selected).visit(|owner| {
        visited.push(owner);
        if vector.refusal == Some(owner) {
            Err(owner)
        } else {
            Ok(())
        }
    });
    if visited != *expected {
        return Err(format!(
            "{}: visited {visited:?}, not {expected:?}",
            vector.id
        ));
    }
    let refused = vector.refusal.map_or(Ok(()), Err);
    if result != refused {
        return Err(format!("{}: ended {result:?}, not {refused:?}", vector.id));
    }
    Ok(())
}

#[test]
fn constructed_selected_frames_visit_in_order_until_a_refusal() -> Result<(), String> {
    vectors()?
        .selected_systems
        .iter()
        .filter(|vector| constructed(&vector.source))
        .try_for_each(selected_case)
}
