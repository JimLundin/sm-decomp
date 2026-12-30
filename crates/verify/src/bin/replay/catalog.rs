use serde::Serialize;
use std::path::{Path, PathBuf};
use verify::replay::{
    self,
    baseline::{Baseline, Floor},
    index::{Borrowed, Case},
};

#[derive(Serialize)]
struct CatalogCase {
    declaration: Case<Borrowed>,
    first_compared_cut: Option<u64>,
}

#[derive(Serialize)]
struct Catalog {
    index_lock: PathBuf,
    case: Vec<CatalogCase>,
    floor: Vec<Floor>,
}

pub(crate) fn read(index: &Path, baseline: &Path) -> Result<String, String> {
    let snapshot = replay::read_index(index).map_err(|fault| format!("Index({fault:?})"))?;
    let loaded_baseline =
        Baseline::read(baseline).map_err(|fault| format!("Baseline({fault:?})"))?;
    loaded_baseline
        .validate_index(&snapshot)
        .map_err(|fault| format!("Baseline({fault:?})"))?;
    let case_index = snapshot.into_index();
    let case = case_index
        .cases
        .into_iter()
        .map(|declaration| CatalogCase {
            first_compared_cut: declaration.first_cut(),
            declaration,
        })
        .collect();
    toml::to_string(&Catalog {
        index_lock: case_index.lock,
        case,
        floor: loaded_baseline.cases,
    })
    .map_err(|_| "Encoding".to_owned())
}
