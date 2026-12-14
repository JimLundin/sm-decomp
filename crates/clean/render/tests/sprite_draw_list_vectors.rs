#![cfg(test)]

use std::collections::BTreeMap;

use render::budget::{Pieces, Placement, Rules, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrame,
    SpriteFrameOrder, SpriteLayer, SpritePicture, SpritePiece, SpritePriority, SpriteRank,
    SpriteRequestIndex, SpriteSize, SpriteUnshown, SpriteWindow, frame,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde::de::value::{Error, StrDeserializer};
use types::{Flip, Pair};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawListFile {
    #[serde(rename = "vector")]
    frames: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    order: SpriteFrameOrder,
    figures: BTreeMap<String, Vec<PieceRow>>,
    requests: Vec<RequestRow>,
    sprites: Vec<SpriteRow>,
    dropped: Option<Vec<usize>>,
    unshown: Option<Vec<UnshownRow>>,
    refused: Option<Vec<usize>>,
    hidden: HiddenRow,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PieceRow {
    count: Option<usize>,
    x: i16,
    y: i8,
    picture: SpritePicture,
    size: Option<SpriteSize>,
    row: Option<SpriteColourRow>,
    priority: Option<SpritePriority>,
    flip: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestRow {
    layer: SpriteLayer,
    rank: Option<SpriteRank>,
    figure: String,
    place: Pair<i16>,
    colours: Option<SpriteColours>,
    base: Option<SpritePicture>,
    placing: String,
    clip: SpriteClip,
    window: Option<SpriteWindow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpriteRow {
    request: usize,
    at: Option<u16>,
    beyond: Option<u16>,
    count: Option<u16>,
    column: u16,
    row: u8,
    picture: SpritePicture,
    colours: Option<SpriteColourRow>,
    size: Option<SpriteSize>,
    priority: Option<SpritePriority>,
    flip: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnshownRow {
    request: usize,
    count: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HiddenRow {
    from: Option<u16>,
    to: Option<u16>,
}

type Shown = (
    usize,
    (Option<u16>, Option<u16>),
    u16,
    u8,
    SpritePicture,
    SpriteColourRow,
    SpriteSize,
    SpritePriority,
    Flip,
);

fn vectors() -> Vec<Vector> {
    let text = vector_file::read("sprite-draw-list").unwrap();
    toml::from_str::<DrawListFile>(&text).unwrap().frames
}

fn named<T: DeserializeOwned>(word: &str) -> T {
    let mut letters = word.chars();
    let first = letters.next().expect("a name has letters");
    let name: String = first.to_uppercase().chain(letters).collect();
    T::deserialize(StrDeserializer::<Error>::new(&name)).unwrap()
}

fn flip(word: Option<&String>) -> Flip {
    let Some(word) = word else {
        return Flip::None;
    };
    named(word)
}

fn given_or<T>(given: Option<T>, otherwise: T) -> T {
    let Some(value) = given else {
        return otherwise;
    };
    value
}

fn figure(rows: &[PieceRow]) -> SpriteFigure {
    let pieces = rows
        .iter()
        .flat_map(|row| {
            let piece = SpritePiece {
                offset: PieceOffset::new(row.x, row.y).expect("an x offset of -256 to 255"),
                size: given_or(row.size, SpriteSize::Small),
                picture: row.picture,
                colour_row: given_or(row.row, SpriteColourRow::FIRST),
                priority: given_or(row.priority, SpritePriority::BEHIND_ALL),
                flip: flip(row.flip.as_ref()),
            };
            std::iter::repeat_n(piece, given_or(row.count, 1))
        })
        .collect();
    SpriteFigure::new(pieces).unwrap()
}

fn request<'figure>(
    row: &RequestRow,
    figures: &'figure BTreeMap<String, SpriteFigure>,
) -> SpriteDrawRequest<'figure> {
    SpriteDrawRequest {
        layer: row.layer,
        rank: given_or(row.rank, SpriteRank::of::<0>()),
        figure: &figures[&row.figure],
        place: row.place,
        colours: given_or(row.colours, SpriteColours::Own),
        art_base: given_or(row.base, SpritePicture::FIRST),
        placing: named(&row.placing),
        clip: row.clip,
        window: row.window,
    }
}

fn expected_sprites(rows: &[SpriteRow]) -> Vec<Shown> {
    let slots = TableSize::REFERENCE.slots();
    rows.iter()
        .flat_map(|row| {
            (0..given_or(row.count, 1)).map(move |ahead| {
                let placement = match (row.at, row.beyond) {
                    (Some(at), None) => (Some(at.strict_add(ahead).strict_rem(slots)), None),
                    (None, Some(beyond)) => (None, Some(beyond.strict_add(ahead))),
                    _ => panic!("a sprite is `at` a slot or `beyond` the end"),
                };
                (
                    row.request,
                    placement,
                    row.column,
                    row.row,
                    row.picture,
                    given_or(row.colours, SpriteColourRow::FIRST),
                    given_or(row.size, SpriteSize::Small),
                    given_or(row.priority, SpritePriority::BEHIND_ALL),
                    flip(row.flip.as_ref()),
                )
            })
        })
        .collect()
}

fn actual_sprites(frame: &SpriteFrame) -> Vec<Shown> {
    frame
        .pieces
        .iter()
        .map(|piece| {
            let placement = match piece.placement {
                Placement::Slot(slot) => (Some(slot.get()), None),
                Placement::Beyond(setting) => (None, Some(setting.get())),
            };
            (
                piece.request.0,
                placement,
                piece.column,
                piece.row,
                piece.picture,
                piece.colour_row,
                piece.size,
                piece.priority,
                piece.flip,
            )
        })
        .collect()
}

fn indices(rows: Option<&Vec<usize>>) -> Vec<SpriteRequestIndex> {
    rows.into_iter()
        .flatten()
        .copied()
        .map(SpriteRequestIndex)
        .collect()
}

fn differences(vector: &Vector, frame: &SpriteFrame) -> Vec<String> {
    let mut found = Vec::new();
    let expected = expected_sprites(&vector.sprites);
    let actual = actual_sprites(frame);
    if expected != actual {
        found.push(format!("sprites: expected {expected:?}, got {actual:?}"));
    }
    let dropped = indices(vector.dropped.as_ref());
    if dropped != frame.dropped {
        found.push(format!(
            "dropped: expected {dropped:?}, got {:?}",
            frame.dropped
        ));
    }
    let refused = indices(vector.refused.as_ref());
    if refused != frame.refused {
        found.push(format!(
            "refused: expected {refused:?}, got {:?}",
            frame.refused
        ));
    }
    let unshown: Vec<SpriteUnshown> = vector
        .unshown
        .iter()
        .flatten()
        .map(|row| SpriteUnshown {
            request: SpriteRequestIndex(row.request),
            count: Pieces(row.count),
        })
        .collect();
    if unshown != frame.unshown {
        found.push(format!(
            "unshown: expected {unshown:?}, got {:?}",
            frame.unshown
        ));
    }
    let hidden = match (vector.hidden.from, vector.hidden.to) {
        (Some(from), Some(to)) => Some((from, to)),
        _ => None,
    };
    let got = frame
        .hidden
        .map(|slots| (slots.first.get(), slots.last.get()));
    if hidden != got {
        found.push(format!("hidden: expected {hidden:?}, got {got:?}"));
    }
    found
}

fn run(vector: &Vector) -> Vec<String> {
    let figures: BTreeMap<String, SpriteFigure> = vector
        .figures
        .iter()
        .map(|(name, rows)| (name.clone(), figure(rows)))
        .collect();
    let requests: Vec<SpriteDrawRequest<'_>> = vector
        .requests
        .iter()
        .map(|row| request(row, &figures))
        .collect();
    differences(vector, &frame(Rules::REFERENCE, &vector.order, &requests))
}

#[test]
fn every_vector_passes() {
    let frames = vectors();
    assert!(!frames.is_empty());
    let mut report = String::new();
    for vector in &frames {
        for difference in run(vector) {
            report.push_str(&vector.id);
            report.push_str(": ");
            report.push_str(&difference);
            report.push('\n');
        }
    }
    assert!(report.is_empty(), "{report}");
}

#[test]
fn an_order_naming_a_layer_twice_cannot_be_built() {
    assert!(SpriteFrameOrder::new(vec![SpriteLayer::Samus, SpriteLayer::Samus]).is_none());
    let samus_first = vec![SpriteLayer::Samus, SpriteLayer::SceneObjects];
    assert_eq!(
        SpriteFrameOrder::new(samus_first.clone()).map(|order| order.layers().to_vec()),
        Some(samus_first)
    );
    assert_eq!(
        SpriteFrameOrder::ANY_OTHER_SCREEN.layers(),
        [SpriteLayer::SceneObjects]
    );
}
