//! The spec's entries are the catalogue, and its vectors check them as it says.

const SPEC: &str = include_str!("../../../../docs/behaviours/boss-ceres-ridley.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let vectors = vector_file::read("boss-ceres-ridley")?;
    vector_file::spec::check(SPEC, &vector_file::spec::cited(&vectors)?)
}
