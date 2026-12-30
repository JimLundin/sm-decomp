#![cfg(test)]

mod append;
mod content;
mod owner;

use std::cmp::Ordering;
use std::collections::BTreeMap;

use render::budget::{Pieces, Placement, Placing, Rules, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    PlanePosition, SpriteArtBase, SpriteClip, SpriteColours, SpriteDecodedPlace, SpriteDrawRequest,
    SpriteFigure, SpriteFrame, SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture,
    SpritePiece, SpritePieceIndex, SpritePlacedPiece, SpritePriority, SpriteRank,
    SpriteRequestIndex, SpriteRequestOutcome, SpriteSize, SpriteWindow, frame,
};
use render::{ActorSet, OwnerSets, SpriteSet};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde::de::value::{Error, StrDeserializer};
use types::{Flip, Pair};

const FIRST_RANK: SpriteRank = SpriteRank::of::<0>();

#[derive(Deserialize)]
struct DrawListFile {
    vector: vector_file::NonEmpty<FrameVector>,
    append: vector_file::NonEmpty<append::AppendVector>,
    contribution: vector_file::NonEmpty<append::ContributionVector>,
    admission: vector_file::NonEmpty<content::AdmissionVector>,
    cleanup_fixture: vector_file::NonEmpty<content::CleanupVector>,
    owner_assignment: vector_file::NonEmpty<owner::OwnerVector>,
    figure_content: vector_file::NonEmpty<content::FigureVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameVector {
    id: String,
    slots: Option<u16>,
    order: SpriteFrameOrder,
    figures: BTreeMap<String, Vec<PieceRow>>,
    requests: Vec<RequestRow>,
    sprites: Vec<WriteRow>,
    #[serde(default)]
    outcomes: ExpectedOutcomes,
    hidden: HiddenRow,
    survivors: Option<Vec<SurvivorRow>>,
    surviving_points: Option<Vec<SurvivingPoint>>,
    entries: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct SurvivingLook {
    slot: u16,
    request: usize,
    picture: SpritePicture,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct SurvivingPoint {
    slot: u16,
    request: usize,
    piece: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PieceRow {
    count: Option<usize>,
    x: i16,
    y: i8,
    picture: SpritePicture,
    size: Option<SpriteSize>,
    row: Option<SpriteSet>,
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
    colours: Option<VectorColours>,
    base: Option<SpriteArtBase>,
    placing: String,
    clip: SpriteClip,
    window: Option<SpriteWindow>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum VectorColours {
    Own,
    Replaced(render::ActorOwner),
    Joined(render::ActorOwner),
}

impl VectorColours {
    const fn request(self) -> SpriteColours {
        match self {
            Self::Own => SpriteColours::Own,
            Self::Replaced(actor) => SpriteColours::Owner(render::ColourOwner::Actor(actor)),
            Self::Joined(actor) => SpriteColours::JoinedOwner(render::ColourOwner::Actor(actor)),
        }
    }
}

fn vector_sets() -> OwnerSets {
    OwnerSets {
        beam: SpriteSet::FIRST,
        suit: SpriteSet::FIRST,
        flashing: SpriteSet::FIRST,
        common: SpriteSet::FIRST,
        actors_by_number: (0..8)
            .filter_map(SpriteSet::new)
            .map(ActorSet::Sprite)
            .map(Some)
            .collect(),
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
enum FixtureCheck {
    No,
    Yes,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DecodedRow {
    Point(Pair<i16>),
    Word(DecodedWord),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DecodedWord {
    Parked,
    Sunk,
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
    colours: Option<SpriteSet>,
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

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ExpectedOutcomes {
    Explicit { rows: Vec<OutcomeRow> },
    FromWrites(WriteExpectations),
}

impl Default for ExpectedOutcomes {
    fn default() -> Self {
        Self::FromWrites(WriteExpectations::default())
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteExpectations {
    #[serde(default)]
    missing_layers: Vec<usize>,
    #[serde(default)]
    dropped: Vec<usize>,
    #[serde(default)]
    unshown: Vec<UnshownRow>,
    #[serde(default)]
    refused: Vec<usize>,
}

struct RequestRejection {
    request: usize,
    status: RequestExpectation,
}

enum RequestExpectation {
    MissingLayer,
    OutsideWindow,
    Admitted(AuthoredPieceCounts),
}

struct AuthoredPieceCounts {
    written: u16,
    capped: u16,
    refused: u16,
}

impl AuthoredPieceCounts {
    fn add(
        &mut self,
        index: usize,
        kind: PieceExpectation,
        count: u16,
    ) -> Result<(), OutcomeFault> {
        let added = |total: u16| {
            total
                .checked_add(count)
                .ok_or(OutcomeFault::InvalidCounts(index))
        };
        match kind {
            PieceExpectation::Written => self.written = added(self.written)?,
            PieceExpectation::Capped => self.capped = added(self.capped)?,
            PieceExpectation::Refused => self.refused = added(self.refused)?,
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum PieceExpectation {
    Written,
    Capped,
    Refused,
}

struct PieceContribution {
    request: usize,
    kind: PieceExpectation,
    count: u16,
}

#[derive(Debug, PartialEq, Eq)]
enum OutcomeFault {
    UnknownRequest(usize),
    ConflictingRequest(usize),
    InvalidCounts(usize),
    WrongOutcomeCount { requests: usize, outcomes: usize },
}

#[derive(Debug)]
enum HiddenRangeRefusal {
    Unordered,
    PastTheTable,
    OneEndpoint,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct HiddenRow {
    from: Option<u16>,
    to: Option<u16>,
}

impl HiddenRow {
    fn range(
        self,
        table: TableSize,
    ) -> Result<Option<std::ops::RangeInclusive<u16>>, HiddenRangeRefusal> {
        match (self.from, self.to) {
            (None, None) => Ok(None),
            (Some(from), Some(to)) => hidden_slots(from, to, table).map(Some),
            (Some(_), None) | (None, Some(_)) => Err(HiddenRangeRefusal::OneEndpoint),
        }
    }
}

fn hidden_slots(
    from: u16,
    to: u16,
    table: TableSize,
) -> Result<std::ops::RangeInclusive<u16>, HiddenRangeRefusal> {
    match (from.cmp(&to), to.cmp(&table.slots())) {
        (Ordering::Greater, _) => Err(HiddenRangeRefusal::Unordered),
        (Ordering::Less | Ordering::Equal, Ordering::Less) => Ok(from..=to),
        (Ordering::Less | Ordering::Equal, Ordering::Equal | Ordering::Greater) => {
            Err(HiddenRangeRefusal::PastTheTable)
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

impl SurvivorRow {
    fn looks(&self) -> Vec<SurvivingLook> {
        Vec::from_iter((self.from..=self.to).map(|slot| SurvivingLook {
            slot,
            request: self.request,
            picture: self.picture,
        }))
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum OutcomeRow {
    Counts(u16, u16, u16, u16),
    Status(SpriteRequestOutcome),
}

impl OutcomeRow {
    const fn outcome(self) -> SpriteRequestOutcome {
        match self {
            Self::Counts(clipped, written, capped, refused) => {
                counts(clipped, written, capped, refused)
            }
            Self::Status(status) => status,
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
    let Some(selected) = slots else {
        return Rules::REFERENCE;
    };
    Rules {
        slots: TableSize::new(selected).unwrap(),
    }
}

fn named<T: DeserializeOwned>(word: &str) -> T {
    let mut letters = word.chars();
    let first = letters.next().expect("a name has letters");
    let name: String = first.to_uppercase().chain(letters).collect();
    T::deserialize(StrDeserializer::<Error>::new(&name)).unwrap()
}

fn flip(word: Option<&String>) -> Flip {
    let Some(encoded) = word else {
        return Flip::None;
    };
    named(encoded)
}

fn piece_rows(rows: &[PieceRow]) -> Vec<SpritePiece> {
    rows.iter().flat_map(repeated_piece).collect()
}

fn repeated_piece(row: &PieceRow) -> std::iter::RepeatN<SpritePiece> {
    let piece = SpritePiece {
        offset: PieceOffset::new(row.x, row.y).expect("an x offset of -256 to 255"),
        look: SpriteLook {
            size: row.size.unwrap_or(SpriteSize::Small),
            picture: row.picture,
            colour_row: row.row.unwrap_or(SpriteSet::FIRST),
            priority: row.priority.unwrap_or(SpritePriority::BEHIND_ALL),
            flip: flip(row.flip.as_ref()),
        },
    };
    std::iter::repeat_n(piece, row.count.unwrap_or(1))
}

fn figure(entries: &[PieceRow]) -> SpriteFigure {
    SpriteFigure::new(piece_rows(entries), Vec::new()).unwrap()
}

fn figures(rows: &BTreeMap<String, Vec<PieceRow>>) -> BTreeMap<String, SpriteFigure> {
    rows.iter()
        .map(|(key, entries)| (key.clone(), figure(entries)))
        .collect()
}

fn request(row: &RequestRow, figures: &BTreeMap<String, SpriteFigure>) -> SpriteDrawRequest {
    SpriteDrawRequest {
        layer: row.layer,
        rank: row.rank.unwrap_or(FIRST_RANK),
        figure: figures.get(&row.figure).expect("a listed figure").clone(),
        place: row.place,
        colours: row.colours.unwrap_or(VectorColours::Own).request(),
        art_base: row.base.unwrap_or(SpriteArtBase::ZERO),
        placing: named(&row.placing),
        clip: row.clip,
        window: row.window,
    }
}

impl WriteRow {
    fn look(&self) -> SpriteLook {
        SpriteLook {
            size: self.size.unwrap_or(SpriteSize::Small),
            picture: self.picture,
            colour_row: self.colours.unwrap_or(SpriteSet::FIRST),
            priority: self.priority.unwrap_or(SpritePriority::BEHIND_ALL),
            flip: flip(self.flip.as_ref()),
        }
    }

    fn decoded(&self) -> Option<SpriteDecodedPlace> {
        self.decoded.as_ref().map(|row| match row {
            &DecodedRow::Point(point) => SpriteDecodedPlace::Point(point),
            DecodedRow::Word(DecodedWord::Parked) => SpriteDecodedPlace::Parked,
            DecodedRow::Word(DecodedWord::Sunk) => SpriteDecodedPlace::Sunk {
                column: self.column,
            },
        })
    }

    fn mode(&self, fallback: Placing) -> Placing {
        let Some(word) = &self.mode else {
            return fallback;
        };
        named(word)
    }

    fn check_place(&self, write: &SpritePlacedPiece, ahead: u16, table: TableSize) {
        if let Some(piece) = self.piece {
            assert_eq!(
                write.piece.0,
                piece.strict_add(usize::from(ahead)),
                "piece index for {write:?}"
            );
        }
        assert_eq!(
            Destination::observed(write.placement),
            self.destination(ahead, table)
                .expect("a write is either at a slot or beyond the end"),
            "destination for {write:?}"
        );
        assert_eq!(
            write.decoded.encoded_position(),
            PlanePosition {
                column: self.column,
                row: self.row,
            },
            "encoded position for {write:?}"
        );
        if let Some(decoded) = self.decoded() {
            assert_eq!(write.decoded, decoded, "decoded place for {write:?}");
        }
    }

    fn destination(&self, ahead: u16, table: TableSize) -> Option<Destination> {
        match (self.at, self.beyond) {
            (Some(at), None) => Some(Destination::Slot(
                at.strict_add(ahead).strict_rem(table.slots()),
            )),
            (None, Some(beyond)) => Some(Destination::Beyond(beyond.strict_add(ahead))),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Destination {
    Slot(u16),
    Beyond(u16),
}

impl Destination {
    fn observed(placement: Placement) -> Self {
        match placement {
            Placement::Slot(slot) => Self::Slot(slot.get()),
            Placement::Beyond(setting) => Self::Beyond(setting.get()),
        }
    }
}

fn check_writes(
    rows: &[WriteRow],
    writes: &[SpritePlacedPiece],
    table: TableSize,
    requests: &[SpriteDrawRequest],
) {
    let mut observed = writes.iter();
    for row in rows {
        for ahead in 0..row.count.unwrap_or(1) {
            let write = observed.next().expect("missing sprite write");
            assert_eq!(write.request.0, row.request, "request index for {write:?}");
            row.check_place(write, ahead, table);
            assert_eq!(
                write.mode,
                row.mode(requests.get(row.request).expect("a listed request").placing),
                "placing for {write:?}"
            );
            assert_eq!(write.look, row.look(), "look for {write:?}");
        }
    }
    assert_eq!(observed.next(), None, "extra sprite write");
}

fn ordinary_slot(placement: Placement) -> u16 {
    placement
        .slot()
        .expect("a surviving point has an ordinary slot")
        .get()
}

fn check_survivors(vector: &FrameVector, frame: &SpriteFrame) {
    assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
    if let Some(rows) = &vector.survivors {
        let expected = Vec::from_iter(rows.iter().flat_map(SurvivorRow::looks));
        let got = Vec::from_iter(frame.ordinary_points().map(
            |&SpritePlacedPiece {
                 placement,
                 request: SpriteRequestIndex(request),
                 look,
                 ..
             }| SurvivingLook {
                slot: ordinary_slot(placement),
                request,
                picture: look.picture,
            },
        ));
        assert_eq!(got, expected, "ordinary writes");
    }
    if let Some(expected) = &vector.surviving_points {
        let got = Vec::from_iter(frame.ordinary_points().map(
            |&SpritePlacedPiece {
                 placement,
                 request: SpriteRequestIndex(request),
                 piece: SpritePieceIndex(piece),
                 ..
             }| SurvivingPoint {
                slot: ordinary_slot(placement),
                request,
                piece,
            },
        ));
        assert_eq!(&got, expected, "ordinary write source");
    }
}

impl RequestExpectation {
    const EMPTY: Self = Self::Admitted(AuthoredPieceCounts {
        written: 0,
        capped: 0,
        refused: 0,
    });

    fn reject(&mut self, index: usize, status: Self) -> Result<(), OutcomeFault> {
        if matches!(self, Self::Admitted(_)) {
            *self = status;
            Ok(())
        } else {
            Err(OutcomeFault::ConflictingRequest(index))
        }
    }

    fn pieces(
        &mut self,
        index: usize,
        kind: PieceExpectation,
        count: u16,
    ) -> Result<(), OutcomeFault> {
        let Self::Admitted(counts) = self else {
            return Err(OutcomeFault::ConflictingRequest(index));
        };
        counts.add(index, kind, count)
    }

    fn outcome(
        self,
        index: usize,
        request: &SpriteDrawRequest,
    ) -> Result<SpriteRequestOutcome, OutcomeFault> {
        match self {
            Self::MissingLayer => Ok(SpriteRequestOutcome::MissingLayer),
            Self::OutsideWindow => Ok(SpriteRequestOutcome::OutsideWindow),
            Self::Admitted(writes) => writes.outcome(
                index,
                u16::try_from(request.figure.pieces().len()).unwrap(),
                request.placing,
            ),
        }
    }
}

impl AuthoredPieceCounts {
    fn outcome(
        self,
        index: usize,
        authored: u16,
        placing: Placing,
    ) -> Result<SpriteRequestOutcome, OutcomeFault> {
        let Self {
            written,
            capped,
            refused,
        } = self;
        let refused_count = if placing == Placing::Wrapping && refused != 0 {
            authored
        } else {
            refused
        };
        let clipped = authored
            .checked_sub(written)
            .and_then(|rest| rest.checked_sub(capped))
            .and_then(|rest| rest.checked_sub(refused_count))
            .ok_or(OutcomeFault::InvalidCounts(index))?;
        Ok(counts(clipped, written, capped, refused_count))
    }
}

impl WriteExpectations {
    fn resolve(
        &self,
        writes: &[WriteRow],
        requests: &[SpriteDrawRequest],
    ) -> Result<Vec<SpriteRequestOutcome>, OutcomeFault> {
        let empty = (0..requests.len())
            .map(|_| RequestExpectation::EMPTY)
            .collect();
        let rejected = self.reject(empty)?;
        let counted = self.count(writes, rejected)?;
        assert_eq!(
            counted.len(),
            requests.len(),
            "one expectation per draw request"
        );
        counted
            .into_iter()
            .zip(requests)
            .enumerate()
            .map(|(index, (entry, request))| entry.outcome(index, request))
            .collect()
    }

    fn reject(
        &self,
        mut entries: Vec<RequestExpectation>,
    ) -> Result<Vec<RequestExpectation>, OutcomeFault> {
        let missing = self.missing_layers.iter().map(|&request| RequestRejection {
            request,
            status: RequestExpectation::MissingLayer,
        });
        let dropped = self.dropped.iter().map(|&request| RequestRejection {
            request,
            status: RequestExpectation::OutsideWindow,
        });
        for RequestRejection { request, status } in missing.chain(dropped) {
            let entry = entries
                .get_mut(request)
                .ok_or(OutcomeFault::UnknownRequest(request))?;
            entry.reject(request, status)?;
        }
        Ok(entries)
    }

    fn count(
        &self,
        writes: &[WriteRow],
        mut entries: Vec<RequestExpectation>,
    ) -> Result<Vec<RequestExpectation>, OutcomeFault> {
        let written = writes.iter().map(|row| PieceContribution {
            request: row.request,
            kind: PieceExpectation::Written,
            count: row.count.unwrap_or(1),
        });
        let capped = self.unshown.iter().map(|row| PieceContribution {
            request: row.request,
            kind: PieceExpectation::Capped,
            count: row.count,
        });
        let refused = self.refused.iter().map(|&request| PieceContribution {
            request,
            kind: PieceExpectation::Refused,
            count: 1,
        });
        for PieceContribution {
            request,
            kind,
            count,
        } in written.chain(capped).chain(refused)
        {
            entries
                .get_mut(request)
                .ok_or(OutcomeFault::UnknownRequest(request))?
                .pieces(request, kind, count)?;
        }
        Ok(entries)
    }
}

fn expected_outcomes(
    vector: &FrameVector,
    requests: &[SpriteDrawRequest],
) -> Result<Vec<SpriteRequestOutcome>, OutcomeFault> {
    let mut references = vector
        .sprites
        .iter()
        .map(|row| row.request)
        .chain(vector.survivors.iter().flatten().map(|row| row.request))
        .chain(
            vector
                .surviving_points
                .iter()
                .flatten()
                .map(|point| point.request),
        );
    match references.find(|&index| requests.get(index).is_none()) {
        Some(index) => Err(OutcomeFault::UnknownRequest(index)),
        None => Ok(()),
    }?;
    match &vector.outcomes {
        ExpectedOutcomes::Explicit { rows } if rows.len() == requests.len() => {
            Ok(rows.iter().copied().map(OutcomeRow::outcome).collect())
        }
        ExpectedOutcomes::Explicit { rows } => Err(OutcomeFault::WrongOutcomeCount {
            requests: requests.len(),
            outcomes: rows.len(),
        }),
        ExpectedOutcomes::FromWrites(authored) => authored.resolve(&vector.sprites, requests),
    }
}

fn check_write_outcomes(
    requests: usize,
    writes: &[SpritePlacedPiece],
    outcomes: &[SpriteRequestOutcome],
    id: &str,
) {
    assert_eq!(outcomes.len(), requests, "{id}: one outcome per request");
    assert_eq!(
        writes
            .iter()
            .position(|write| write.request >= SpriteRequestIndex(requests)),
        None,
        "{id}: no outcome for a write's request"
    );
    for (index, &outcome) in outcomes.iter().enumerate() {
        let count = writes
            .iter()
            .filter(|write| write.request == SpriteRequestIndex(index))
            .count();
        let expected = match outcome {
            SpriteRequestOutcome::Admitted {
                written: Pieces(amount),
                ..
            } => usize::from(amount),
            SpriteRequestOutcome::MissingLayer | SpriteRequestOutcome::OutsideWindow => 0,
        };
        assert_eq!(count, expected, "{id}: writes for request {index}");
    }
}

fn has_refused_pieces(outcome: &SpriteRequestOutcome) -> bool {
    matches!(outcome, SpriteRequestOutcome::Admitted { refused, .. } if *refused != Pieces(0))
}

fn check_frame(vector: &FrameVector) {
    let rules = rules(vector.slots);
    let figures = figures(&vector.figures);
    let requests = Vec::from_iter(vector.requests.iter().map(|row| request(row, &figures)));
    let expected = expected_outcomes(vector, &requests).expect(&vector.id);
    let frame = frame(rules, &vector_sets(), &vector.order, &requests).unwrap();
    check_write_outcomes(requests.len(), &frame.writes, &frame.outcomes, &vector.id);
    check_writes(&vector.sprites, &frame.writes, rules.slots, &requests);
    assert_eq!(frame.outcomes, expected, "{}: request outcomes", vector.id);
    let refused = expected.iter().any(has_refused_pieces);
    assert_eq!(frame.refusal().is_some(), refused, "budget refusal");
    let hidden = frame
        .hidden
        .map(|slots| slots.first.get()..=slots.last.get());
    assert_eq!(
        hidden,
        vector
            .hidden
            .range(rules.slots)
            .expect("cleanup needs two ordered endpoints inside the table"),
        "cleanup"
    );
    check_survivors(vector, &frame);
}

#[test]
fn an_outcome_expectation_must_use_one_form() {
    let mixed = r#"
kind = "explicit"
rows = ["missing_layer"]
dropped = [0]
"#;
    assert_ne!(
        toml::from_str::<ExpectedOutcomes>(mixed).err(),
        None,
        "mixed outcome forms"
    );
}

#[test]
fn derived_outcomes_reject_unknown_requests_and_conflicting_statuses() {
    let figure = SpriteFigure::new(Vec::new(), Vec::new()).unwrap();
    let request = SpriteDrawRequest::unclipped(
        SpriteLayer::SceneObjects,
        figure,
        Pair { x: 0, y: 0 },
        Placing::Wrapping,
    );
    for (source, fault) in [
        ("missing_layers = [1]", OutcomeFault::UnknownRequest(1)),
        ("dropped = [1]", OutcomeFault::UnknownRequest(1)),
        (
            "unshown = [{ request = 1, count = 1 }]",
            OutcomeFault::UnknownRequest(1),
        ),
        ("refused = [1]", OutcomeFault::UnknownRequest(1)),
        (
            "missing_layers = [0]\ndropped = [0]",
            OutcomeFault::ConflictingRequest(0),
        ),
    ] {
        let expected: WriteExpectations = toml::from_str(source).unwrap();
        assert_eq!(
            expected.resolve(&[], core::slice::from_ref(&request)),
            Err(fault),
            "{source}"
        );
    }
}

#[test]
fn every_frame_vector_passes() {
    let frames = fixtures().vector;
    for vector in &frames {
        check_frame(vector);
    }
}

#[test]
fn an_order_naming_a_layer_twice_cannot_be_built() {
    assert_eq!(
        SpriteFrameOrder::new(Vec::from([SpriteLayer::Samus, SpriteLayer::Samus])),
        None,
        "SpriteFrameOrder::new(Vec::from([SpriteLayer::Samus, SpriteLayer::Samus])) must be None"
    );
    assert_ne!(
        toml::from_str::<BTreeMap<String, SpriteFrameOrder>>(r#"order = ["samus", "samus"]"#).err(),
        None,
        "duplicate layer accepted"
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
