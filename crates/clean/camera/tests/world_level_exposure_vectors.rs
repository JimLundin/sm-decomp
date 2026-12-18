#![cfg(test)]

use core::num::Wrapping;

use camera::{ExposureState, ExposureTurn, HorizontalTravel, ViewPosition};
use render::level_lines::{EdgeDistance, LevelLine, LevelLines, LineAxis, RoomBlock};
use serde::Deserialize;
use types::{Pair, fixed};

const HEADER_KEYS: [&str; 7] = ["id", "source", "entries", "row", "frame", "old", "cut"];

type Whole = [i32; 2];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    vector: Vec<toml::Table>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    id: String,
    source: Source,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    row: Option<String>,
    frame: Option<u32>,
    old: Option<[i16; 2]>,
    #[serde(default)]
    cut: Vec<Cut>,
}

#[derive(Clone, Copy, Deserialize)]
enum TurnShape {
    Depart,
    Move,
    Hold,
    Start,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    restore: Option<bool>,
    turn: Option<TurnShape>,
    direction: Option<HorizontalTravel>,
    service_view: Option<Whole>,
    #[serde(rename = "carried_view")]
    _carried_view: Option<Whole>,
    after: [i16; 2],
    lines: Vec<(LineAxis, i16, i16, u8)>,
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

fn service(cut: &Cut, at: &str) -> ViewPosition {
    view(
        cut.service_view
            .unwrap_or_else(|| panic!("{at}: a service view")),
    )
}

fn run_cut(
    at: &str,
    state: Option<ExposureState>,
    cut: &Cut,
) -> (ExposureState, Option<LevelLines>) {
    let mut state = state.map(|state| {
        if cut.restore == Some(true) {
            toml::from_str(&toml::to_string(&state).unwrap()).unwrap()
        } else {
            state
        }
    });
    let mut carried = || state.take().unwrap_or_else(|| panic!("{at}: an old pair"));
    let mut serviced = |turn: ExposureTurn| {
        let mut state = carried();
        let lines = state.passage(turn);
        (state, lines)
    };
    match cut.turn {
        None => {
            let mut state = carried();
            let lines = state.play(service(cut, at));
            (state, lines)
        }
        Some(TurnShape::Start) => (ExposureState::filled(service(cut, at)), None),
        Some(TurnShape::Depart) => serviced(ExposureTurn::Depart {
            service: service(cut, at),
            travel: cut.direction.unwrap_or_else(|| panic!("{at}: a direction")),
        }),
        Some(TurnShape::Move) => serviced(ExposureTurn::Slide(service(cut, at))),
        Some(TurnShape::Hold) => serviced(ExposureTurn::Hold),
    }
}

fn expected(cut: &Cut) -> Option<LevelLines> {
    if cut.lines.is_empty() {
        return None;
    }
    let lines = cut
        .lines
        .iter()
        .map(|&(axis, x, y, edge)| LevelLine {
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

fn split(mut vector: toml::Table) -> (Header, Vec<Cut>) {
    let head: toml::Table = HEADER_KEYS
        .iter()
        .filter_map(|&key| vector.remove_entry(key))
        .collect();
    let header: Header = toml::Value::Table(head).try_into().unwrap();
    if vector.is_empty() {
        return (header, Vec::new());
    }
    let cut: Cut = toml::Value::Table(vector).try_into().unwrap();
    (header, vec![cut])
}

#[test]
fn every_vector_holds() {
    let text = vector_file::read("world-level-exposure").unwrap();
    let file: File = toml::from_str(&text).unwrap();
    for vector in file.vector {
        let (mut header, own) = split(vector);
        assert!(
            header.cut.is_empty() != own.is_empty(),
            "{}: a vector is one cut or a sequence of cuts",
            header.id
        );
        match header.source {
            Source::Recorded => assert!(header.row.is_some() && header.frame.is_some()),
            Source::Constructed => {}
        }
        let cuts = if own.is_empty() {
            core::mem::take(&mut header.cut)
        } else {
            own
        };
        let mut state = header.old.map(|old| ExposureState {
            serviced: blocks(old),
        });
        for (number, cut) in cuts.iter().enumerate() {
            let at = format!("{} cut {number}", header.id);
            let (after, lines) = run_cut(&at, state, cut);
            assert_eq!(after.serviced, blocks(cut.after), "{at}: last serviced");
            assert_eq!(lines, expected(cut), "{at}: lines");
            state = Some(after);
        }
    }
}
