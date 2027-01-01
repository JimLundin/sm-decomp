#![cfg(test)]

use render::budget::{
    Draw, Drawn, Pieces, Placement, Rules, SlotsUsed, TableSize, draw, finish_frame,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    entries: Vec<String>,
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

impl StateRow {
    fn cursor(&self, rules: Rules, phase: &str) -> Result<SlotsUsed, String> {
        SlotsUsed::restore(rules, self.used).map_err(|_| {
            format!(
                "{phase}: used {} exceeds reach {}",
                self.used,
                rules.slots.reach()
            )
        })
    }
}

fn rules_of(vector: &Vector) -> Rules {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    let Some(row) = vector.rules.as_ref() else {
        return Rules::REFERENCE;
    };
    Rules {
        slots: TableSize::new(row.slots).expect("a table size"),
    }
}

fn expected_placements(runs: &[Run]) -> Vec<Placed> {
    runs.iter()
        .flat_map(|run| run_placements(run).expect("a run is `at` with `count`, or `beyond`"))
        .collect()
}

fn run_placements(run: &Run) -> Option<Vec<Placed>> {
    match (run.at, run.count, run.beyond) {
        (Some(at), Some(count), None) => {
            Some((at..at.strict_add(count)).map(Placed::Slot).collect())
        }
        (None, None, Some(beyond)) => Some(Vec::from([Placed::Beyond(beyond)])),
        _ => None,
    }
}

fn as_placed(placement: Placement) -> Placed {
    match placement {
        Placement::Slot(slot) => Placed::Slot(slot.get()),
        Placement::Beyond(setting) => Placed::Beyond(setting.get()),
    }
}

impl DrawName {
    fn request(self, pieces: Option<u16>) -> Result<Draw, String> {
        match (self, pieces.map(Pieces)) {
            (Self::Wrapping, Some(count)) => Ok(Draw::Wrapping(count)),
            (Self::Capped, Some(count)) => Ok(Draw::Capped(count)),
            (Self::Lone, None) => Ok(Draw::Lone),
            (Self::Wrapping, None) => Err(String::from("wrapping draw requires pieces")),
            (Self::Capped, None) => Err(String::from("capped draw requires pieces")),
            (Self::Lone, Some(_)) => Err(String::from("lone draw must omit pieces")),
        }
    }
}

fn check_draw(the_draw: Draw, drawn: Drawn, runs: &[Run], unshown: u16) -> Result<(), String> {
    let placed: Vec<Placed> = drawn.placements.into_iter().map(as_placed).collect();
    let placements = expected_placements(runs);
    if placed == placements {
        check_unshown(the_draw, drawn.unshown, unshown)
    } else {
        Err(format!(
            "{the_draw:?}: placed {placed:?}, expected {placements:?}"
        ))
    }
}

fn check_unshown(the_draw: Draw, left_unshown: Pieces, unshown: u16) -> Result<(), String> {
    if left_unshown == Pieces(unshown) {
        Ok(())
    } else {
        Err(format!(
            "{the_draw:?}: unshown {left_unshown:?}, expected {unshown}"
        ))
    }
}

fn run_finish(rules: Rules, used: &mut SlotsUsed, hidden: &HiddenRow) -> Result<(), String> {
    let expected = match (hidden.from, hidden.to) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err("missing hidden.from"),
        (Some(_), None) => Err("missing hidden.to"),
        (Some(from), Some(to)) => Ok(Some(from..=to)),
    }?;
    let actual = finish_frame(rules, used).map(|slots| slots.first.get()..=slots.last.get());
    if actual == expected {
        Ok(())
    } else {
        Err(format!("finish: hidden {actual:?}, expected {expected:?}"))
    }
}

fn run_refused_draw(rules: Rules, used: &mut SlotsUsed, request: Draw) -> Result<(), String> {
    let before = *used;
    match draw(rules, used, request) {
        Ok(drawn) => Err(format!("{request:?}: expected refused, got {drawn:?}")),
        Err(_) if *used == before => Ok(()),
        Err(_) => Err(format!(
            "{request:?}: refusal changed used from {} to {}",
            before.count(),
            used.count()
        )),
    }
}

fn run_step(rules: Rules, used: &mut SlotsUsed, step: &Step) -> Result<(), String> {
    match step {
        Step::Begin(_) => {
            used.begin_frame();
            Ok(())
        }
        Step::Draw {
            draw: name,
            pieces,
            placed,
            unshown,
        } => {
            let request = name.request(*pieces)?;
            let runs = placed.as_deref().unwrap_or_default();
            let expected_unshown = unshown.unwrap_or(0);
            let drawn = draw(rules, used, request).map_err(|_| format!("{request:?}: refused"))?;
            check_draw(request, drawn, runs, expected_unshown)
        }
        &Step::RefusedDraw { draw: name, pieces } => {
            run_refused_draw(rules, used, name.request(pieces)?)
        }
        Step::Finish { hidden } => run_finish(rules, used, hidden),
    }
}

fn run(vector: &Vector) -> Result<(), String> {
    let rules = rules_of(vector);
    let mut used = vector.before.cursor(rules, "before")?;
    for (number, step) in vector.steps.iter().enumerate() {
        run_step(rules, &mut used, step).map_err(|e| format!("step {number}: {e}"))?;
    }
    if used == vector.after.cursor(rules, "after")? {
        Ok(())
    } else {
        Err(format!(
            "after: used {}, expected {}",
            used.count(),
            vector.after.used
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

fn check_refusal(source: &str, expected: &str) {
    let step: Step = toml::from_str(source).unwrap();
    let before = SlotsUsed::restore(Rules::REFERENCE, 1).unwrap();
    let mut used = before;
    assert_eq!(
        run_step(Rules::REFERENCE, &mut used, &step)
            .err()
            .as_deref(),
        Some(expected),
        "{source}"
    );
    assert_eq!(used, before, "{source}");
}

#[test]
fn missing_hidden_endpoints_do_not_finish_the_frame() {
    check_refusal(
        "kind = 'Finish'\nhidden = { to = 1 }",
        "missing hidden.from",
    );
    check_refusal(
        "kind = 'Finish'\nhidden = { from = 1 }",
        "missing hidden.to",
    );
}

#[test]
fn malformed_draw_shapes_do_not_reach_the_engine() {
    check_refusal(
        "kind = 'Draw'\ndraw = 'wrapping'",
        "wrapping draw requires pieces",
    );
    check_refusal(
        "kind = 'RefusedDraw'\ndraw = 'capped'",
        "capped draw requires pieces",
    );
    check_refusal(
        "kind = 'Draw'\ndraw = 'lone'\npieces = 0",
        "lone draw must omit pieces",
    );
    check_refusal(
        "kind = 'Draw'\ndraw = 'lone'\npieces = 1",
        "lone draw must omit pieces",
    );
    check_refusal(
        "kind = 'RefusedDraw'\ndraw = 'lone'\npieces = 0",
        "lone draw must omit pieces",
    );
    check_refusal(
        "kind = 'RefusedDraw'\ndraw = 'lone'\npieces = 1",
        "lone draw must omit pieces",
    );
}

#[test]
fn explicit_zero_is_a_valid_count() {
    assert_eq!(
        DrawName::Wrapping.request(Some(0)),
        Ok(Draw::Wrapping(Pieces(0)))
    );
    assert_eq!(
        DrawName::Capped.request(Some(0)),
        Ok(Draw::Capped(Pieces(0)))
    );
    assert_eq!(DrawName::Lone.request(None), Ok(Draw::Lone));
}

#[test]
fn finish_compares_empty_and_singleton_hidden_ranges() {
    let rules = Rules::REFERENCE;
    let last = rules.slots.slots().strict_sub(1);
    let mut used = SlotsUsed::restore(rules, last).unwrap();
    let singleton = toml::from_str(&format!(
        "kind = 'Finish'\nhidden = {{ from = {last}, to = {last} }}"
    ))
    .unwrap();
    assert_eq!(run_step(rules, &mut used, &singleton), Ok(()));
    assert_eq!(used, SlotsUsed::NONE);

    let mut full = SlotsUsed::restore(rules, rules.slots.slots()).unwrap();
    let empty = toml::from_str("kind = 'Finish'\nhidden = {}").unwrap();
    assert_eq!(run_step(rules, &mut full, &empty), Ok(()));
    assert_eq!(full, SlotsUsed::NONE);
}
