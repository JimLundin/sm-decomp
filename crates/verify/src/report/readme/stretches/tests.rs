use super::{Issue, STRETCHES, Stretch, stretches, table};
use crate::report::readme::milestone::{Milestone, seed};
use crate::report::readme::{Run, from_start, passing};
use crate::report::seeds::Seeds;

/// The repository root, from this crate's manifest.
fn root() -> &'static std::path::Path {
    std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The milestone's last frame: the movie frame of the seed that ends it, in the plan.
fn total() -> u64 {
    let ends = Milestone::read(root())
        .and_then(|milestone| {
            milestone
                .end()
                .map(|(capture, index)| (capture.to_owned(), index))
        })
        .and_then(|(capture, index)| Seeds::new(root()).frame(&capture, index));
    assert!(ends.is_ok(), "{ends:?}");
    ends.unwrap_or_default()
}

/// The committed stretches, as text, as a table and parsed.
fn committed() -> (String, toml::Table, Result<Vec<Stretch>, String>) {
    let text = std::fs::read_to_string(root().join(STRETCHES)).unwrap_or_default();
    let table = text.parse().unwrap_or_default();
    let parsed = stretches(&text, "any", total());
    (text, table, parsed)
}

/// A run seeded at movie frame `seed` that held `held` frames.
fn run(seed: u64, held: u64) -> Run {
    Run {
        seed,
        held,
        power_on: false,
    }
}

/// `file` with its stretches changed by `fault`, as text.
fn faulted(
    file: &toml::Table,
    fault: impl FnOnce(&mut Vec<toml::Value>) -> Option<()>,
) -> Option<String> {
    let mut file = file.clone();
    fault(file.get_mut("stretch")?.as_array_mut()?)?;
    Some(file.to_string())
}

/// Frame `which` (0 the first, 1 the last) of stretch `index`, set by `to` from its first and
/// last.
fn set_frame(
    all: &mut [toml::Value],
    index: usize,
    which: usize,
    to: impl FnOnce(i64, i64) -> Option<i64>,
) -> Option<()> {
    let frames = all.get_mut(index)?.get_mut("frames")?.as_array_mut()?;
    let first = frames.first()?.as_integer()?;
    let last = frames.get(1)?.as_integer()?;
    *frames.get_mut(which)? = toml::Value::Integer(to(first, last)?);
    Some(())
}

#[test]
fn the_stretches_cover_the_milestone_back_to_back() {
    let (text, file, parsed) = committed();
    let total = total();
    let count = parsed.as_ref().map(Vec::len);
    assert!(count.is_ok_and(|count| count > 2), "{parsed:?}");
    let last = count.unwrap_or_default().saturating_sub(1);
    // The file written back unchanged parses the same, so a fault below is its figure.
    assert_eq!(stretches(&file.to_string(), "any", total), parsed);
    assert_eq!(stretches(&text, "any", total.saturating_add(1)).ok(), None);
    // A gap, an overlap, a short or long end, a stretch that ends before it starts, a missing
    // issue and another movie all fail, each moved off the committed figures.
    let planted = [
        faulted(&file, |all| {
            set_frame(all, 1, 0, |first, _| first.checked_add(1))
        }),
        faulted(&file, |all| {
            set_frame(all, 1, 0, |first, _| first.checked_sub(1))
        }),
        faulted(&file, |all| {
            set_frame(all, last, 1, |_, end| end.checked_sub(1))
        }),
        faulted(&file, |all| {
            set_frame(all, last, 1, |_, end| end.checked_add(1))
        }),
        // Ends the frame before it starts, the next stretch starting where it did: still
        // back to back.
        faulted(&file, |all| {
            let mut start = None;
            set_frame(all, 1, 1, |first, _| {
                start = Some(first);
                first.checked_sub(1)
            })?;
            set_frame(all, 2, 0, |_, _| start)
        }),
        faulted(&file, |all| {
            all.get_mut(1)?.as_table_mut()?.remove("issue").map(drop)
        }),
    ];
    for (fault, planted) in planted.into_iter().enumerate() {
        assert!(
            planted.is_some_and(|text| stretches(&text, "any", total).is_err()),
            "fault {fault}"
        );
    }
    let mut other = file;
    other.insert(
        String::from("movie"),
        toml::Value::String(String::from("100")),
    );
    assert!(stretches(&other.to_string(), "any", total).is_err());
}

#[test]
fn the_stretches_start_after_the_seeds_that_open_them() {
    let Ok(all) = committed().2 else {
        panic!("the committed stretches don't parse");
    };
    for (name, opened_by) in [
        ("The intro", "any-opening:1"),
        ("The flight to Ceres", "any-opening:5"),
        ("Her arrival", "any-opening:6"),
        ("Rooms 1 to 5", "any-boundary:1"),
        ("Ridley's room", "any-boundary:6"),
    ] {
        let seeded =
            seed(opened_by).and_then(|(capture, index)| Seeds::new(root()).frame(capture, index));
        let first = all
            .iter()
            .find(|stretch| stretch.name == name)
            .map(|stretch| stretch.frames[0]);
        assert_eq!(
            seeded.map(|frame| frame.saturating_add(1)).ok(),
            first,
            "{name}"
        );
    }
}

/// Three stretches of a 400-frame movie, 10 frames a cell of it: Boot frames 1 to 100,
/// Title 101 to 105 and Intro 106 to 400.
fn three() -> Vec<Stretch> {
    stretches(
        "movie = \"any\"\n\
             [[stretch]]\nname = \"Boot\"\nframes = [1, 100]\nissue = 1\n\
             [[stretch]]\nname = \"Title\"\nframes = [101, 105]\nissue = 2\n\
             [[stretch]]\nname = \"Intro\"\nframes = [106, 400]\nissue = 3\n",
        "any",
        400,
    )
    .unwrap_or_default()
}

#[test]
fn a_stretch_is_drawn_where_it_lies_in_the_movie() {
    let three = three();
    let places: Vec<String> = three.iter().map(|stretch| stretch.place(400)).collect();
    assert_eq!(
        places,
        [
            format!("{}{}", "━".repeat(10), "·".repeat(30)),
            // Five frames still draw the cell that holds them, which the next shares.
            format!("{}━{}", "·".repeat(10), "·".repeat(29)),
            format!("{}{}", "·".repeat(10), "━".repeat(30)),
        ]
    );
    // A stretch whose last frame is a cell's first frame draws that cell.
    let ending = Stretch {
        name: String::from("Ending"),
        frames: [50, 101],
        issue: Issue(1),
    };
    assert_eq!(
        ending.place(400),
        format!("{}{}{}", "·".repeat(4), "━".repeat(7), "·".repeat(29))
    );
}

#[test]
fn only_continuous_power_on_completion_earns_a_tick() {
    let three = three();
    let boot = Run {
        power_on: true,
        ..run(0, 103)
    };
    // Later seeds cover the remaining title frames and the whole intro.
    let runs = [boot, run(103, 2), run(105, 295)];
    assert_eq!(passing(&runs, 0, 400), 400);
    let page = table(&three, from_start(&runs, 400));
    let expected = [
        ("| Boot |", "`████████████████████`&nbsp;✓"),
        ("| **Title** |", "`████████████░░░░░░░░`"),
        ("| Intro |", "`░░░░░░░░░░░░░░░░░░░░`"),
    ];
    assert_eq!(page.lines().skip(2).count(), expected.len());
    for (row, (name, progress)) in page.lines().skip(2).zip(expected) {
        assert!(row.starts_with(name), "{row}");
        assert_eq!(row.split('|').nth(3).map(str::trim), Some(progress));
        assert_eq!(row.split('|').count(), 6, "{row}");
    }
    let one_short = table(&three, 99);
    assert!(
        one_short
            .lines()
            .nth(2)
            .is_some_and(|boot| boot.starts_with("| **Boot** |")
                && boot.contains("`███████████████████░` |")
                && !boot.contains('✓'))
    );
    let none = table(&three, 0);
    assert!(none.contains("| **Boot** |"));
    assert!(!none.contains('✓'));
    let all = table(&three, 400);
    assert!(!all.contains("**"));
    assert_eq!(all.matches('✓').count(), 3);
}
