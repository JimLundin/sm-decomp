use serde::Serialize;
use std::path::Path;
use verify::replay::{
    self,
    baseline::{Baseline, Floor},
    index::Case,
};

#[derive(Serialize)]
struct CatalogCase<'a> {
    declaration: &'a Case,
    first_compared_cut: Option<u64>,
}

#[derive(Serialize)]
struct Catalog<'a> {
    index_lock: &'a Path,
    case: Vec<CatalogCase<'a>>,
    floor: &'a [Floor],
}

pub(super) fn read(index: &Path, baseline: &Path) -> Result<String, String> {
    let snapshot = replay::read_index(index).map_err(|fault| format!("Index({fault:?})"))?;
    let baseline = Baseline::read(baseline).map_err(|fault| format!("Baseline({fault:?})"))?;
    baseline
        .validate_index(&snapshot)
        .map_err(|fault| format!("Baseline({fault:?})"))?;
    let index = snapshot.index();
    let case = index
        .cases
        .iter()
        .map(|declaration| CatalogCase {
            declaration,
            first_compared_cut: declaration.first_cut(),
        })
        .collect();
    toml::to_string(&Catalog {
        index_lock: &index.lock,
        case,
        floor: &baseline.cases,
    })
    .map_err(|_| "Encoding".to_owned())
}
