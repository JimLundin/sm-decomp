#![cfg(test)]

use core::num::Wrapping;

use camera::{ExposureState, ExposureTurn, HorizontalTravel, ViewPosition};
use render::level_lines::{EdgeDistance, LevelLine, LevelLines, LineAxis, RoomBlock};
use serde::Deserialize;
use types::{Pair, fixed};

type Whole = [i32; 2];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    old: Option<[i16; 2]>,
}

#[derive(Clone, Copy, Deserialize)]
enum TurnShape {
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
    turn: Option<TurnShape>,
    direction: Option<HorizontalTravel>,
    service_view: Option<Whole>,
    #[serde(rename = "carried_view")]
    _carried_view: Option<Whole>,
    after: [i16; 2],
    lines: Vec<LineRow>,
}

#[derive(Deserialize)]
struct LineRow {
    axis: LineAxis,
    x: i16,
    y: i16,
    edge: u8,
}

fn view([x, y]: Whole) -> ViewPosition {
    let px = |whole: i32| Wrapping(u16::try_from(whole.rem_euclid(0x1_0000)).unwrap());
    ViewPosition(Pair {
        x: fixed(px(x), 0),
        y: fixed(px(y), 0),
    })
}

const fn blocks([x, y]: [i16; 2]) -> RoomBlock {
    Pair { x, y }
}

fn required<T>(value: Option<T>, at: &str, needed: &str) -> T {
    match value {
        Some(required) => required,
        None => panic!("{at}: {needed}"),
    }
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
    let mut carried_state = state.map(|current| carried_over(current, cut));
    let mut carried = || required(carried_state.take(), at, "an old pair");
    let mut serviced = |turn: ExposureTurn| {
        let mut initial_state = carried();
        let lines = initial_state.passage(turn);
        ExposureCut {
            after: initial_state,
            lines,
        }
    };
    match cut.turn {
        None => {
            let mut next_state = carried();
            let lines = next_state.play(service(cut, at));
            ExposureCut {
                after: next_state,
                lines,
            }
        }
        Some(TurnShape::Start) => ExposureCut {
            after: ExposureState::filled(service(cut, at)),
            lines: None,
        },
        Some(TurnShape::Depart) => serviced(ExposureTurn::Depart {
            service: service(cut, at),
            travel: required(cut.direction, at, "a direction"),
        }),
        Some(TurnShape::Move) => serviced(ExposureTurn::Slide(service(cut, at))),
        Some(TurnShape::Hold) => serviced(ExposureTurn::Hold),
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
        Some(LevelLines {
            service_view: view(cut.service_view?).0,
            lines,
        })
    }
}

#[test]
fn every_vector_holds() {
    let text = vector_file::read("world-level-exposure").unwrap();
    for vector in vector_file::spec::cut_vectors(&text).unwrap() {
        let start: Start = vector.start;
        let first = Reached {
            state: start.old.map(|old| ExposureState {
                serviced: blocks(old),
            }),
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
    assert_eq!(after.serviced, blocks(cut.after), "{at}: last serviced");
    assert_eq!(lines, expected(cut), "{at}: lines");
    Reached {
        state: Some(after),
        number: number.checked_add(1).unwrap(),
    }
}
