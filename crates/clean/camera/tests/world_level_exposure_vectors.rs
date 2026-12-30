#![cfg(test)]

use core::num::Wrapping;

use camera::{ExposureState, ExposureTurn, ViewPosition};
use render::level_lines::{EdgeDistance, LevelLine, LevelLines, LineAxis};
use serde::Deserialize;
use types::{Pair, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    old: Option<Pair<i16>>,
}

#[derive(Clone, Copy, Deserialize)]
enum TurnShape {
    Serve,
    Depart,
    Move,
    Hold,
    Start,
}

#[derive(Clone, Copy, Deserialize)]
enum Checkpoint {
    Carried,
    Restored,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    restore: Option<Checkpoint>,
    turn: TurnShape,
    direction: Option<types::Side>,
    service_view: Option<Pair<i32>>,
    #[serde(rename = "carried_view")]
    _carried_view: Option<Pair<i32>>,
    after: Pair<i16>,
    lines: Vec<LineRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineRow {
    axis: LineAxis,
    x: i16,
    y: i16,
    edge: u8,
}

fn view(Pair { x, y }: Pair<i32>) -> ViewPosition {
    let px = |whole: i32| Wrapping(u16::try_from(whole.rem_euclid(0x1_0000)).unwrap());
    ViewPosition(Pair {
        x: fixed(px(x), 0),
        y: fixed(px(y), 0),
    })
}

fn required<T>(value: Option<T>, at: &str, needed: &str) -> T {
    assert_eq!(
        value.as_ref().map(|_| needed),
        Some(needed),
        "{at}: {needed}"
    );
    value.expect("a required value")
}

fn service(cut: &Cut, at: &str) -> ViewPosition {
    view(required(cut.service_view, at, "a service view"))
}

struct ExposureCut {
    after: ExposureState,
    lines: Option<LevelLines>,
}

fn carried_over(current: ExposureState, cut: &Cut) -> ExposureState {
    if matches!(cut.restore, Some(Checkpoint::Restored)) {
        toml::from_str(&toml::to_string(&current).unwrap()).unwrap()
    } else {
        current
    }
}

fn run_cut(at: &str, state: Option<ExposureState>, cut: &Cut) -> ExposureCut {
    let carried = state.map(|current| carried_over(current, cut));
    match cut.turn {
        TurnShape::Serve => {
            let mut next_state = required(carried, at, "an old pair");
            let lines = next_state.play(service(cut, at));
            ExposureCut {
                after: next_state,
                lines,
            }
        }
        TurnShape::Start => ExposureCut {
            after: ExposureState::filled(service(cut, at)),
            lines: None,
        },
        TurnShape::Depart => serviced(
            ExposureTurn::Depart {
                service: service(cut, at),
                travel: required(cut.direction, at, "a direction"),
            },
            carried,
            at,
        ),
        TurnShape::Move => serviced(ExposureTurn::Slide(service(cut, at)), carried, at),
        TurnShape::Hold => serviced(ExposureTurn::Hold, carried, at),
    }
}

fn serviced(turn: ExposureTurn, carried: Option<ExposureState>, at: &str) -> ExposureCut {
    let mut initial_state = required(carried, at, "an old pair");
    let lines = initial_state.passage(turn);
    ExposureCut {
        after: initial_state,
        lines,
    }
}

fn expected(cut: &Cut) -> Option<LevelLines> {
    if cut.lines.is_empty() {
        None
    } else {
        let lines = cut
            .lines
            .iter()
            .map(|&LineRow { axis, x, y, edge }| LevelLine {
                axis,
                first_block: Pair { x, y },
                edge: EdgeDistance::new(edge).unwrap(),
            })
            .collect();
        let ViewPosition(service_view) = view(cut.service_view?);
        Some(LevelLines {
            service_view,
            lines,
        })
    }
}

#[test]
fn every_vector_holds() {
    let text = vector_file::read("world-level-exposure").unwrap();
    for vector in vector_file::cut_vectors::parse(&text).unwrap() {
        let start: Start = vector.start;
        let first = Reached {
            state: start.old.map(|serviced| ExposureState { serviced }),
            number: 0,
        };
        let id = &vector.id;
        let _ = vector
            .cuts
            .iter()
            .fold(first, |reached, cut| check_cut(id, reached, cut));
    }
}

struct Reached {
    state: Option<ExposureState>,
    number: usize,
}

fn check_cut(id: &str, Reached { state, number }: Reached, cut: &Cut) -> Reached {
    let at = format!("{id} cut {number}");
    let ExposureCut { after, lines } = run_cut(&at, state, cut);
    assert_eq!(after.serviced, cut.after, "{at}: last serviced");
    assert_eq!(lines, expected(cut), "{at}: lines");
    Reached {
        state: Some(after),
        number: number.checked_add(1).unwrap(),
    }
}
