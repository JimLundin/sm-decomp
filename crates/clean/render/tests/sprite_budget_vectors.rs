#![cfg(test)]

use render::budget::{
    Draw, Pieces, Placement, Rules, SlotsUsed, TableSize, begin_frame, draw, finish_frame,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    rules: Option<RulesRow>,
    before: StateRow,
    steps: Vec<Step>,
    after: StateRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    slots: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateRow {
    used: u16,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum DrawName {
    Wrapping,
    Capped,
    Lone,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    begin: Option<bool>,
    draw: Option<DrawName>,
    pieces: Option<u16>,
    placed: Option<Vec<Run>>,
    unshown: Option<u16>,
    refused: Option<bool>,
    finish: Option<bool>,
    hidden: Option<HiddenRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    at: Option<u16>,
    count: Option<u16>,
    beyond: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HiddenRow {
    from: Option<u16>,
    to: Option<u16>,
}

#[derive(Debug, PartialEq, Eq)]
enum Placed {
    Slot(u16),
    Beyond(u16),
}

fn vectors() -> Vec<Vector> {
    let text = vector_file::read("sprite-budget").unwrap();
    toml::from_str::<VectorFile>(&text).unwrap().vector
}

fn rules_of(vector: &Vector) -> Rules {
    let Some(row) = vector.rules.as_ref() else {
        return Rules::REFERENCE;
    };
    Rules {
        slots: TableSize::new(row.slots).expect("a table size"),
    }
}

fn given_or<T>(given: Option<T>, otherwise: T) -> T {
    let Some(value) = given else {
        return otherwise;
    };
    value
}

fn both(from: Option<u16>, to: Option<u16>) -> Option<(u16, u16)> {
    match (from, to) {
        (Some(from), Some(to)) => Some((from, to)),
        _ => None,
    }
}

fn expected_placements(runs: Option<&[Run]>) -> Vec<Placed> {
    runs.into_iter()
        .flatten()
        .flat_map(|run| match (run.at, run.count, run.beyond) {
            (Some(at), Some(count), None) => (at..at.strict_add(count)).map(Placed::Slot).collect(),
            (None, None, Some(beyond)) => vec![Placed::Beyond(beyond)],
            _ => panic!("a run is `at` with `count`, or `beyond`"),
        })
        .collect()
}

fn as_placed(placement: Placement) -> Placed {
    match placement {
        Placement::Slot(slot) => Placed::Slot(slot.get()),
        Placement::Beyond(setting) => Placed::Beyond(setting.get()),
    }
}

fn run_draw(rules: Rules, used: &mut SlotsUsed, step: &Step, name: DrawName) -> Result<(), String> {
    let pieces = Pieces(given_or(step.pieces, 0));
    let the_draw = match name {
        DrawName::Wrapping => Draw::Wrapping(pieces),
        DrawName::Capped => Draw::Capped(pieces),
        DrawName::Lone => Draw::Lone,
    };
    let answer = draw(rules, used, the_draw);
    if step.refused == Some(true) {
        let Ok(drawn) = answer else {
            return Ok(());
        };
        return Err(format!("{the_draw:?}: expected refused, got {drawn:?}"));
    }
    let Ok(drawn) = answer else {
        return Err(format!("{the_draw:?}: refused"));
    };
    let placed: Vec<Placed> = drawn.placements.into_iter().map(as_placed).collect();
    let expected = expected_placements(step.placed.as_deref());
    if placed != expected {
        return Err(format!(
            "{the_draw:?}: placed {placed:?}, expected {expected:?}"
        ));
    }
    let unshown = given_or(step.unshown, 0);
    if drawn.unshown != Pieces(unshown) {
        return Err(format!(
            "{the_draw:?}: unshown {:?}, expected {unshown}",
            drawn.unshown
        ));
    }
    Ok(())
}

fn run_finish(rules: Rules, used: &mut SlotsUsed, hidden: &HiddenRow) -> Result<(), String> {
    let actual = finish_frame(rules, used).map(|slots| (slots.first.get(), slots.last.get()));
    let expected = both(hidden.from, hidden.to);
    if actual == expected {
        Ok(())
    } else {
        Err(format!("finish: hidden {actual:?}, expected {expected:?}"))
    }
}

fn run_step(rules: Rules, used: &mut SlotsUsed, step: &Step) -> Result<(), String> {
    match (step.begin, step.draw, step.finish, step.hidden.as_ref()) {
        (Some(true), None, None, None) => {
            begin_frame(used);
            Ok(())
        }
        (None, Some(name), None, None) => run_draw(rules, used, step, name),
        (None, None, Some(true), Some(hidden)) => run_finish(rules, used, hidden),
        _ => Err("a step is a begin, a draw or a finish".to_owned()),
    }
}

fn run(vector: &Vector) -> Result<(), String> {
    let rules = rules_of(vector);
    let mut used = SlotsUsed(vector.before.used);
    for (number, step) in vector.steps.iter().enumerate() {
        if let Err(e) = run_step(rules, &mut used, step) {
            return Err(format!("step {number}: {e}"));
        }
    }
    if used == SlotsUsed(vector.after.used) {
        Ok(())
    } else {
        Err(format!(
            "after: used {}, expected {}",
            used.0, vector.after.used
        ))
    }
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    let failures: Vec<String> = vectors
        .iter()
        .filter_map(|vector| match run(vector) {
            Ok(()) => None,
            Err(e) => Some(format!("{}: {e}", vector.id)),
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}
