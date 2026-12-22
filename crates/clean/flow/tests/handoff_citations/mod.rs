use std::collections::BTreeSet;

pub(crate) fn handoff_citations() -> Result<Vec<String>, String> {
    vector_file::spec::cited(&vector_file::read("flow-handoffs")?)
}

pub(crate) fn spec_ids(spec: &str) -> Result<BTreeSet<String>, String> {
    Ok(vector_file::spec::entries(spec)?
        .into_iter()
        .map(|entry| entry.id)
        .collect())
}

pub(crate) fn cited_by(spec: &str, vectors: &str) -> Result<Vec<String>, String> {
    let ids = spec_ids(spec)?;
    let mut cited = vector_file::spec::cited(vectors)?;
    cited.extend(
        handoff_citations()?
            .into_iter()
            .filter(|name| ids.contains(name)),
    );
    Ok(cited)
}
