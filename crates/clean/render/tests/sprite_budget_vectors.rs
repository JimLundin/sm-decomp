#![cfg(test)]

use render::budget::{
    Draw, Drawn, Pieces, Placement, Rules, SlotsUsed, TableSize, begin_frame, draw, finish_frame,
};
use serde::Deserialize;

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
    steps: vector_file::NonEmpty<Step>,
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
#[serde(tag = "kind", deny_unknown_fields)]
enum Step {
    Begin(vector_file::EmptyTable),
    Draw {
        draw: DrawName,
        pieces: Option<u16>,
        placed: Option<Vec<Run>>,
        unshown: Option<u16>,
    },
    RefusedDraw {
        draw: DrawName,
        pieces: Option<u16>,
    },
    Finish {
        hidden: HiddenRow,
    },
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

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("sprite-budget").expect("the vector file reads")
}

fn rules_of(vector: &Vector) -> Rules {
    let Some(row) = vector.rules.as_ref() else {
        return Rules::REFERENCE;
    };
    Rules {
        slots: TableSize::new(row.slots).expect("a table size"),
    }
}

fn expected_placements(runs: &[Run]) -> Vec<Placed> {
    runs.iter()
        .flat_map(|run| match (run.at, run.count, run.beyond) {
            (Some(at), Some(count), None) => (at..at.strict_add(count)).map(Placed::Slot).collect(),
            (None, None, Some(beyond)) => Vec::from([Placed::Beyond(beyond)]),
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

fn named_draw(name: DrawName, pieces: Option<u16>) -> Draw {
    let piece_count = Pieces(pieces.unwrap_or(0));
    match name {
        DrawName::Wrapping => Draw::Wrapping(piece_count),
        DrawName::Capped => Draw::Capped(piece_count),
        DrawName::Lone => Draw::Lone,
    }
}

fn check_draw(the_draw: Draw, drawn: Drawn, runs: &[Run], unshown: u16) -> Result<(), String> {
    let placed: Vec<Placed> = drawn.placements.into_iter().map(as_placed).collect();
    let placements = expected_placements(runs);
    if placed != placements {
        return Err(format!(
            "{the_draw:?}: placed {placed:?}, expected {placements:?}"
        ));
    }
    if drawn.unshown == Pieces(unshown) {
        Ok(())
    } else {
        Err(format!(
            "{the_draw:?}: unshown {:?}, expected {unshown}",
            drawn.unshown
        ))
    }
}

fn run_finish(rules: Rules, used: &mut SlotsUsed, hidden: &HiddenRow) -> Result<(), String> {
    let actual = finish_frame(rules, used).map(|slots| (slots.first.get(), slots.last.get()));
    let expected = hidden.from.zip(hidden.to);
    if actual == expected {
        Ok(())
    } else {
        Err(format!("finish: hidden {actual:?}, expected {expected:?}"))
    }
}

fn run_refused_draw(rules: Rules, used: &mut SlotsUsed, request: Draw) -> Result<(), String> {
    let Ok(drawn) = draw(rules, used, request) else {
        return Ok(());
    };
    Err(format!("{request:?}: expected refused, got {drawn:?}"))
}

fn run_step(rules: Rules, used: &mut SlotsUsed, step: &Step) -> Result<(), String> {
    match step {
        Step::Begin(_) => {
            begin_frame(used);
            Ok(())
        }
        Step::Draw {
            draw: name,
            pieces,
            placed,
            unshown,
        } => {
            let request = named_draw(*name, pieces.as_ref().copied());
            let runs = placed.as_deref().unwrap_or_default();
            let expected_unshown = unshown.unwrap_or(0);
            let drawn = draw(rules, used, request).map_err(|_| format!("{request:?}: refused"))?;
            check_draw(request, drawn, runs, expected_unshown)
        }
        Step::RefusedDraw { draw: name, pieces } => {
            run_refused_draw(rules, used, named_draw(*name, pieces.as_ref().copied()))
        }
        Step::Finish { hidden } => run_finish(rules, used, hidden),
    }
}

fn run(vector: &Vector) -> Result<(), String> {
    let rules = rules_of(vector);
    let mut used = SlotsUsed(vector.before.used);
    for (number, step) in vector.steps.iter().enumerate() {
        run_step(rules, &mut used, step).map_err(|e| format!("step {number}: {e}"))?;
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
    let _ = vector_file::check_cases(
        vectors()
            .iter()
            .map(|vector| run(vector).map_err(|error| format!("{}: {error}", vector.id))),
    )
    .expect("every vector case passes");
}
