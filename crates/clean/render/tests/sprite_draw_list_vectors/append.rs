use render::SpriteSet;
use render::budget::{
    HiddenSlots, InvalidCursor, PastTheReach, Placing, Rules, SlotsUsed, finish_checked,
};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteContribution, SpriteContributionRefused, SpriteDrawRequest, SpriteFigure,
    SpriteFrameInputs, SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePiece,
    SpritePieceIndex, SpritePlacedPiece, SpritePriority, SpriteRequestIndex, SpriteRequestOutcome,
    SpriteSize, contribution,
};
use serde::Deserialize;
use std::collections::BTreeMap;
use types::{Flip, Pair};

use super::{
    Destination, FixtureCheck, OutcomeRow, PieceRow, RequestRow, WriteRow, check_write_outcomes,
    check_writes, figures, fixtures, request, rules,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AppendVector {
    id: String,
    pub(crate) entries: Vec<String>,
    start: u16,
    groups: Vec<GroupRow>,
    hide: Vec<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupRow {
    runs: Vec<Run>,
    pieces: Option<Vec<InputPiece>>,
    outcomes: Vec<OutcomeRow>,
    writes: Vec<WriteRow>,
    next: u16,
    refusal: Option<ReachRefusal>,
}

#[derive(Clone, Copy, Deserialize)]
enum ReachRefusal {
    PastTheReach,
}

#[derive(Clone, Copy, Deserialize)]
enum CursorRefusal {
    InvalidCursor,
}

#[derive(Clone, Copy, Deserialize)]
enum LoneRefusal {
    InvalidCursor,
    PastTheReach,
}

#[derive(Clone, Copy, Deserialize)]
struct Run {
    mode: Placing,
    count: usize,
}

struct FigureRun {
    mode: Placing,
    figure: SpriteFigure,
}

#[derive(Clone, Copy, Deserialize)]
struct InputPiece {
    column: u16,
    row: u8,
    picture: SpritePicture,
    size: u8,
}

const PLAIN: InputPiece = InputPiece {
    column: 0,
    row: 0,
    picture: SpritePicture::FIRST,
    size: 0,
};

impl InputPiece {
    fn piece(self) -> SpritePiece {
        let Self {
            column,
            row,
            picture,
            size,
        } = self;
        let x = if column >= 256 {
            column.cast_signed().strict_sub(512)
        } else {
            column.cast_signed()
        };
        let extent = piece_size(size).expect("a piece's size bit is zero or one");
        SpritePiece {
            offset: PieceOffset::new(x, row.cast_signed()).expect("a point on the plane"),
            look: SpriteLook {
                size: extent,
                picture,
                colour_row: SpriteSet::FIRST,
                priority: SpritePriority::BEHIND_ALL,
                flip: Flip::None,
            },
        }
    }
}

fn piece_size(bit: u8) -> Option<SpriteSize> {
    match bit {
        0 => Some(SpriteSize::Small),
        1 => Some(SpriteSize::Large),
        _ => None,
    }
}

fn hidden_range(slots: HiddenSlots) -> [u16; 2] {
    [slots.first.get(), slots.last.get()]
}

fn outcomes(rows: &[OutcomeRow]) -> Vec<SpriteRequestOutcome> {
    rows.iter().copied().map(OutcomeRow::outcome).collect()
}

impl FigureRun {
    fn request(&self) -> SpriteDrawRequest {
        let &Self { mode, .. } = self;
        SpriteDrawRequest::unclipped(
            SpriteLayer::SceneObjects,
            self.figure.clone(),
            Pair { x: 0, y: 0 },
            mode,
        )
    }
}

impl GroupRow {
    fn figures(&self, id: &str) -> Vec<FigureRun> {
        let total = self.runs.iter().map(|run| run.count).sum();
        let parts = self.pieces.as_deref().unwrap_or_default();
        assert_eq!(
            self.pieces.as_ref().map(Vec::len),
            self.pieces.as_ref().map(|_| total),
            "{id}"
        );
        let mut pieces = parts.iter().copied().chain(core::iter::repeat(PLAIN));
        self.runs
            .iter()
            .map(|&Run { mode, count }| FigureRun {
                mode,
                figure: SpriteFigure::new(
                    pieces.by_ref().take(count).map(InputPiece::piece).collect(),
                    Vec::new(),
                )
                .unwrap(),
            })
            .collect()
    }

    fn check(&self, order: &SpriteFrameOrder, previous: SlotsUsed, id: &str) -> SlotsUsed {
        let figures = self.figures(id);
        let requests = Vec::from_iter(figures.iter().map(FigureRun::request));
        let result = contribution(
            SpriteFrameInputs {
                rules: Rules::REFERENCE,
                sets: &super::vector_sets(),
            },
            order,
            previous,
            &requests,
        );
        let next = match self.refusal {
            None => {
                let accepted = result.unwrap();
                check_write_outcomes(requests.len(), &accepted.writes, &accepted.outcomes, id);
                assert_eq!(accepted.outcomes, outcomes(&self.outcomes), "{id}");
                check_writes(
                    &self.writes,
                    &accepted.writes,
                    Rules::REFERENCE.slots,
                    &requests,
                );
                accepted.next()
            }
            Some(ReachRefusal::PastTheReach) => {
                assert_eq!(
                    result.unwrap_err(),
                    SpriteContributionRefused::PastTheReach {
                        outcomes: outcomes(&self.outcomes)
                    },
                    "{id}"
                );
                assert_eq!(self.writes.len(), 0, "{id}");
                previous
            }
        };
        assert_eq!(next.count(), self.next, "{id}");
        next
    }
}

#[test]
fn every_append_plan_passes() {
    let vectors = fixtures().append;
    let order = SpriteFrameOrder::only(SpriteLayer::SceneObjects);
    for vector in &vectors {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let start = SlotsUsed::restore(Rules::REFERENCE, vector.start).unwrap();
        assert_ne!(
            vector.groups.len(),
            0,
            "{}: groups must contain a group",
            vector.id
        );
        let mut cursor = vector.groups.iter().fold(start, |cursor, group| {
            group.check(&order, cursor, &vector.id)
        });
        let hidden = finish_checked(Rules::REFERENCE, &mut cursor)
            .unwrap()
            .map(hidden_range);
        assert_eq!(
            hidden.as_slice().as_flattened(),
            vector.hide,
            "{}",
            vector.id
        );
        assert_eq!(cursor, SlotsUsed::NONE, "{}", vector.id);
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum ContributionVector {
    Ordered(OrderedVector),
    Cursor(CursorVector),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OrderedVector {
    id: String,
    pub(crate) entries: Vec<String>,
    slots: u16,
    start: Option<u16>,
    order: SpriteFrameOrder,
    figures: BTreeMap<String, Vec<PieceRow>>,
    requests: Vec<RequestRow>,
    combined: Vec<CallRow>,
    separate: Option<Vec<CallRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CallRow {
    requests: Vec<usize>,
    next: u16,
    expected_outcomes: Vec<OutcomeRow>,
    placement_runs: Vec<PlacementRun>,
    refusal: Option<ReachRefusal>,
}

impl OrderedVector {
    fn check(&self) {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        let figures = figures(&self.figures);
        let offerings = Vec::from_iter(self.requests.iter().map(|row| request(row, &figures)));
        self.check_calls(&offerings, &self.combined, "combined");
        if let Some(separate) = &self.separate {
            self.check_calls(&offerings, separate, "separate");
        }
    }

    fn check_calls(&self, offerings: &[SpriteDrawRequest], calls: &[CallRow], field: &str) {
        let rules = rules(Some(self.slots));
        let start = SlotsUsed::restore(rules, self.start.unwrap_or(0)).unwrap();
        assert_ne!(calls.len(), 0, "{}: {field} must contain a call", self.id);
        let _ = calls
            .iter()
            .fold(start, |at, call| self.check_call(offerings, at, call));
    }

    fn check_call(
        &self,
        offerings: &[SpriteDrawRequest],
        cursor: SlotsUsed,
        call: &CallRow,
    ) -> SlotsUsed {
        let rules = rules(Some(self.slots));
        let requests = Vec::from_iter(
            call.requests
                .iter()
                .map(|&index| offerings.get(index).cloned().expect("an offered request")),
        );
        let result = contribution(
            SpriteFrameInputs {
                rules,
                sets: &super::vector_sets(),
            },
            &self.order,
            cursor,
            &requests,
        );
        let next = call.check_result(result, cursor, &self.id);
        assert_eq!(next.count(), call.next, "{}", self.id);
        next
    }
}

impl CallRow {
    fn check_result(
        &self,
        result: Result<SpriteContribution, SpriteContributionRefused>,
        previous: SlotsUsed,
        id: &str,
    ) -> SlotsUsed {
        let Some(ReachRefusal::PastTheReach) = self.refusal else {
            return self.check_accepted(&result.unwrap(), id);
        };
        assert_eq!(
            result.unwrap_err(),
            SpriteContributionRefused::PastTheReach {
                outcomes: outcomes(&self.expected_outcomes)
            },
            "{id}"
        );
        assert_eq!(self.placement_runs.len(), 0, "{id}");
        previous
    }

    fn check_accepted(&self, accepted: &SpriteContribution, id: &str) -> SlotsUsed {
        check_write_outcomes(
            self.requests.len(),
            &accepted.writes,
            &accepted.outcomes,
            id,
        );
        assert_eq!(accepted.outcomes, outcomes(&self.expected_outcomes), "{id}");
        let actual = Vec::from_iter(accepted.writes.iter().map(ExpectedPlacement::observed));
        let expected = Vec::from_iter(
            self.placement_runs
                .iter()
                .flat_map(PlacementRun::placements),
        );
        assert_eq!(actual, expected, "{id}");
        accepted.next()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ExpectedPlacement {
    request: usize,
    piece: usize,
    destination: Destination,
}

impl ExpectedPlacement {
    fn observed(
        &SpritePlacedPiece {
            request: SpriteRequestIndex(request),
            piece: SpritePieceIndex(piece),
            placement,
            ..
        }: &SpritePlacedPiece,
    ) -> Self {
        Self {
            request,
            piece,
            destination: Destination::observed(placement),
        }
    }
}

#[derive(Deserialize)]
struct PlacementRun {
    request: usize,
    first_piece: usize,
    first_slot: u16,
    count: u16,
}

impl PlacementRun {
    fn placements(&self) -> impl Iterator<Item = ExpectedPlacement> {
        (0..self.count).map(move |ahead| ExpectedPlacement {
            request: self.request,
            piece: self.first_piece.strict_add(usize::from(ahead)),
            destination: Destination::Slot(self.first_slot.strict_add(ahead)),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CursorVector {
    id: String,
    pub(crate) entries: Vec<String>,
    cursor: Vec<CursorRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CursorRow {
    slots: u16,
    start: u16,
    restore: FixtureCheck,
    finish: FinishRow,
    accepts_empty: FixtureCheck,
    lone_refusal: Option<LoneRefusal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FinishRow {
    next: u16,
    hidden: Option<Vec<u16>>,
    refusal: Option<CursorRefusal>,
}

impl CursorRow {
    fn check(&self, id: &str) {
        let rules = rules(Some(self.slots));
        let start = self.start;
        let mut next = start;
        let restored = SlotsUsed::restore(rules, self.start);
        assert_eq!(
            restored.map(SlotsUsed::count),
            if self.restore == FixtureCheck::Yes {
                Ok(start)
            } else {
                Err(InvalidCursor { raw: self.start })
            },
            "{id}"
        );
        let finished = render::budget::finish_raw(rules, &mut next);
        match self.finish.refusal {
            None => {
                let hidden = finished.unwrap().map(hidden_range);
                assert_eq!(
                    Some(hidden.as_slice().as_flattened()),
                    self.finish.hidden.as_deref(),
                    "{id}"
                );
            }
            Some(CursorRefusal::InvalidCursor) => {
                assert_eq!(finished, Err(InvalidCursor { raw: self.start }), "{id}");
                assert_eq!(self.finish.hidden, None, "{id}");
            }
        }
        assert_eq!(next, self.finish.next, "{id}");
        self.check_append(rules, start, id);
    }

    fn check_append(&self, rules: Rules, start: u16, id: &str) {
        let layer = SpriteLayer::SceneObjects;
        let order = SpriteFrameOrder::only(layer);
        let sets = super::vector_sets();
        let inputs = SpriteFrameInputs { rules, sets: &sets };
        let empty = render::sprite::contribution_raw(inputs, &order, start, &[]);
        self.check_empty(empty, start, id);
        let figure = SpriteFigure::new(Vec::from([PLAIN.piece()]), Vec::new()).unwrap();
        let request =
            SpriteDrawRequest::unclipped(layer, figure, Pair { x: 0, y: 0 }, Placing::Lone);
        let lone = render::sprite::contribution_raw(inputs, &order, start, &[request]);
        match self.lone_refusal {
            None => assert_eq!(lone.as_ref().err(), None, "{id}: {lone:?}"),
            Some(LoneRefusal::InvalidCursor) => assert_eq!(
                lone.unwrap_err(),
                SpriteContributionRefused::InvalidCursor(InvalidCursor { raw: start }),
                "{id}"
            ),
            Some(LoneRefusal::PastTheReach) => {
                assert_eq!(
                    lone.unwrap_err(),
                    SpriteContributionRefused::PastTheReach {
                        outcomes: vec![super::counts(0, 0, 0, 1)]
                    },
                    "{id}"
                );
                assert_eq!(
                    PastTheReach,
                    render::budget::draw(
                        rules,
                        &mut SlotsUsed::restore(rules, start).unwrap(),
                        render::budget::Draw::Lone
                    )
                    .unwrap_err()
                );
            }
        }
    }

    fn check_empty(
        &self,
        empty: Result<SpriteContribution, SpriteContributionRefused>,
        start: u16,
        id: &str,
    ) {
        if self.accepts_empty == FixtureCheck::Yes {
            let vacant = empty.unwrap();
            assert_eq!(vacant.writes.as_slice(), &[], "{id}");
            assert_eq!(vacant.outcomes.as_slice(), &[], "{id}");
            assert_eq!(vacant.next().count(), start, "{id}");
        } else {
            assert_eq!(
                empty.unwrap_err(),
                SpriteContributionRefused::InvalidCursor(InvalidCursor { raw: start }),
                "{id}"
            );
        }
    }
}

impl CursorVector {
    fn check(&self) {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        assert_ne!(
            self.cursor.len(),
            0,
            "{}: cursor must contain a row",
            self.id
        );
        for row in &self.cursor {
            row.check(&self.id);
        }
    }
}

#[test]
fn every_contribution_vector_passes() {
    let vectors = fixtures().contribution;
    for vector in &vectors {
        match vector {
            ContributionVector::Ordered(ordered) => ordered.check(),
            ContributionVector::Cursor(cursor) => cursor.check(),
        }
    }
}
