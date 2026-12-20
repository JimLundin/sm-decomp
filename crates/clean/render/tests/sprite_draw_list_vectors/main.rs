#![cfg(test)]

mod append;
mod content;

use std::collections::BTreeMap;

use render::budget::{Pieces, Placement, Placing, Rules, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteArtBase, SpriteClip, SpriteColourRow, SpriteColours, SpriteDecodedPlace,
    SpriteDrawRequest, SpriteFigure, SpriteFrame, SpriteFrameOrder, SpriteLayer, SpriteLook,
    SpritePicture, SpritePiece, SpritePlacedPiece, SpritePriority, SpriteRank,
    SpriteRequestOutcome, SpriteSize, SpriteWindow, frame,
};
use serde::Deserialize;
use serde::de::value::{Error, StrDeserializer};
use serde::de::{DeserializeOwned, IgnoredAny};
use types::{Flip, Pair};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawListFile {
    #[serde(rename = "vector")]
    frames: Vec<FrameVector>,
    append: Vec<append::AppendVector>,
    contribution: Vec<append::ContributionVector>,
    admission: Vec<content::AdmissionVector>,
    cleanup_fixture: Vec<content::CleanupVector>,
    figure_content: Vec<content::FigureVector>,
    #[serde(rename = "publication")]
    _publication: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameVector {
    id: String,
    slots: Option<u16>,
    order: SpriteFrameOrder,
    figures: FigureRows,
    requests: Vec<RequestRow>,
    sprites: Vec<WriteRow>,
    #[serde(default)]
    missing_layers: Vec<usize>,
    #[serde(default)]
    dropped: Vec<usize>,
    #[serde(default)]
    unshown: Vec<UnshownRow>,
    #[serde(default)]
    refused: Vec<usize>,
    expected_outcomes: Option<Vec<OutcomeRow>>,
    plan_refusal: Option<String>,
    hidden: HiddenRow,
    survivors: Option<Vec<SurvivorRow>>,
    surviving_points: Option<Vec<(u16, usize, usize)>>,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
}

type FigureRows = BTreeMap<String, Vec<PieceRow>>;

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
    base: Option<SpriteArtBase>,
    placing: String,
    clip: ClipRow,
    window: Option<SpriteWindow>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ClipRow {
    Clip(SpriteClip),
    LegacySink(LegacySink),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacySink {
    sinks: SinkChoice,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SinkChoice {
    column_carry: FixtureCheck,
}

impl ClipRow {
    const fn clip(&self) -> SpriteClip {
        match self {
            Self::Clip(clip) => *clip,
            Self::LegacySink(LegacySink {
                sinks:
                    SinkChoice {
                        column_carry: FixtureCheck::Yes,
                    },
            }) => SpriteClip::SinksWithColumnCarry,
            Self::LegacySink(LegacySink {
                sinks:
                    SinkChoice {
                        column_carry: FixtureCheck::No,
                    },
            }) => SpriteClip::Sinks,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
enum FixtureCheck {
    No,
    Yes,
}

types::stored_choice!(FixtureCheck, false => No, true => Yes);

#[derive(Deserialize)]
#[serde(untagged)]
enum DecodedRow {
    Point(Pair<i16>),
    Word(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteRow {
    request: usize,
    piece: Option<usize>,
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
    mode: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnshownRow {
    request: usize,
    count: u16,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct HiddenRow {
    from: Option<u16>,
    to: Option<u16>,
}

impl HiddenRow {
    fn range(self, table: TableSize) -> Result<Option<(u16, u16)>, &'static str> {
        match (self.from, self.to) {
            (None, None) => Ok(None),
            (Some(from), Some(to)) if from <= to && to < table.slots() => Ok(Some((from, to))),
            _ => Err("cleanup needs two ordered endpoints inside the table"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurvivorRow {
    from: u16,
    to: u16,
    request: usize,
    picture: SpritePicture,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OutcomeRow {
    Counts(u16, u16, u16, u16),
    Status(SpriteRequestOutcome),
}

impl OutcomeRow {
    const fn outcome(&self) -> SpriteRequestOutcome {
        match self {
            Self::Counts(clipped, written, capped, refused) => {
                counts(*clipped, *written, *capped, *refused)
            }
            Self::Status(status) => *status,
        }
    }
}

const fn counts(clipped: u16, written: u16, capped: u16, refused: u16) -> SpriteRequestOutcome {
    SpriteRequestOutcome::Admitted {
        clipped: Pieces(clipped),
        written: Pieces(written),
        capped: Pieces(capped),
        refused: Pieces(refused),
    }
}

fn fixtures() -> DrawListFile {
    let text = vector_file::read("sprite-draw-list").unwrap();
    toml::from_str(&text).unwrap()
}

fn rules(slots: Option<u16>) -> Rules {
    let Some(slots) = slots else {
        return Rules::REFERENCE;
    };
    Rules {
        slots: TableSize::new(slots).unwrap(),
    }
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

fn piece_rows(rows: &[PieceRow]) -> Vec<SpritePiece> {
    rows.iter()
        .flat_map(|row| {
            let piece = SpritePiece {
                offset: PieceOffset::new(row.x, row.y).expect("an x offset of -256 to 255"),
                look: SpriteLook {
                    size: row.size.unwrap_or(SpriteSize::Small),
                    picture: row.picture,
                    colour_row: row.row.unwrap_or(SpriteColourRow::FIRST),
                    priority: row.priority.unwrap_or(SpritePriority::BEHIND_ALL),
                    flip: flip(row.flip.as_ref()),
                },
            };
            std::iter::repeat_n(piece, row.count.unwrap_or(1))
        })
        .collect()
}

fn figures(rows: &FigureRows) -> BTreeMap<String, SpriteFigure> {
    rows.iter()
        .map(|(key, rows)| {
            (
                key.clone(),
                SpriteFigure::new(piece_rows(rows), Vec::new()).unwrap(),
            )
        })
        .collect()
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
        art_base: row.base.unwrap_or(SpriteArtBase::ZERO),
        placing: named(&row.placing),
        clip: row.clip.clip(),
        window: row.window,
    }
}

impl WriteRow {
    fn look(&self) -> SpriteLook {
        SpriteLook {
            size: self.size.unwrap_or(SpriteSize::Small),
            picture: self.picture,
            colour_row: self.colours.unwrap_or(SpriteColourRow::FIRST),
            priority: self.priority.unwrap_or(SpritePriority::BEHIND_ALL),
            flip: flip(self.flip.as_ref()),
        }
    }

    fn decoded(&self) -> Option<SpriteDecodedPlace> {
        self.decoded.as_ref().map(|row| match row {
            DecodedRow::Point(point) => SpriteDecodedPlace::Point(*point),
            DecodedRow::Word(word) => match word.as_str() {
                "parked" => SpriteDecodedPlace::Parked,
                "sunk" => SpriteDecodedPlace::Sunk {
                    column: self.column,
                },
                _ => panic!("unknown decoded place {word}"),
            },
        })
    }

    fn mode(&self, fallback: Placing) -> Placing {
        let Some(word) = &self.mode else {
            return fallback;
        };
        named(word)
    }

    fn destination(&self, ahead: u16, table: TableSize) -> (Option<u16>, Option<u16>) {
        match (self.at, self.beyond) {
            (Some(at), None) => (Some(at.strict_add(ahead).strict_rem(table.slots())), None),
            (None, Some(beyond)) => (None, Some(beyond.strict_add(ahead))),
            _ => panic!("a write is either at a slot or beyond the end"),
        }
    }
}

fn destination(piece: &SpritePlacedPiece) -> (Option<u16>, Option<u16>) {
    match piece.placement {
        Placement::Slot(slot) => (Some(slot.get()), None),
        Placement::Beyond(setting) => (None, Some(setting.get())),
    }
}

fn check_writes(
    rows: &[WriteRow],
    writes: &[SpritePlacedPiece],
    table: TableSize,
    mode: impl Fn(usize) -> Placing,
) {
    let expanded: Vec<_> = rows
        .iter()
        .flat_map(|row| (0..row.count.unwrap_or(1)).map(move |ahead| (row, ahead)))
        .collect();
    assert_eq!(expanded.len(), writes.len(), "number of writes");
    for ((row, ahead), write) in expanded.into_iter().zip(writes) {
        assert_eq!(write.request.0, row.request, "request index for {write:?}");
        if let Some(piece) = row.piece {
            assert_eq!(
                write.piece.0,
                piece.strict_add(usize::from(ahead)),
                "piece index for {write:?}"
            );
        }
        assert_eq!(
            destination(write),
            row.destination(ahead, table),
            "destination for {write:?}"
        );
        assert_eq!(
            write.decoded.encoded_position(),
            (row.column, row.row),
            "encoded position for {write:?}"
        );
        if let Some(decoded) = row.decoded() {
            assert_eq!(write.decoded, decoded, "decoded place for {write:?}");
        }
        assert_eq!(
            write.mode,
            row.mode(mode(row.request)),
            "placing for {write:?}"
        );
        assert_eq!(write.look, row.look(), "look for {write:?}");
    }
}

fn ordinary_slot(write: &SpritePlacedPiece) -> u16 {
    let Placement::Slot(slot) = write.placement else {
        panic!("a surviving point has an ordinary slot");
    };
    slot.get()
}

fn check_survivors(vector: &FrameVector, frame: &SpriteFrame) {
    if let Some(rows) = &vector.survivors {
        let expected: Vec<_> = rows
            .iter()
            .flat_map(|row| (row.from..=row.to).map(|slot| (slot, row.request, row.picture)))
            .collect();
        let got: Vec<_> = frame
            .ordinary_points()
            .map(|write| (ordinary_slot(write), write.request.0, write.look.picture))
            .collect();
        assert_eq!(got, expected, "ordinary writes");
    }
    if let Some(expected) = &vector.surviving_points {
        let got: Vec<_> = frame
            .ordinary_points()
            .map(|write| (ordinary_slot(write), write.request.0, write.piece.0))
            .collect();
        assert_eq!(&got, expected, "ordinary write source");
    }
}

fn outcome_for(
    vector: &FrameVector,
    ordinal: usize,
    request: &SpriteDrawRequest<'_>,
) -> SpriteRequestOutcome {
    if vector.missing_layers.contains(&ordinal) {
        return SpriteRequestOutcome::MissingLayer;
    }
    if vector.dropped.contains(&ordinal) {
        return SpriteRequestOutcome::OutsideWindow;
    }
    let written: u16 = vector
        .sprites
        .iter()
        .filter(|row| row.request == ordinal)
        .map(|row| row.count.unwrap_or(1))
        .sum();
    let capped: u16 = vector
        .unshown
        .iter()
        .filter(|row| row.request == ordinal)
        .map(|row| row.count)
        .sum();
    let refused_draws = vector
        .refused
        .iter()
        .filter(|&&index| index == ordinal)
        .count();
    let authored = u16::try_from(request.figure.pieces().len()).unwrap();
    let refused = match request.placing {
        Placing::Lone | Placing::Capped => u16::try_from(refused_draws).unwrap(),
        Placing::Wrapping if refused_draws != 0 => authored,
        Placing::Wrapping => 0,
    };
    counts(
        authored
            .strict_sub(written)
            .strict_sub(capped)
            .strict_sub(refused),
        written,
        capped,
        refused,
    )
}

fn expected_outcomes(
    vector: &FrameVector,
    requests: &[SpriteDrawRequest<'_>],
) -> Vec<SpriteRequestOutcome> {
    let Some(rows) = &vector.expected_outcomes else {
        return requests
            .iter()
            .enumerate()
            .map(|(index, request)| outcome_for(vector, index, request))
            .collect();
    };
    rows.iter().map(OutcomeRow::outcome).collect()
}

fn check_frame(vector: &FrameVector) {
    let rules = rules(vector.slots);
    let figures = figures(&vector.figures);
    let requests: Vec<_> = vector
        .requests
        .iter()
        .map(|row| request(row, &figures))
        .collect();
    let frame = frame(rules, &vector.order, &requests);
    check_writes(&vector.sprites, &frame.writes, rules.slots, |index| {
        requests[index].placing
    });
    let expected = expected_outcomes(vector, &requests);
    assert_eq!(frame.outcomes, expected, "{}: request outcomes", vector.id);
    let refused = match vector.plan_refusal.as_deref() {
        None => !vector.refused.is_empty(),
        Some("PastTheReach") => true,
        Some(word) => panic!("unknown refusal {word}"),
    };
    assert_eq!(frame.refusal().is_some(), refused, "budget refusal");
    let hidden = frame
        .hidden
        .map(|slots| (slots.first.get(), slots.last.get()));
    assert_eq!(hidden, vector.hidden.range(rules.slots).unwrap(), "cleanup");
    check_survivors(vector, &frame);
}

#[test]
fn every_frame_vector_passes() {
    let frames = fixtures().frames;
    assert!(!frames.is_empty());
    for vector in &frames {
        check_frame(vector);
    }
}

#[test]
fn an_order_naming_a_layer_twice_cannot_be_built() {
    assert!(SpriteFrameOrder::new(vec![SpriteLayer::Samus, SpriteLayer::Samus]).is_none());
    assert!(
        toml::from_str::<BTreeMap<String, SpriteFrameOrder>>(r#"order = ["samus", "samus"]"#)
            .is_err()
    );
    let samus_first = Vec::from([SpriteLayer::Samus, SpriteLayer::SceneObjects]);
    assert_eq!(
        SpriteFrameOrder::new(samus_first.clone()).map(|order| order.layers().to_vec()),
        Some(samus_first)
    );
    assert_eq!(
        SpriteFrameOrder::only(SpriteLayer::Samus).layers(),
        [SpriteLayer::Samus]
    );
}
