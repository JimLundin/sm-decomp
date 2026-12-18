#![cfg(test)]

use std::collections::BTreeMap;

use render::budget::{Pieces, Placement, Placing, Rules, SlotsUsed, finish_frame};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteClip, SpriteColourRow, SpriteColours, SpriteContribution, SpriteDecodedPlace,
    SpriteDrawRequest, SpriteFigure, SpriteFrameOrder, SpriteLayer, SpritePicture, SpritePiece,
    SpritePlacedPiece, SpritePriority, SpriteRank, SpriteSize, contribution,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use types::{Flip, Pair};

const RULES: Rules = Rules::REFERENCE;
const PLANE_COLUMNS: i16 = 512;
const LEFT_HALF_FROM: u16 = 256;
const COLUMN_HALF_BIT: u8 = 1;
const SIZE_BIT: u8 = 2;
const BEYOND: &str = "beyond:";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendFile {
    append: Vec<AppendVector>,
    #[serde(rename = "countdown")]
    _countdown_belongs_to_the_hud: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    start: u16,
    groups: Vec<GroupRow>,
    hide: Vec<u16>,
    final_rows: Option<BTreeMap<u16, u8>>,
    #[serde(rename = "before_settings")]
    _native_before_settings: Option<IgnoredAny>,
    #[serde(rename = "after_settings")]
    _native_after_settings: Option<IgnoredAny>,
    #[serde(rename = "before_settings_bytes")]
    _native_before_settings_bytes: Option<IgnoredAny>,
    #[serde(rename = "after_settings_bytes")]
    _native_after_settings_bytes: Option<IgnoredAny>,
    #[serde(rename = "displayed_before_publication")]
    _native_displayed_before_publication: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupRow {
    mode: Option<Placing>,
    pieces: Option<Vec<PieceRow>>,
    run: Option<RunRow>,
    runs: Option<Vec<RunRow>>,
    slots: Vec<DestinationRow>,
    unshown: Option<u16>,
    next: u16,
    refusal: Option<RefusalRow>,
    #[serde(rename = "settings")]
    _native_settings: Option<IgnoredAny>,
}

#[derive(Clone, Copy, Deserialize)]
struct PieceRow(u16, u8, SpritePicture, u8);

#[derive(Clone, Copy, Deserialize)]
struct RunRow(Placing, usize);

#[derive(Deserialize)]
#[serde(untagged)]
enum DestinationRow {
    Slot(u16),
    Named(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RefusalRow {
    PastTheReach,
    StrayWrite,
}

type Destination = (Option<u16>, Option<u16>);
type Write = (
    Destination,
    u16,
    u8,
    SpritePicture,
    SpriteSize,
    Placing,
    SpriteDecodedPlace,
);

fn vectors() -> Vec<AppendVector> {
    let text = vector_file::read("sprite-owner-append").unwrap();
    toml::from_str::<AppendFile>(&text).unwrap().append
}

fn destination(row: &DestinationRow) -> Destination {
    match row {
        DestinationRow::Slot(slot) => (Some(*slot), None),
        DestinationRow::Named(name) => {
            let setting = name
                .strip_prefix(BEYOND)
                .and_then(|number| number.parse().ok())
                .expect("a destination is a slot or beyond:N");
            (None, Some(setting))
        }
    }
}

fn placed_destination(piece: &SpritePlacedPiece) -> Destination {
    match piece.placement {
        Placement::Slot(slot) => (Some(slot.get()), None),
        Placement::Beyond(setting) => (None, Some(setting.get())),
    }
}

fn size(row: PieceRow) -> SpriteSize {
    let PieceRow(column, _, _, settings) = row;
    assert_eq!(
        settings & COLUMN_HALF_BIT == COLUMN_HALF_BIT,
        column >= LEFT_HALF_FROM,
        "a piece's column half bit matches its column"
    );
    if settings & SIZE_BIT == SIZE_BIT {
        SpriteSize::Large
    } else {
        SpriteSize::Small
    }
}

fn piece(row: PieceRow) -> SpritePiece {
    let PieceRow(column, plane_row, picture, _) = row;
    let x = column.cast_signed();
    let x = if column >= LEFT_HALF_FROM {
        x.strict_sub(PLANE_COLUMNS)
    } else {
        x
    };
    SpritePiece {
        offset: PieceOffset::new(x, plane_row.cast_signed()).expect("a column on the plane"),
        size: size(row),
        picture,
        colour_row: SpriteColourRow::FIRST,
        priority: SpritePriority::BEHIND_ALL,
        flip: Flip::None,
    }
}

const PLAIN: PieceRow = PieceRow(0, 0, SpritePicture::FIRST, 0);

fn runs(group: &GroupRow) -> Vec<RunRow> {
    match (group.mode, &group.pieces, group.run, &group.runs) {
        (Some(mode), Some(pieces), None, None) => vec![RunRow(mode, pieces.len())],
        (None, _, Some(run), None) => vec![run],
        (None, _, None, Some(runs)) => runs.clone(),
        _ => panic!("a group is a mode with pieces, a run or runs"),
    }
}

struct Group<'row> {
    row: &'row GroupRow,
    runs: Vec<RunRow>,
    pieces: Vec<PieceRow>,
    figures: Vec<SpriteFigure>,
}

fn group_pieces(row: &GroupRow, total: usize) -> Vec<PieceRow> {
    let Some(pieces) = &row.pieces else {
        return vec![PLAIN; total];
    };
    pieces.clone()
}

fn group(row: &GroupRow) -> Group<'_> {
    let runs = runs(row);
    let total = runs.iter().map(|RunRow(_, count)| count).sum();
    let pieces = group_pieces(row, total);
    assert_eq!(pieces.len(), total, "a group's pieces fill its runs");
    let mut rest = pieces.as_slice();
    let figures = runs
        .iter()
        .map(|RunRow(_, count)| {
            let (taken, left) = rest
                .split_at_checked(*count)
                .expect("a group contains every run");
            rest = left;
            SpriteFigure::new(taken.iter().copied().map(piece).collect()).unwrap()
        })
        .collect();
    Group {
        row,
        runs,
        pieces,
        figures,
    }
}

fn requests<'group>(group: &'group Group<'_>) -> Vec<SpriteDrawRequest<'group>> {
    group
        .runs
        .iter()
        .zip(&group.figures)
        .map(|(RunRow(placing, _), figure)| SpriteDrawRequest {
            layer: SpriteLayer::SceneObjects,
            rank: SpriteRank::of::<0>(),
            figure,
            place: Pair { x: 0, y: 0 },
            colours: SpriteColours::Own,
            art_base: SpritePicture::FIRST,
            placing: *placing,
            clip: SpriteClip::Wraps,
            window: None,
        })
        .collect()
}

fn expected_writes(group: &Group<'_>) -> Vec<Write> {
    let modes = group
        .runs
        .iter()
        .flat_map(|RunRow(mode, count)| std::iter::repeat_n(*mode, *count));
    group
        .row
        .slots
        .iter()
        .zip(&group.pieces)
        .zip(modes)
        .map(|((slot, piece), mode)| {
            let PieceRow(column, plane_row, picture, _) = *piece;
            let decoded = SpriteDecodedPlace::Point(Pair {
                x: column.cast_signed(),
                y: i16::from(plane_row),
            });
            (
                destination(slot),
                column,
                plane_row,
                picture,
                size(*piece),
                mode,
                decoded,
            )
        })
        .collect()
}

fn actual_writes(placed: &SpriteContribution) -> Vec<Write> {
    placed
        .pieces
        .iter()
        .map(|piece| {
            (
                placed_destination(piece),
                piece.column,
                piece.row,
                piece.look.picture,
                piece.look.size,
                piece.mode,
                piece.decoded,
            )
        })
        .collect()
}

fn unshown(placed: &SpriteContribution) -> u16 {
    placed
        .unshown
        .iter()
        .map(|unshown| unshown.count)
        .fold(0, |total, Pieces(count)| total.strict_add(count))
}

struct Picture {
    used: SlotsUsed,
    writes: Vec<SpritePlacedPiece>,
    found: Vec<String>,
}

impl Picture {
    fn appended(&mut self, number: usize, row: &GroupRow) {
        let group = group(row);
        let requests = requests(&group);
        let order = SpriteFrameOrder::ANY_OTHER_SCREEN;
        let answer = contribution(RULES, &order, self.used, &requests);
        let before = self.used;
        match (row.refusal, answer) {
            (None, Ok(placed)) => self.committed(number, &group, placed),
            (Some(RefusalRow::PastTheReach), Err(_)) | (Some(RefusalRow::StrayWrite), Ok(_)) => {}
            (refusal, answer) => self.found.push(format!(
                "group {number}: refusal {refusal:?} expected, render answered {answer:?}"
            )),
        }
        if row.refusal.is_some() && !row.slots.is_empty() {
            self.found
                .push(format!("group {number}: a refused group lists slots"));
        }
        if row.refusal.is_some() {
            self.expect_cursor(number, row.next, before);
        }
    }

    fn committed(&mut self, number: usize, group: &Group<'_>, placed: SpriteContribution) {
        let row = group.row;
        let got: Vec<Destination> = placed.pieces.iter().map(placed_destination).collect();
        let wanted: Vec<Destination> = row.slots.iter().map(destination).collect();
        if got != wanted {
            self.found.push(format!(
                "group {number} slots: expected {wanted:?}, got {got:?}"
            ));
        }
        if row.pieces.is_some() {
            self.expect_writes(number, group, &placed);
        }
        let wanted_unshown = row.unshown.unwrap_or(0);
        if unshown(&placed) != wanted_unshown {
            self.found.push(format!(
                "group {number} unshown: expected {wanted_unshown}, got {:?}",
                placed.unshown
            ));
        }
        self.expect_cursor(number, row.next, placed.next);
        self.used = placed.next;
        self.writes.extend(placed.pieces);
    }

    fn expect_writes(&mut self, number: usize, group: &Group<'_>, placed: &SpriteContribution) {
        let wanted = expected_writes(group);
        let got = actual_writes(placed);
        if got != wanted {
            self.found.push(format!(
                "group {number} writes: expected {wanted:?}, got {got:?}"
            ));
        }
    }

    fn expect_cursor(&mut self, number: usize, wanted: u16, got: SlotsUsed) {
        if got != SlotsUsed(wanted) {
            self.found.push(format!(
                "group {number} next: expected {wanted}, got {}",
                got.0
            ));
        }
    }

    fn published(mut self, vector: &AppendVector) -> Vec<String> {
        let hidden = finish_frame(RULES, &mut self.used)
            .map(|slots| vec![slots.first.get(), slots.last.get()])
            .unwrap_or_default();
        if hidden != vector.hide {
            self.found
                .push(format!("hide: expected {:?}, got {hidden:?}", vector.hide));
        }
        for (slot, row) in vector.final_rows.iter().flatten() {
            self.final_row(&hidden, *slot, *row);
        }
        self.found
    }

    fn final_row(&mut self, hidden: &[u16], slot: u16, row: u8) {
        if let [first, last] = hidden
            && (first..=last).contains(&&slot)
        {
            return;
        }
        let last_write = self
            .writes
            .iter()
            .rev()
            .find(|piece| placed_destination(piece) == (Some(slot), None))
            .map(|piece| piece.row);
        if last_write != Some(row) {
            self.found.push(format!(
                "slot {slot}'s row: expected {row}, got {last_write:?}"
            ));
        }
    }
}

fn run(vector: &AppendVector) -> Vec<String> {
    let mut picture = Picture {
        used: SlotsUsed(vector.start),
        writes: Vec::new(),
        found: Vec::new(),
    };
    for (number, group) in vector.groups.iter().enumerate() {
        picture.appended(number, group);
    }
    picture.published(vector)
}

#[test]
fn every_append_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    let mut report = String::new();
    for vector in &vectors {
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
fn a_refused_group_reports_each_refused_draw() {
    let lone = SpriteFigure::new(vec![piece(PLAIN), piece(PLAIN)]).unwrap();
    let request = SpriteDrawRequest {
        layer: SpriteLayer::SceneObjects,
        rank: SpriteRank::of::<0>(),
        figure: &lone,
        place: Pair { x: 0, y: 0 },
        colours: SpriteColours::Own,
        art_base: SpritePicture::FIRST,
        placing: Placing::Lone,
        clip: SpriteClip::Wraps,
        window: None,
    };
    let at_the_reach = SlotsUsed(RULES.slots.reach());
    let refused = contribution(
        RULES,
        &SpriteFrameOrder::ANY_OTHER_SCREEN,
        at_the_reach,
        &[request],
    )
    .unwrap_err();
    assert_eq!(refused.refused.len(), 2);
}
