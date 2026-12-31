#![cfg(test)]

use core::num::Wrapping;

use render::level_lines::{
    BackPreparation, BackgroundPicture, EdgeDistance, FrontAlignment, FrontDeparture, FrontLine,
    FrontPicture, LevelLine, LevelLines, LineAxis, PassagePicture, PictureCut, PlacedLine,
    ShaftAnchor, ShaftDeparture,
};
use serde::Deserialize;
use types::{Pair, Position, Px, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    alignment: Option<[i32; 2]>,
    anchor: Option<[i32; 2]>,
    prepared: Option<[i32; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    checkpoint: Option<Checkpoint>,
    destination_form: FrontPicture,
    passage: Option<PassagePicture>,
    level_lines: Option<LineOffer>,
    departure: Option<Departure>,
    shaft_departure: Option<[i32; 2]>,
    back_preparation: Option<BackOffer>,
    publication: Option<Publication>,
    after_alignment: Option<[i32; 2]>,
    after_anchor: Option<[i32; 2]>,
    #[serde(default)]
    placed: Vec<PlacedRow>,
    back: Option<Vec<i32>>,
    publishable: Option<[i32; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Departure {
    aligned_start: [i32; 2],
    prior_front_scroll: [i32; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineOffer {
    service_view: [i32; 2],
    lines: Vec<OfferedLine>,
}

#[derive(Deserialize)]
struct OfferedLine {
    axis: LineAxis,
    edge: EdgeDistance,
    first_block: Pair<i16>,
}

#[derive(Deserialize)]
struct PlacedRow {
    axis: LineAxis,
    source: Pair<i16>,
    first_block: Pair<u16>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum BackOffer {
    ShaftSlide {
        view: [i32; 2],
    },
    Ordinary {
        view: [i32; 2],
        quake: Option<[i16; 2]>,
    },
}

#[derive(Clone, Copy, Deserialize)]
enum Checkpoint {
    Restore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    scroll: Option<[i32; 2]>,
}

fn px(whole: i32) -> Px {
    Wrapping(u16::try_from(whole.rem_euclid(0x1_0000)).unwrap())
}

fn pixels([x, y]: [i32; 2]) -> Pair<Px> {
    Pair { x: px(x), y: px(y) }
}

fn position(whole: [i32; 2]) -> Position {
    let at = pixels(whole);
    Pair {
        x: fixed(at.x, 0),
        y: fixed(at.y, 0),
    }
}

impl LineOffer {
    fn model(&self) -> LevelLines {
        LevelLines {
            service_view: position(self.service_view),
            lines: self
                .lines
                .iter()
                .map(
                    |&OfferedLine {
                         axis,
                         edge,
                         first_block,
                     }| LevelLine {
                        axis,
                        first_block,
                        edge,
                    },
                )
                .collect(),
        }
    }
}

impl BackOffer {
    fn model(self) -> Option<BackPreparation> {
        match self {
            Self::ShaftSlide { view } => Some(BackPreparation::ShaftSlide(position(view))),
            Self::Ordinary { view, quake } => quake.map(|[x, y]| BackPreparation::Ordinary {
                view: position(view),
                shake: Pair { x, y },
            }),
        }
    }
}

fn picture_cut(cut: &Cut) -> PictureCut {
    PictureCut {
        form: cut.destination_form,
        passage: cut.passage.unwrap_or(PassagePicture::FollowsDestination),
        departure: cut.departure.as_ref().map(|departure| FrontDeparture {
            aligned_start: position(departure.aligned_start),
        }),
        front: None,
        lines: cut.level_lines.as_ref().map(LineOffer::model),
        shaft_departure: cut.shaft_departure.map(|start| ShaftDeparture {
            aligned_start: position(start),
        }),
        back: cut.back_preparation.and_then(BackOffer::model),
    }
}

fn restored(picture: &BackgroundPicture) -> BackgroundPicture {
    let saved = toml::to_string(picture).unwrap();
    toml::from_str(&saved).unwrap()
}

fn starting(start: &Start) -> BackgroundPicture {
    let fresh =
        BackgroundPicture::fresh(pixels([0, 0]), pixels(start.prepared.unwrap_or_default()));
    BackgroundPicture {
        alignment: match start.alignment {
            Some(alignment) => FrontAlignment(pixels(alignment)),
            None => fresh.alignment,
        },
        anchor: start.anchor.map(|anchor| ShaftAnchor(pixels(anchor))),
        ..fresh
    }
}

fn placed_lines(cut: &Cut) -> Vec<FrontLine> {
    cut.placed
        .iter()
        .map(
            |&PlacedRow {
                 axis,
                 source,
                 first_block,
             }| FrontLine {
                source,
                destination: PlacedLine { axis, first_block },
            },
        )
        .collect()
}

fn prepared_back(cut: &Cut, at: &str) -> Option<Pair<Px>> {
    match cut.back.as_deref() {
        None | Some([]) => None,
        Some(back) => {
            let pair = <[i32; 2]>::try_from(back).ok();
            assert_ne!(pair, None, "{at}: back {back:?} is no pair");
            pair.map(pixels)
        }
    }
}

fn run_cut(id: &str, number: usize, carried: BackgroundPicture, cut: &Cut) -> BackgroundPicture {
    let at = format!("{id} cut {number}");
    let carried = BackgroundPicture {
        prepared_front: cut
            .departure
            .as_ref()
            .map_or(carried.prepared_front, |departure| {
                pixels(departure.prior_front_scroll)
            }),
        ..carried
    };
    let mut picture = if matches!(cut.checkpoint, Some(Checkpoint::Restore)) {
        restored(&carried)
    } else {
        carried
    };
    let request = picture.step(&picture_cut(cut));
    if let Some(alignment) = cut.after_alignment {
        assert_eq!(picture.alignment, FrontAlignment(pixels(alignment)), "{at}");
    }
    let anchor = cut.after_anchor.map(|anchor| ShaftAnchor(pixels(anchor)));
    assert_eq!(picture.anchor, anchor, "{at}: anchor");
    assert_eq!(request.front_lines, placed_lines(cut), "{at}: placed lines");
    let back = prepared_back(cut, &at);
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
    picture
}

#[test]
fn partial_picture_offers_are_rejected() {
    for offer in [
        "departure = { aligned_start = [0, 0] }",
        "level_lines = { service_view = [0, 0] }",
        r#"back_preparation = { kind = "ordinary", quake = [0, 0] }"#,
        r#"back_preparation = { kind = "shaft_slide", view = [0, 0], quake = [0, 0] }"#,
    ] {
        let cut = format!("destination_form = \"Tiled\"\n{offer}");
        assert_ne!(toml::from_str::<Cut>(&cut).err(), None, "{offer}");
    }
}

#[test]
fn every_vector_holds() {
    let text = vector_file::read("world-background-picture").unwrap();
    for vector in vector_file::spec::cut_vectors(&text).unwrap() {
        let start: Start = vector.start;
        let id = &vector.id;
        let _ = vector
            .cuts
            .iter()
            .enumerate()
            .fold(starting(&start), |picture, (number, cut)| {
                run_cut(id, number, picture, cut)
            });
    }
}
