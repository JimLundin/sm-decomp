#![cfg(test)]

use flow::{SelectedFrame, System};
use serde::Deserialize;
use types::Set;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    selected_systems: Vec<SelectedVector>,
}

#[derive(Deserialize)]
#[serde(tag = "source", rename_all = "lowercase", deny_unknown_fields)]
enum SelectedVector {
    Constructed(SelectedCase),
    Recorded { id: String, entries: Vec<String> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectedCase {
    id: String,
    entries: Vec<String>,
    selected: UniqueOwners,
    visited: Vec<System>,
    refusal: Option<System>,
}

#[derive(Deserialize)]
#[serde(try_from = "Vec<System>")]
struct UniqueOwners(Set<System>);

impl TryFrom<Vec<System>> for UniqueOwners {
    type Error = String;

    fn try_from(owners: Vec<System>) -> Result<Self, Self::Error> {
        let mut selected = Self(Set::default());
        for owner in owners {
            selected.insert(owner)?;
        }
        Ok(selected)
    }
}

impl UniqueOwners {
    fn insert(&mut self, owner: System) -> Result<(), String> {
        if self.0.contains(owner) {
            Err(format!("duplicate selected owner {owner:?}"))
        } else {
            self.0.insert(owner);
            Ok(())
        }
    }
}

impl SelectedVector {
    const fn constructed(&self) -> Option<&SelectedCase> {
        match self {
            Self::Constructed(case) => Some(case),
            Self::Recorded { .. } => None,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Constructed(case) => &case.id,
            Self::Recorded { id, .. } => id,
        }
    }

    fn entries(&self) -> &[String] {
        match self {
            Self::Constructed(case) => &case.entries,
            Self::Recorded { entries, .. } => entries,
        }
    }
}

fn visit_owner(
    visited: &mut Vec<System>,
    refusal: Option<System>,
    owner: System,
) -> Result<(), System> {
    visited.push(owner);
    if refusal == Some(owner) {
        Err(owner)
    } else {
        Ok(())
    }
}

fn selected_case(case: &SelectedCase) -> Result<(), String> {
    let mut visited = Vec::new();
    let &UniqueOwners(selected) = &case.selected;
    let result = SelectedFrame::from_selection(selected)
        .visit(|owner| visit_owner(&mut visited, case.refusal, owner));
    if visited == case.visited {
        refusal_matches(case, result.err())
    } else {
        Err(format!(
            "{}: visited {visited:?}, expected {:?}",
            case.id, case.visited
        ))
    }
}

fn refusal_matches(case: &SelectedCase, refusal: Option<System>) -> Result<(), String> {
    if refusal == case.refusal {
        Ok(())
    } else {
        Err(format!("{}: expected refusal {:?}", case.id, case.refusal))
    }
}

#[test]
fn constructed_selected_frames_visit_in_order_until_a_refusal() -> Result<(), String> {
    let file: VectorFile = vector_file::load("selected-systems")?;
    let cases = file
        .selected_systems
        .iter()
        .filter_map(SelectedVector::constructed);
    let _ = vector_file::check_cases(cases.map(selected_case))?;
    Ok(())
}

#[test]
fn every_vector_cites_an_entry() -> Result<(), String> {
    let file: VectorFile = vector_file::load("selected-systems")?;
    for vector in &file.selected_systems {
        assert_ne!(vector.entries().len(), 0, "{}: cites no entry", vector.id());
    }
    Ok(())
}
