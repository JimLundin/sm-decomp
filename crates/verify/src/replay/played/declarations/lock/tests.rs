use super::{Listed, PLAYED, Seeds};

fn committed() -> (std::path::PathBuf, String, toml::Table) {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let text = std::fs::read_to_string(root.join(PLAYED)).unwrap();
    let table = text.parse().unwrap();
    (root.to_path_buf(), text, table)
}

type Fault = fn(&mut toml::Table) -> Option<()>;

fn faulted(file: &toml::Table, index: usize, fault: Fault) -> Option<String> {
    let mut file = file.clone();
    let run = file
        .get_mut("run")?
        .as_array_mut()?
        .get_mut(index)?
        .as_table_mut()?;
    fault(run)?;
    Some(file.to_string())
}

fn shift(run: &mut toml::Table, key: &str, by: i64) -> Option<()> {
    let value = run.get_mut(key)?;
    *value = toml::Value::Integer(value.as_integer()?.checked_add(by)?);
    Some(())
}

#[test]
fn the_committed_runs_agree_with_the_lock() {
    let (root, text, file) = committed();
    let lock = super::lock(&root).unwrap();
    let mut seeds = Seeds::new(&root);
    let mut listed = |text: &str| super::listed(&lock, &mut seeds, &Listed::parse(text)?, "any");
    let runs = super::runs(&root, &mut Seeds::new(&root), "any");
    assert_eq!(listed(&text), runs);
    assert!(runs.as_ref().is_ok_and(|runs| !runs.is_empty()), "{runs:?}");
    let count = file
        .get("run")
        .and_then(toml::Value::as_array)
        .map_or(0, Vec::len);
    assert_eq!(runs.as_ref().map(Vec::len), Ok(count));
    assert_eq!(listed(&file.to_string()), runs);
    let faults: [(&str, Fault); 10] = [
        ("a row not in the lock", |run| {
            let row = format!("{}-NONE", run.get("row")?.as_str()?);
            run.insert(String::from("row"), toml::Value::String(row));
            Some(())
        }),
        ("one more cut held", |run| shift(run, "held", 1)),
        ("one fewer cut held", |run| {
            (run.get("held")?.as_integer()? > 0).then_some(())?;
            shift(run, "held", -1)
        }),
        ("an end past the rows played back to back", |run| {
            shift(run, "end", 1_000_000)
        }),
        ("the seed's frame one later", |run| {
            shift(run, "seed_frame", 1)
        }),
        ("the last frame held one later", |run| {
            let frames = run.get_mut("frames")?.as_array_mut()?;
            let last = frames.get_mut(1)?;
            *last = toml::Value::Integer(last.as_integer()?.checked_add(1)?);
            Some(())
        }),
        ("power-on the other way", |run| {
            let power_on = !run.get("power_on")?.as_bool()?;
            run.insert(String::from("power_on"), toml::Value::Boolean(power_on));
            Some(())
        }),
        ("an unsupported outcome with no dependency", |run| {
            let outcome = run.get_mut("outcome")?.as_table_mut()?;
            *outcome.get_mut("dependency")? = toml::Value::String(String::new());
            Some(())
        }),
        ("a boundary one cut late", |run| {
            shift(run.get_mut("outcome")?.as_table_mut()?, "cut", 1)
        }),
        ("a completed outcome at an unsupported boundary", |run| {
            let outcome = run.get_mut("outcome")?.as_table_mut()?;
            outcome.get("dependency")?;
            outcome.clear();
            outcome.insert(
                String::from("status"),
                toml::Value::String(String::from("pass")),
            );
            Some(())
        }),
    ];
    for (fault, plant) in faults {
        let planted: Vec<(usize, String)> = (0..count)
            .filter_map(|index| Some((index, faulted(&file, index, plant)?)))
            .collect();
        assert_ne!(planted, [], "{fault} fits no run");
        for (index, planted) in planted {
            assert!(listed(&planted).is_err(), "run {index}: {fault}");
        }
    }
    let mut other = file;
    other.insert(
        String::from("movie"),
        toml::Value::String(String::from("100")),
    );
    assert!(listed(&other.to_string()).is_err());
}
