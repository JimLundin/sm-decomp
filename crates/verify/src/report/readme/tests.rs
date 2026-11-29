use super::{
    Listed, MOVIE, PLAYED, Run, Seeds, cell_frames, from_start, headline, passing, percent,
    power_on_bar,
};

/// A run seeded at movie frame `seed` that held `held` frames.
fn run(seed: u64, held: u64, power_on: bool) -> Run {
    Run {
        seed,
        held,
        power_on,
    }
}

/// The committed runs file, as text and as a table.
fn committed() -> (std::path::PathBuf, String, toml::Table) {
    let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let text = std::fs::read_to_string(root.join(PLAYED)).unwrap_or_default();
    let table = text.parse().unwrap_or_default();
    (root.to_path_buf(), text, table)
}

/// A fault planted in one run's figures; none when they don't have the figure it moves.
type Fault = fn(&mut toml::Table) -> Option<()>;

/// `file` with run `index` changed by `fault`, as text; none when the fault doesn't apply to
/// that run's figures.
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

/// The integer `key` of `run`, changed by `by`.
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
    let runs = listed(&text);
    assert!(runs.as_ref().is_ok_and(|runs| !runs.is_empty()), "{runs:?}");
    let count = file
        .get("run")
        .and_then(toml::Value::as_array)
        .map_or(0, Vec::len);
    assert_eq!(runs.as_ref().map(Vec::len), Ok(count));
    // The file written back unchanged lists the same runs, so a fault below is its figure.
    assert_eq!(listed(&file.to_string()), runs);
    // Each fault changes one declaration. The shared reader checks outcome consistency,
    // and the report checks the row and movie coordinates against the lock.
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

#[test]
fn frames_that_pass_count_each_frame_once() {
    // Two overlapping runs and one beside them: frames 11 to 30 and 41 to 45.
    let runs = [run(10, 15, false), run(20, 10, false), run(40, 5, false)];
    assert_eq!(passing(&runs, 0, 100), 25);
    // A stretch counts only its own frames, after its seed through its end.
    assert_eq!(passing(&runs, 20, 42), 12);
    assert_eq!(passing(&[run(10, 0, false)], 0, 100), 0);
    assert_eq!(passing(&[], 0, 100), 0);
}

#[test]
fn only_a_run_from_power_on_counts_from_the_start() {
    let seeded = run(10, 50, false);
    assert_eq!(from_start(std::slice::from_ref(&seeded), 100), 0);
    assert_eq!(
        from_start(&[seeded, run(0, 7, true), run(0, 3, true)], 100),
        7
    );
    assert_eq!(from_start(&[run(0, 120, true)], 100), 100);
}

#[test]
fn a_bar_fills_its_share_of_the_total() {
    let filled = |bar: &str| bar.chars().filter(|&cell| cell == '█').count();
    let empty = power_on_bar(0, 15_196, 40);
    assert_eq!((filled(&empty), empty.chars().count()), (0, 40));
    // 2,136 of 15,196 is 5.6 cells, rounded down.
    assert_eq!(filled(&power_on_bar(2_136, 15_196, 40)), 5);
    assert!(power_on_bar(2_136, 15_196, 40).starts_with("█████░"));
    // One frame shows a cell, and one frame short leaves a cell empty.
    assert_eq!(filled(&power_on_bar(1, 15_196, 40)), 1);
    assert_eq!(filled(&power_on_bar(15_195, 15_196, 40)), 39);
    assert_eq!(power_on_bar(15_196, 15_196, 40), "█".repeat(40));
    assert_eq!(filled(&power_on_bar(0, 0, 40)), 0);
}

#[test]
fn the_movies_cells_draw_each_frame_once_in_order() {
    for total in [15_196, MOVIE, 1_000, 7] {
        let mut next = 1;
        for cell in 0..MOVIE {
            let (first, last) = cell_frames(cell, total);
            assert_eq!(first, next, "{total}: cell {cell}");
            next = last.saturating_add(1);
        }
        assert_eq!(next, total.saturating_add(1), "{total}");
    }
    // Equal shares: 15,196 frames in 40 cells are 379 or 380 frames each.
    assert_eq!(cell_frames(0, 15_196), (1, 379));
    assert_eq!(cell_frames(39, 15_196), (14_817, 15_196));
}

#[test]
fn the_headline_draws_each_cell_as_most_of_its_frames() {
    // 400 frames, 10 a cell: power-on holds 1 to 25, a seed at 50 holds 51 to 64 and one at
    // 100 holds 101 to 104.
    let runs = [run(0, 25, true), run(50, 14, false), run(100, 4, false)];
    let drawn = headline(&runs, 400, 25);
    let cells: Vec<char> = drawn.chars().collect();
    assert_eq!(cells.len(), 40);
    // Cells 0 and 1 are held from power-on; cell 2 holds 5 of its 10, not most of them.
    assert_eq!(cells.get(..3), Some(&['█', '█', '░'][..]));
    // Cell 5 passes from a later seed; cell 6 holds 4 of its 10; cell 10 holds 4 of its 10.
    assert_eq!(cells.get(5..7), Some(&['▓', '░'][..]));
    assert_eq!(cells.get(10), Some(&'░'));
    assert_eq!(drawn.chars().filter(|&cell| cell != '░').count(), 3);
    // Of the frames a cell holds, most from power-on draw it as power-on's.
    assert_eq!(
        headline(&[run(0, 6, true), run(5, 10, false)], 400, 6)
            .chars()
            .next(),
        Some('█')
    );
    assert_eq!(
        headline(&[run(0, 4, true), run(4, 10, false)], 400, 4)
            .chars()
            .next(),
        Some('▓')
    );
    assert_eq!(headline(&[], 400, 0), "░".repeat(40));
    // A tie between power-on's frames and a later seed's draws the lesser claim.
    assert_eq!(
        headline(&[run(0, 5, true), run(5, 5, false)], 400, 5)
            .chars()
            .next(),
        Some('▓')
    );
}

#[test]
fn the_headline_fills_only_when_the_movie_is_whole() {
    // Each cell holds 6 of its 10 frames, most of them, but the movie isn't whole: the cell
    // with the most frames not held, the first, is drawn not passing.
    let most: Vec<Run> = (0..40).map(|cell| run(cell * 10, 6, false)).collect();
    assert_eq!(headline(&most, 400, 0), format!("░{}", "▓".repeat(39)));
    // Cell 3 holds least.
    let mut fewer = most;
    if let Some(third) = fewer.get_mut(3) {
        third.held = 5;
    }
    assert_eq!(headline(&fewer, 400, 0), format!("▓▓▓░{}", "▓".repeat(36)));
    assert_eq!(headline(&[run(0, 400, true)], 400, 400), "█".repeat(40));
}

#[test]
fn percentages_round_down_to_a_tenth() {
    // 3.99%, 34.56%.
    assert_eq!(percent(607, 15_196), "3.9%");
    assert_eq!(percent(5_252, 15_196), "34.5%");
    assert_eq!(percent(0, 15_196), "0.0%");
    assert_eq!(percent(15_196, 15_196), "100.0%");
    // Neither end is overstated: one frame short of whole isn't 100.0%, one frame isn't 0.0%.
    assert_eq!(percent(15_195, 15_196), "99.9%");
    assert_eq!(percent(1, 15_196), "0.1%");
    assert_eq!(percent(0, 0), "0.0%");
}
