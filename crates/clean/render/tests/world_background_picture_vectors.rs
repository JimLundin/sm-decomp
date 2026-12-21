#![cfg(test)]

use core::num::Wrapping;

use render::level_lines::{
    BackPreparation, BackgroundPicture, EdgeDistance, FrontAlignment, FrontDeparture, FrontPicture,
    LevelLine, LevelLines, LineAxis, PassagePicture, PictureCut, PlacedLine, RoomBlock,
    ShaftAnchor, ShaftDeparture,
};
use serde::Deserialize;
use types::{Pair, Position, Px, fixed};

const UNCITED_ROOM_BLOCK: RoomBlock = Pair { x: 0, y: 0 };

type Whole = [i32; 2];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    alignment: Option<Whole>,
    anchor: Option<Whole>,
    prepared: Option<Whole>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    checkpoint: Option<Checkpoint>,
    destination_form: FrontPicture,
    passage: Option<PassagePicture>,
    service_view: Option<Whole>,
    lines: Option<Vec<(LineAxis, u8)>>,
    aligned_start: Option<Whole>,
    prior_front_scroll: Option<Whole>,
    shaft_departure: Option<Whole>,
    back_slide_view: Option<Whole>,
    ordinary_view: Option<Whole>,
    quake_back: Option<[i16; 2]>,
    publication: Option<Publication>,
    after_alignment: Option<Whole>,
    after_anchor: Option<Whole>,
    #[serde(default)]
    placed: Vec<(LineAxis, u16, u16)>,
    back: Option<Vec<i32>>,
    publishable: Option<Whole>,
}

#[derive(Clone, Copy, Deserialize)]
enum Checkpoint {
    Restore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    scroll: Option<Whole>,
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
        passage: cut.passage.unwrap_or(PassagePicture::FollowsDestination),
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

fn starting(start: &Start) -> BackgroundPicture {
    let mut picture = BackgroundPicture::fresh(pixels(start.prepared.unwrap_or([0, 0])));
    if let Some(alignment) = start.alignment {
        picture.alignment = FrontAlignment(pixels(alignment));
    }
    picture.anchor = start.anchor.map(|anchor| ShaftAnchor(pixels(anchor)));
    picture
}

fn run_cut(id: &str, number: usize, picture: &mut BackgroundPicture, cut: &Cut) {
    let at = format!("{id} cut {number}");
    if matches!(cut.checkpoint, Some(Checkpoint::Restore)) {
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
    if let Some(publication) = &cut.publication {
        assert_eq!(
            request.back.publishable,
            publication.scroll.map(pixels),
            "{at}: published"
        );
    }
}

#[test]
fn every_vector_holds() {
    let text = vector_file::read("world-background-picture").unwrap();
    for vector in vector_file::spec::cut_vectors(&text).unwrap() {
        let start: Start = vector.start;
        let mut picture = starting(&start);
        for (number, cut) in vector.cuts.iter().enumerate() {
            run_cut(&vector.id, number, &mut picture, cut);
        }
    }
}
