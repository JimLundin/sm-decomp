#![cfg(test)]

use std::collections::BTreeMap;

use render::budget::{Pieces, Placement, Placing, Rules, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteClip, SpriteColourRow, SpriteColours, SpriteDecodedPlace, SpriteDrawRequest,
    SpriteFigure, SpriteFrame, SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture,
    SpritePiece, SpritePriority, SpriteRank, SpriteRequestIndex, SpriteSize, SpriteSpan,
    SpriteUnshown, SpriteWindow, frame,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde::de::value::{Error, StrDeserializer};
use types::{Flip, Pair};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawListFile {
    #[serde(rename = "append")]
    _owner_appends: serde::de::IgnoredAny,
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
    missing_layers: Option<Vec<usize>>,
    dropped: Option<Vec<usize>>,
    unshown: Option<Vec<UnshownRow>>,
    refused: Option<Vec<usize>>,
    hidden: HiddenRow,
    survivors: Option<Vec<SurvivorRow>>,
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
#[serde(untagged)]
enum DecodedRow {
    Point(Pair<i16>),
    Word(String),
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
    decoded: Option<DecodedRow>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurvivorRow {
    from: u16,
    to: u16,
    request: usize,
    picture: SpritePicture,
}

type Destination = (Option<u16>, Option<u16>);
type Shown = (usize, Destination, u16, u8, Placing, SpriteLook);
type Survivor = (u16, usize, SpritePicture);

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

fn decoded(row: &DecodedRow) -> SpriteDecodedPlace {
    match row {
        DecodedRow::Point(point) => SpriteDecodedPlace::Point(*point),
        DecodedRow::Word(word) => {
            SpriteDecodedPlace::deserialize(StrDeserializer::<Error>::new(word)).unwrap()
        }
    }
}

fn figure(rows: &[PieceRow]) -> SpriteFigure {
    let pieces = rows
        .iter()
        .flat_map(|row| {
            let piece = SpritePiece {
                offset: PieceOffset::new(row.x, row.y).expect("an x offset of -256 to 255"),
                size: row.size.unwrap_or(SpriteSize::Small),
                picture: row.picture,
                colour_row: row.row.unwrap_or(SpriteColourRow::FIRST),
                priority: row.priority.unwrap_or(SpritePriority::BEHIND_ALL),
                flip: flip(row.flip.as_ref()),
            };
            std::iter::repeat_n(piece, row.count.unwrap_or(1))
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
        rank: row.rank.unwrap_or(SpriteRank::of::<0>()),
        figure: &figures[&row.figure],
        place: row.place,
        colours: row.colours.unwrap_or(SpriteColours::Own),
        art_base: row.base.unwrap_or(SpritePicture::FIRST),
        placing: named(&row.placing),
        clip: row.clip,
        window: row.window,
    }
}

fn expected_sprites(
    rows: &[SpriteRow],
    requests: &[RequestRow],
) -> Vec<(Shown, Option<SpriteDecodedPlace>)> {
    let slots = TableSize::REFERENCE.slots();
    rows.iter()
        .flat_map(|row| {
            (0..row.count.unwrap_or(1)).map(move |ahead| {
                let placement = match (row.at, row.beyond) {
                    (Some(at), None) => (Some(at.strict_add(ahead).strict_rem(slots)), None),
                    (None, Some(beyond)) => (None, Some(beyond.strict_add(ahead))),
                    _ => panic!("a sprite is `at` a slot or `beyond` the end"),
                };
                let look = SpriteLook {
                    size: row.size.unwrap_or(SpriteSize::Small),
                    picture: row.picture,
                    colour_row: row.colours.unwrap_or(SpriteColourRow::FIRST),
                    priority: row.priority.unwrap_or(SpritePriority::BEHIND_ALL),
                    flip: flip(row.flip.as_ref()),
                };
                let mode = named(&requests[row.request].placing);
                let shown = (row.request, placement, row.column, row.row, mode, look);
                (shown, row.decoded.as_ref().map(decoded))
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
                piece.mode,
                piece.look,
            )
        })
        .collect()
}

fn decoded_differences(
    expected: &[(Shown, Option<SpriteDecodedPlace>)],
    frame: &SpriteFrame,
) -> Vec<String> {
    expected
        .iter()
        .zip(&frame.pieces)
        .enumerate()
        .filter_map(|(write, ((_, wanted), piece))| {
            let wanted = (*wanted)?;
            if wanted == piece.decoded {
                None
            } else {
                Some(format!(
                    "decoded write {write}: expected {wanted:?}, got {:?}",
                    piece.decoded
                ))
            }
        })
        .collect()
}

fn expected_survivors(rows: &[SurvivorRow]) -> Vec<Survivor> {
    rows.iter()
        .flat_map(|row| (row.from..=row.to).map(|slot| (slot, row.request, row.picture)))
        .collect()
}

fn hidden_slot(frame: &SpriteFrame, slot: u16) -> bool {
    matches!(
        frame.hidden,
        Some(hidden) if (hidden.first.get()..=hidden.last.get()).contains(&slot)
    )
}

fn actual_survivors(frame: &SpriteFrame) -> Vec<Survivor> {
    let mut last_writes = BTreeMap::new();
    for piece in &frame.pieces {
        if let Placement::Slot(slot) = piece.placement {
            last_writes.insert(slot.get(), (piece.request.0, piece.look.picture));
        }
    }
    last_writes
        .into_iter()
        .filter(|&(slot, _)| !hidden_slot(frame, slot))
        .map(|(slot, (request, picture))| (slot, request, picture))
        .collect()
}

fn indices(rows: Option<&Vec<usize>>) -> Vec<SpriteRequestIndex> {
    rows.into_iter()
        .flatten()
        .copied()
        .map(SpriteRequestIndex)
        .collect()
}

fn list_difference(
    name: &str,
    expected: Option<&Vec<usize>>,
    got: &[SpriteRequestIndex],
) -> Option<String> {
    let expected = indices(expected);
    if expected == got {
        None
    } else {
        Some(format!("{name}: expected {expected:?}, got {got:?}"))
    }
}

fn differences(vector: &Vector, frame: &SpriteFrame) -> Vec<String> {
    let mut found = Vec::new();
    let expected = expected_sprites(&vector.sprites, &vector.requests);
    let shown: Vec<Shown> = expected.iter().map(|(shown, _)| *shown).collect();
    let actual = actual_sprites(frame);
    if shown != actual {
        found.push(format!("sprites: expected {shown:?}, got {actual:?}"));
    }
    found.extend(decoded_differences(&expected, frame));
    found.extend(list_difference(
        "missing layers",
        vector.missing_layers.as_ref(),
        &frame.missing_layers,
    ));
    found.extend(list_difference(
        "dropped",
        vector.dropped.as_ref(),
        &frame.dropped,
    ));
    found.extend(list_difference(
        "refused",
        vector.refused.as_ref(),
        &frame.refused,
    ));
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
    let hidden = vector.hidden.from.zip(vector.hidden.to);
    let got = frame
        .hidden
        .map(|slots| (slots.first.get(), slots.last.get()));
    if hidden != got {
        found.push(format!("hidden: expected {hidden:?}, got {got:?}"));
    }
    if let Some(rows) = &vector.survivors {
        let expected = expected_survivors(rows);
        let got = actual_survivors(frame);
        if expected != got {
            found.push(format!("survivors: expected {expected:?}, got {got:?}"));
        }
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
    let samus_first = Vec::from([SpriteLayer::Samus, SpriteLayer::SceneObjects]);
    assert_eq!(
        SpriteFrameOrder::new(samus_first.clone()).map(|order| order.layers().to_vec()),
        Some(samus_first)
    );
    assert_eq!(
        SpriteFrameOrder::ANY_OTHER_SCREEN.layers(),
        [SpriteLayer::SceneObjects]
    );
}

#[test]
fn a_span_cannot_be_built_inverted() {
    assert_eq!(SpriteSpan::new(3, 2), None);
    assert_eq!(SpriteSpan::new(2, 2), Some(SpriteSpan { from: 2, to: 2 }));
    assert_eq!(
        SpriteSpan::new(-128, 382),
        Some(SpriteSpan {
            from: -128,
            to: 382
        })
    );
}

#[test]
fn a_figure_piece_reads_as_its_look() {
    let piece = SpritePiece {
        offset: PieceOffset::new(-4, 2).unwrap(),
        size: SpriteSize::Large,
        picture: SpritePicture::new(7).unwrap(),
        colour_row: SpriteColourRow::new(6).unwrap(),
        priority: SpritePriority::new(3).unwrap(),
        flip: Flip::Both,
    };
    assert_eq!(
        piece.look(),
        SpriteLook {
            size: SpriteSize::Large,
            picture: SpritePicture::new(7).unwrap(),
            colour_row: SpriteColourRow::new(6).unwrap(),
            priority: SpritePriority::new(3).unwrap(),
            flip: Flip::Both,
        }
    );
}
