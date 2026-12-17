use std::collections::BTreeSet;

const HANDOFFS: &str = "flow-handoffs";

pub fn handoff_citations() -> Result<Vec<String>, String> {
    vector_file::spec::cited(&vector_file::read(HANDOFFS)?)
}

pub fn spec_ids(spec: &str) -> Result<BTreeSet<String>, String> {
    Ok(vector_file::spec::entries(spec)?
        .into_iter()
        .map(|entry| entry.id)
        .collect())
}

pub fn cited_by(spec: &str, domain: &str) -> Result<Vec<String>, String> {
    let ids = spec_ids(spec)?;
    let mut cited = vector_file::spec::cited(&vector_file::read(domain)?)?;
    cited.extend(
        handoff_citations()?
            .into_iter()
            .filter(|name| ids.contains(name)),
    );
    Ok(cited)
}
