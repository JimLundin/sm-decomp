use std::collections::BTreeMap;

use render::SpriteSet;
use render::budget::{Placing, Rules};
use render::sprite::{
    PlanePosition, SpriteArtBase, SpriteClip, SpriteColours, SpriteDrawRequest, SpriteFigure,
    SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePiece, SpritePlacedPiece,
    SpritePriority, SpriteRank, SpriteRequestOutcome, SpriteSize, SpriteSpan, SpriteWindow, frame,
};
use serde::de::DeserializeOwned;
use serde::de::value::{Error, SeqDeserializer};
use serde::{Deserialize, Serialize};
use types::{ContactBoxOffsets, Pair};

use super::{FixtureCheck, HiddenRow, PieceRow, counts, fixtures, flip, named, piece_rows, rules};

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum AdmissionVector {
    Spans(SpanVector),
    Defaults(DefaultVector),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SpanVector {
    id: String,
    pub(crate) entries: Vec<String>,
    spans: Vec<SpanRow>,
    windows: Vec<WindowRow>,
    clips: Vec<ClipRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpanRow {
    bounds: SpanInput,
    accepted: FixtureCheck,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WindowRow {
    window: WindowInput,
    origin: Pair<i16>,
    admitted: Option<FixtureCheck>,
    accepted: Option<FixtureCheck>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipRow {
    clip: LeavesOutInput,
    accepted: FixtureCheck,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SpanInput {
    from: Option<i64>,
    to: Option<i64>,
}

impl SpanInput {
    fn span(&self) -> Option<SpriteSpan> {
        SpriteSpan::new(
            i16::try_from(self.from?).ok()?,
            i16::try_from(self.to?).ok()?,
        )
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WindowInput {
    rows: SpanInput,
    columns: Option<SpanInput>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LeavesOutInput {
    leaves_out: SpanInput,
}

#[derive(Deserialize, Serialize)]
struct Envelope<T> {
    value: T,
}

fn decode<T: DeserializeOwned, I: Serialize>(input: &I) -> Result<T, toml::de::Error> {
    let text = toml::to_string(&Envelope { value: input }).unwrap();
    toml::from_str::<Envelope<T>>(&text).map(|row| row.value)
}

impl SpanVector {
    fn check(&self) {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        for row in &self.spans {
            let built = row.bounds.span();
            let decoded = decode::<SpriteSpan, _>(&row.bounds).ok();
            assert_eq!(built, decoded, "{}: {:?}", self.id, row.bounds);
            assert_eq!(
                decoded.is_some(),
                row.accepted == FixtureCheck::Yes,
                "{}: {:?}",
                self.id,
                row.bounds
            );
        }
        for row in &self.windows {
            row.check(&self.id);
        }
        for row in &self.clips {
            let decoded = decode::<SpriteClip, _>(&row.clip);
            assert_eq!(
                decoded.is_ok(),
                row.accepted == FixtureCheck::Yes,
                "{}: {:?}",
                self.id,
                row.clip
            );
            assert_eq!(
                decoded.ok(),
                row.clip.leaves_out.span().map(SpriteClip::LeavesOut)
            );
        }
    }
}

impl WindowRow {
    fn check(&self, id: &str) {
        let decoded = decode::<SpriteWindow, _>(&self.window);
        assert_eq!(
            decoded.is_ok(),
            self.accepted.unwrap_or(FixtureCheck::Yes) == FixtureCheck::Yes,
            "{id}: {:?}",
            self.window
        );
        if let Ok(window) = decoded {
            self.check_window(window, id);
        }
    }

    fn check_window(&self, window: SpriteWindow, id: &str) {
        let layer = SpriteLayer::SceneObjects;
        let request = SpriteDrawRequest {
            window: Some(window),
            ..SpriteDrawRequest::unclipped(layer, SpriteFigure::EMPTY, self.origin, Placing::Capped)
        };
        let plan = frame(
            Rules::REFERENCE,
            &super::vector_sets(),
            &SpriteFrameOrder::only(layer),
            &[request],
        )
        .unwrap();
        let expected = if self.admitted.unwrap() == FixtureCheck::Yes {
            counts(0, 0, 0, 0)
        } else {
            SpriteRequestOutcome::OutsideWindow
        };
        assert_eq!(plan.outcomes, [expected], "{id}: {:?}", self.window);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DefaultVector {
    id: String,
    pub(crate) entries: Vec<String>,
    input: DefaultInput,
    expected: DefaultExpected,
    write: DefaultWrite,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DefaultInput {
    layer: SpriteLayer,
    place: Pair<i16>,
    placing: String,
    piece: PieceRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DefaultExpected {
    rank: SpriteRank,
    base: SpriteArtBase,
    colours: SpriteColours,
    clip: SpriteClip,
    window: String,
    placing: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DefaultWrite {
    at: u16,
    column: u16,
    row: u8,
    picture: SpritePicture,
    colours: SpriteSet,
    priority: SpritePriority,
    flip: String,
}

impl DefaultVector {
    fn check(&self) {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        let layer = self.input.layer;
        let figure = SpriteFigure::new(
            piece_rows(core::slice::from_ref(&self.input.piece)),
            Vec::new(),
        )
        .unwrap();
        let request = SpriteDrawRequest::unclipped(
            layer,
            figure,
            self.input.place,
            named(&self.input.placing),
        );
        assert_eq!(request.rank, self.expected.rank, "{}", self.id);
        assert_eq!(request.art_base, self.expected.base, "{}", self.id);
        assert_eq!(request.colours, self.expected.colours, "{}", self.id);
        assert_eq!(request.clip, self.expected.clip, "{}", self.id);
        assert_eq!(
            request.placing,
            named(&self.expected.placing),
            "{}",
            self.id
        );
        assert_eq!(self.expected.window, "none", "{}", self.id);
        assert_eq!(request.window, None, "{}", self.id);
        let plan = frame(
            Rules::REFERENCE,
            &super::vector_sets(),
            &SpriteFrameOrder::only(layer),
            &[request],
        )
        .unwrap();
        assert_eq!(plan.writes.len(), 1, "{}: expected one write", self.id);
        let [write] = plan.writes.as_array::<1>().expect("expected one write");
        self.check_write(write);
    }

    fn check_write(&self, write: &SpritePlacedPiece) {
        assert_eq!(
            super::Destination::observed(write.placement),
            super::Destination::Slot(self.write.at),
            "{}",
            self.id
        );
        assert_eq!(
            write.decoded.encoded_position(),
            plane(self.write.column, self.write.row),
            "{}",
            self.id
        );
        assert_eq!(
            write.look,
            SpriteLook {
                size: SpriteSize::Small,
                picture: self.write.picture,
                colour_row: self.write.colours,
                priority: self.write.priority,
                flip: flip(Some(&self.write.flip)),
            },
            "{}",
            self.id
        );
    }
}

#[test]
fn every_request_admission_vector_passes() {
    let rows = fixtures().admission;
    for row in &rows {
        match row {
            AdmissionVector::Spans(spans) => spans.check(),
            AdmissionVector::Defaults(defaults) => defaults.check(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CleanupVector {
    id: String,
    pub(crate) entries: Vec<String>,
    slots: u16,
    cases: Vec<CleanupRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CleanupRow {
    range: HiddenRow,
    accepted: FixtureCheck,
}

#[test]
fn every_cleanup_fixture_admission_vector_passes() {
    let rows = fixtures().cleanup_fixture;
    for vector in &rows {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        for row in &vector.cases {
            let bounds = row.range.range(rules(Some(vector.slots)).slots);
            assert_eq!(
                bounds.is_ok(),
                row.accepted == FixtureCheck::Yes,
                "{}",
                vector.id
            );
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum FigureVector {
    Content(FigureContent),
    Multipart(MultipartContent),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FigureContent {
    id: String,
    pub(crate) entries: Vec<String>,
    figures: Vec<FigureRow>,
    replacement: ReplacementRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FigureRow {
    key: String,
    pieces: Vec<PieceRow>,
    boxes: Vec<BoxRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoxRow {
    bounds: [i16; 4],
    accepted: FixtureCheck,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplacementRow {
    key: String,
    pieces: Vec<PieceRow>,
    expected_pictures: Vec<SpritePicture>,
    expected_boxes: Vec<[i16; 4]>,
}

#[derive(Serialize)]
struct FigureInput {
    pieces: Vec<SpritePiece>,
    contact_boxes: Vec<[i16; 4]>,
}

impl FigureRow {
    fn figure(&self, id: &str) -> SpriteFigure {
        let pieces = piece_rows(&self.pieces);
        let boxes = Vec::from_iter(self.boxes.iter().filter_map(|row| row.checked(&pieces, id)));
        let checked = SpriteFigure::new(pieces, boxes).unwrap();
        assert_eq!(
            decode::<SpriteFigure, _>(&checked).unwrap(),
            checked,
            "{id}: {}",
            self.key
        );
        checked
    }
}

impl BoxRow {
    fn checked(&self, pieces: &[SpritePiece], id: &str) -> Option<ContactBoxOffsets> {
        let [left, top, right, bottom] = self.bounds;
        let built = ContactBoxOffsets::new(left, top, right, bottom);
        let decoded = decode::<ContactBoxOffsets, _>(&self.bounds).ok();
        assert_eq!(built, decoded, "{id}: {:?}", self.bounds);
        assert_eq!(
            decoded.is_some(),
            self.accepted == FixtureCheck::Yes,
            "{id}: {:?}",
            self.bounds
        );
        let encoded = FigureInput {
            pieces: pieces.to_vec(),
            contact_boxes: Vec::from([self.bounds]),
        };
        let decoded_figure = decode::<SpriteFigure, _>(&encoded).ok();
        let expected =
            built.map(|offsets| SpriteFigure::new(pieces.to_vec(), Vec::from([offsets])).unwrap());
        assert_eq!(decoded_figure, expected, "{id}: nested {:?}", self.bounds);
        built
    }
}

impl FigureContent {
    fn check(&self) {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        let fixtures: BTreeMap<&String, SpriteFigure> = self
            .figures
            .iter()
            .map(|row| (&row.key, row.figure(&self.id)))
            .collect();
        let art = &self.replacement;
        let figure = &fixtures
            .get(&art.key)
            .unwrap()
            .clone()
            .with_pieces(piece_rows(&art.pieces))
            .unwrap();
        let pictures: Vec<SpritePicture> = figure
            .pieces()
            .iter()
            .map(|piece| piece.look.picture)
            .collect();
        let boxes = contact_boxes(figure);
        assert_eq!(pictures, art.expected_pictures, "{}", self.id);
        assert_eq!(boxes, art.expected_boxes, "{}", self.id);
        self.check_outside_window(figure);
        let bounds = contact_boxes(figure);
        assert_eq!(bounds, art.expected_boxes, "{}", self.id);
    }

    fn check_outside_window(&self, figure: &SpriteFigure) {
        let contained = SpriteSpan::new(0, 0).unwrap();
        let layer = SpriteLayer::SceneObjects;
        let request = SpriteDrawRequest {
            window: Some(SpriteWindow {
                rows: contained,
                columns: None,
            }),
            ..SpriteDrawRequest::unclipped(
                layer,
                figure.clone(),
                Pair { x: 0, y: 1 },
                Placing::Capped,
            )
        };
        let planned = frame(
            Rules::REFERENCE,
            &super::vector_sets(),
            &SpriteFrameOrder::only(layer),
            &[request],
        )
        .unwrap();
        assert_eq!(planned.writes.len(), 0, "{}", self.id);
        assert_eq!(
            planned.outcomes,
            [SpriteRequestOutcome::OutsideWindow],
            "{}",
            self.id
        );
    }
}

fn contact_boxes(figure: &SpriteFigure) -> Vec<[i16; 4]> {
    figure
        .contact_boxes()
        .iter()
        .copied()
        .map(Into::into)
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MultipartContent {
    id: String,
    pub(crate) entries: Vec<String>,
    origin: Pair<i16>,
    parts: Vec<PartRow>,
    expected_points: Vec<DrawPoint>,
    expected_boxes: Vec<[i16; 4]>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct DrawPoint {
    x: i16,
    y: i16,
    picture: SpritePicture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartRow {
    offset: Pair<i16>,
    pieces: Vec<PieceRow>,
    boxes: Vec<ContactBoxOffsets>,
}

struct FigureAtOffset {
    offset: Pair<i16>,
    figure: SpriteFigure,
}

impl PartRow {
    fn figure(&self) -> FigureAtOffset {
        let figure = SpriteFigure::new(piece_rows(&self.pieces), self.boxes.clone()).unwrap();
        FigureAtOffset {
            offset: self.offset,
            figure,
        }
    }
}

impl FigureAtOffset {
    fn request(&self, Pair { x, y }: Pair<i16>, layer: SpriteLayer) -> SpriteDrawRequest {
        let place = Pair {
            x: x.strict_add(self.offset.x),
            y: y.strict_add(self.offset.y),
        };
        SpriteDrawRequest::unclipped(layer, self.figure.clone(), place, Placing::Capped)
    }
}

impl MultipartContent {
    fn check(&self) {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        let layer = SpriteLayer::SceneObjects;
        let figures = Vec::from_iter(self.parts.iter().map(PartRow::figure));
        let requests = Vec::from_iter(
            figures
                .iter()
                .map(|placed| placed.request(self.origin, layer)),
        );
        let planned = frame(
            Rules::REFERENCE,
            &super::vector_sets(),
            &SpriteFrameOrder::only(layer),
            &requests,
        )
        .unwrap();
        let points = Vec::from_iter(planned.ordinary_points().map(projected_point));
        let boxes = Vec::from_iter(requests.iter().flat_map(translated_boxes));
        assert_eq!(points, self.expected_points, "{}", self.id);
        assert_eq!(boxes, self.expected_boxes, "{}", self.id);
    }
}

fn projected_point(write: &SpritePlacedPiece) -> DrawPoint {
    let point = write.decoded.point().expect("a surviving point");
    DrawPoint {
        x: point.x,
        y: point.y,
        picture: write.look.picture,
    }
}

fn translated_boxes(request: &SpriteDrawRequest) -> impl Iterator<Item = [i16; 4]> {
    request
        .figure
        .contact_boxes()
        .iter()
        .map(|&offsets| translated_box(request.place, offsets))
}

fn translated_box(Pair { x, y }: Pair<i16>, offsets: ContactBoxOffsets) -> [i16; 4] {
    [
        x.strict_add(offsets.left()),
        y.strict_add(offsets.top()),
        x.strict_add(offsets.right()),
        y.strict_add(offsets.bottom()),
    ]
}

#[test]
fn every_figure_content_vector_passes() {
    let rows = fixtures().figure_content;
    for row in &rows {
        match row {
            FigureVector::Content(content) => content.check(),
            FigureVector::Multipart(multipart) => multipart.check(),
        }
    }
}

#[test]
fn checked_bounds_decode_from_positional_serde_inputs() {
    let span = |bounds: [i16; 2]| -> Result<SpriteSpan, Error> {
        SpriteSpan::deserialize(SeqDeserializer::new(bounds.into_iter()))
    };
    assert_eq!(
        span([-32768, 32767]).unwrap(),
        SpriteSpan::new(-32768, 32767).unwrap()
    );
    assert_eq!(span([4, 3]).ok(), None);
    let contact_box = |bounds: [i16; 4]| -> Result<ContactBoxOffsets, Error> {
        ContactBoxOffsets::deserialize(SeqDeserializer::new(bounds.into_iter()))
    };
    assert_eq!(
        contact_box([3, 4, 3, 4]).unwrap(),
        ContactBoxOffsets::new(3, 4, 3, 4).unwrap()
    );
    assert_eq!(contact_box([-3, 2, 4, 1]).ok(), None);
}

fn plain_piece() -> SpritePiece {
    SpritePiece {
        offset: render::piece::PieceOffset::new(0, 0).unwrap(),
        look: SpriteLook {
            picture: SpritePicture::FIRST,
            size: SpriteSize::Small,
            flip: types::Flip::None,
            priority: SpritePriority::BEHIND_ALL,
            colour_row: SpriteSet::FIRST,
        },
    }
}

struct ClipCase {
    clip: SpriteClip,
    origin: Pair<i16>,
}
const CLIP_CASES: [ClipCase; 4] = [
    ClipCase {
        clip: SpriteClip::Wraps,
        origin: Pair { x: 384, y: 224 },
    },
    ClipCase {
        clip: SpriteClip::Parks,
        origin: Pair { x: 384, y: 224 },
    },
    ClipCase {
        clip: SpriteClip::Wraps,
        origin: Pair { x: 23, y: 240 },
    },
    ClipCase {
        clip: SpriteClip::Sinks,
        origin: Pair { x: 23, y: -16 },
    },
];

const fn plane(column: u16, row: u8) -> PlanePosition {
    PlanePosition { column, row }
}

#[test]
fn a_sunk_or_parked_write_has_no_point_at_an_identical_encoded_position() {
    let layer = SpriteLayer::SceneObjects;
    let figure = SpriteFigure::new(Vec::from([plain_piece()]), Vec::new()).unwrap();
    let requests = CLIP_CASES.map(|ClipCase { clip, origin }| SpriteDrawRequest {
        clip,
        ..SpriteDrawRequest::unclipped(layer, figure.clone(), origin, Placing::Capped)
    });
    let plan = frame(
        Rules::REFERENCE,
        &super::vector_sets(),
        &SpriteFrameOrder::only(layer),
        &requests,
    )
    .unwrap();
    check_colliding_positions(&plan);
}

fn check_colliding_positions(plan: &render::sprite::SpriteFrame) {
    let positions = Vec::from_iter(
        plan.writes
            .iter()
            .map(|write| write.decoded.encoded_position()),
    );
    let surviving = Vec::from_iter(plan.ordinary_points().map(projected_point));
    assert_eq!(
        positions,
        [
            plane(384, 224),
            plane(384, 224),
            plane(23, 240),
            plane(23, 240)
        ]
    );
    assert_eq!(
        surviving,
        [
            DrawPoint {
                x: 384,
                y: -32,
                picture: SpritePicture::FIRST
            },
            DrawPoint {
                x: 23,
                y: -16,
                picture: SpritePicture::FIRST
            }
        ]
    );
}

struct MaximumFigureCase {
    placing: Placing,
    clip: SpriteClip,
    outcome: SpriteRequestOutcome,
    writes: usize,
}

fn maximum_cases(clip: SpriteClip, placing: Placing) -> [MaximumFigureCase; 4] {
    [
        MaximumFigureCase {
            placing: Placing::Wrapping,
            clip,
            outcome: counts(0, 65_535, 0, 0),
            writes: 65_535,
        },
        MaximumFigureCase {
            placing: Placing::Capped,
            clip,
            outcome: counts(0, 16, 65_519, 0),
            writes: 16,
        },
        MaximumFigureCase {
            placing: Placing::Lone,
            clip,
            outcome: counts(0, 17, 0, 65_518),
            writes: 17,
        },
        MaximumFigureCase {
            placing,
            clip: SpriteClip::LeavesOut(SpriteSpan::new(1, 1).unwrap()),
            outcome: counts(65_535, 0, 0, 0),
            writes: 0,
        },
    ]
}

fn maximum_figure() -> SpriteFigure {
    let piece = plain_piece();
    let maximum = usize::from(u16::MAX);
    let geometry = ContactBoxOffsets::new(0, 0, 0, 0).unwrap();
    let figure = SpriteFigure::new(
        std::iter::repeat_n(piece, maximum).collect(),
        Vec::from([geometry]),
    )
    .unwrap();
    let oversized = std::iter::repeat_n(piece, maximum.strict_add(1)).collect::<Vec<SpritePiece>>();
    assert_eq!(
        SpriteFigure::new(oversized.clone(), Vec::new()).map(|admitted| admitted.count()),
        None
    );
    assert_eq!(
        figure.clone().with_pieces(oversized),
        Err(render::budget::TooManyPieces {
            count: maximum.strict_add(1)
        })
    );
    assert_eq!(figure.pieces().len(), maximum);
    assert_eq!(
        figure.pieces().iter().position(|actual| actual != &piece),
        None
    );
    assert_eq!(figure.contact_boxes(), &[geometry]);
    figure
}

#[test]
fn a_maximum_figure_keeps_exact_piece_counts() {
    let figure = maximum_figure();
    let layer = SpriteLayer::SceneObjects;
    let order = SpriteFrameOrder::only(layer);
    let rules = rules(Some(16));
    let request =
        SpriteDrawRequest::unclipped(layer, figure, Pair { x: 0, y: 0 }, Placing::Wrapping);
    let cases = maximum_cases(request.clip, request.placing);
    for MaximumFigureCase {
        placing,
        clip,
        outcome,
        writes,
    } in cases
    {
        let requested = SpriteDrawRequest {
            placing,
            clip,
            ..request.clone()
        };
        let plan = frame(
            rules,
            &super::vector_sets(),
            &order,
            core::slice::from_ref(&requested),
        )
        .unwrap();
        assert_eq!(plan.outcomes, [outcome], "{:?}", requested.placing);
        assert_eq!(plan.writes.len(), writes, "{:?}", requested.placing);
        assert_eq!(
            plan.writes.last().map(|write| write.piece.0),
            writes.checked_sub(1)
        );
    }
}
