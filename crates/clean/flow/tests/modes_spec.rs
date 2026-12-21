mod handoff_citations;

use handoff_citations::{cited_by, handoff_citations, spec_ids};

const SPEC: &str = include_str!("../../../../docs/behaviours/game/modes.md");
const DEPARTURE_SPEC: &str =
    include_str!("../../../../docs/behaviours/screens/screens-departure.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    vector_file::spec::check(SPEC, &cited_by(SPEC, &vector_file::read("modes")?)?)
}

#[test]
fn each_handoff_vector_cites_a_flow_entry() -> Result<(), String> {
    let mut ids = spec_ids(SPEC)?;
    ids.extend(spec_ids(DEPARTURE_SPEC)?);
    let unknown: Vec<String> = handoff_citations()?
        .into_iter()
        .filter(|name| !ids.contains(name))
        .collect();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(format!("no flow spec has the entries {unknown:?}"))
    }
}
