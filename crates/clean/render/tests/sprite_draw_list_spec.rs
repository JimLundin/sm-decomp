use std::collections::BTreeSet;

const SPEC: &str = include_str!("../../../../docs/behaviours/sprite-draw-list.md");
const APPENDING: &str = "SpriteOwnersShareTheNextSlot";
const CASE: &str = "C-";

fn checked_cases(entry: &str) -> Result<BTreeSet<String>, String> {
    let heading = format!("### {entry}\n");
    let block = SPEC
        .split_once(&heading)
        .map(|(_, rest)| rest)
        .ok_or_else(|| format!("{entry}: no such entry"))?;
    let checked = block
        .split_once("- checked:")
        .and_then(|(_, rest)| rest.split_once(')'))
        .map(|(cases, _)| cases)
        .ok_or_else(|| format!("{entry}: no checked cases"))?;
    Ok(checked
        .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-'))
        .filter(|word| word.starts_with(CASE))
        .map(str::to_owned)
        .collect())
}

fn append_ids() -> Result<BTreeSet<String>, String> {
    let file: toml::Table = vector_file::read("sprite-owner-append")?
        .parse()
        .map_err(|error: toml::de::Error| error.to_string())?;
    let rows = file
        .get("append")
        .and_then(toml::Value::as_array)
        .ok_or("the append vectors are a list")?;
    rows.iter()
        .map(|row| {
            row.get("id")
                .and_then(toml::Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| "each append vector has an id".to_owned())
        })
        .collect()
}

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let mut cited = vector_file::spec::cited(&vector_file::read("sprite-draw-list")?)?;
    if checked_cases(APPENDING)? == append_ids()? {
        cited.push(APPENDING.to_owned());
    }
    vector_file::spec::check(SPEC, &cited)
}
