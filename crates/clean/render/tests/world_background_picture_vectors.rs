#![cfg(test)]

use core::num::Wrapping;

use render::level_lines::{
    BackPreparation, BackgroundPicture, EdgeDistance, FrontAlignment, FrontDeparture, FrontPicture,
    LevelLine, LevelLines, LineAxis, PassagePicture, PictureCut, PlacedLine, RoomBlock,
    ShaftAnchor, ShaftDeparture,
};
use serde::Deserialize;
use types::{Pair, Position, Px, fixed};

const HEADER_KEYS: [&str; 9] = [
    "id",
    "source",
    "entries",
    "row",
    "frame",
    "alignment",
    "anchor",
    "prepared",
    "cut",
];

const UNCITED_ROOM_BLOCK: RoomBlock = Pair { x: 0, y: 0 };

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
    alignment: Option<Whole>,
    anchor: Option<Whole>,
    prepared: Option<Whole>,
    #[serde(default)]
    cut: Vec<Cut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    restore: Option<bool>,
    destination_form: FrontPicture,
    old_front: Option<bool>,
    service_view: Option<Whole>,
    lines: Option<Vec<(LineAxis, u8)>>,
    aligned_start: Option<Whole>,
    prior_front_scroll: Option<Whole>,
    shaft_departure: Option<Whole>,
    back_slide_view: Option<Whole>,
    ordinary_view: Option<Whole>,
    quake_back: Option<[i16; 2]>,
    publish: Option<bool>,
    published: Option<Whole>,
    after_alignment: Option<Whole>,
    after_anchor: Option<Whole>,
    #[serde(default)]
    placed: Vec<(LineAxis, u16, u16)>,
    back: Option<Vec<i32>>,
    publishable: Option<Whole>,
}

fn px(whole: i32) -> Px {
    Wrapping(u16::try_from(whole.rem_euclid(0x1_0000)).unwrap())
}

fn pixels([x, y]: Whole) -> Pair<Px> {
    Pair { x: px(x), y: px(y) }
}

fn position(whole: Whole) -> Position {
    let at = pixels(whole);
    Pair {
        x: fixed(at.x, 0),
        y: fixed(at.y, 0),
    }
}

fn level_lines(cut: &Cut) -> Option<LevelLines> {
    let service_view = position(cut.service_view?);
    let lines = cut
        .lines
        .as_ref()?
        .iter()
        .map(|&(axis, edge)| LevelLine {
            axis,
            first_block: UNCITED_ROOM_BLOCK,
            edge: EdgeDistance::new(edge).unwrap(),
        })
        .collect();
    Some(LevelLines {
        service_view,
        lines,
    })
}

fn back_preparation(cut: &Cut) -> Option<BackPreparation> {
    if let Some(view) = cut.back_slide_view {
        return Some(BackPreparation::ShaftSlide(position(view)));
    }
    let [x, y] = cut.quake_back?;
    Some(BackPreparation::Ordinary {
        view: position(cut.ordinary_view?),
        shake: Pair { x, y },
    })
}

fn picture_cut(cut: &Cut) -> PictureCut {
    PictureCut {
        form: cut.destination_form,
        passage: if cut.old_front == Some(true) {
            PassagePicture::KeepsOldFront
        } else {
            PassagePicture::FollowsDestination
        },
        departure: cut
            .aligned_start
            .zip(cut.prior_front_scroll)
            .map(|(start, scroll)| FrontDeparture {
                aligned_start: position(start),
                prior_front_scroll: pixels(scroll),
            }),
        lines: level_lines(cut),
        shaft_departure: cut.shaft_departure.map(|start| ShaftDeparture {
            aligned_start: position(start),
        }),
        back: back_preparation(cut),
    }
}

fn restored(picture: &BackgroundPicture) -> BackgroundPicture {
    let saved = toml::to_string(picture).unwrap();
    toml::from_str(&saved).unwrap()
}

fn starting(header: &Header) -> BackgroundPicture {
    let mut picture = BackgroundPicture::fresh(pixels(header.prepared.unwrap_or([0, 0])));
    if let Some(alignment) = header.alignment {
        picture.alignment = FrontAlignment(pixels(alignment));
    }
    picture.anchor = header.anchor.map(|anchor| ShaftAnchor(pixels(anchor)));
    picture
}

fn run_cut(id: &str, number: usize, picture: &mut BackgroundPicture, cut: &Cut) {
    let at = format!("{id} cut {number}");
    if cut.restore == Some(true) {
        *picture = restored(picture);
    }
    let request = picture.step(&picture_cut(cut));
    if let Some(alignment) = cut.after_alignment {
        assert_eq!(picture.alignment, FrontAlignment(pixels(alignment)), "{at}");
    }
    let anchor = cut.after_anchor.map(|anchor| ShaftAnchor(pixels(anchor)));
    assert_eq!(picture.anchor, anchor, "{at}: anchor");
    let placed: Vec<PlacedLine> = cut
        .placed
        .iter()
        .map(|&(axis, x, y)| PlacedLine {
            axis,
            first_block: Pair { x, y },
        })
        .collect();
    assert_eq!(request.front_lines, placed, "{at}: placed lines");
    let back = match cut.back.as_deref() {
        None | Some([]) => None,
        Some(&[x, y]) => Some(pixels([x, y])),
        Some(other) => panic!("{at}: back {other:?} is no pair"),
    };
    assert_eq!(request.back.prepared, back, "{at}: prepared back scroll");
    assert_eq!(
        request.back.publishable,
        cut.publishable.map(pixels),
        "{at}: publishable"
    );
    if cut.publish == Some(true) {
        assert_eq!(
            request.back.publishable,
            cut.published.map(pixels),
            "{at}: published"
        );
    }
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
    let text = vector_file::read("world-background-picture").unwrap();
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
        let mut picture = starting(&header);
        let cuts = if own.is_empty() {
            core::mem::take(&mut header.cut)
        } else {
            own
        };
        for (number, cut) in cuts.iter().enumerate() {
            run_cut(&header.id, number, &mut picture, cut);
        }
    }
}
