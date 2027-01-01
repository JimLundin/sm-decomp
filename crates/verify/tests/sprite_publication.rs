#![cfg(test)]

use std::collections::BTreeMap;
use std::ops::BitOrAssign;

use data::assets::actors::BASE_COLOURS;
use data::spritemap::{SpriteAttributes, SpriteSize, SpritemapEntry};
use game::exact::sprites::Unencodable;
use game::production::sprite_budget::Refusal;
use game::state::video::{NmiBatch, OAM_HIGH_BYTES, OAM_SPRITES, Oam, OamEntry, Video};
use render::budget::{Placing, Rules, TableSize};
use render::sprite::{
    self, SpriteClip, SpriteDrawRequest, SpriteFigure, SpriteFrameInputs, SpriteFrameOrder,
    SpriteLayer, SpritePiece,
};
use serde::Deserialize;
use types::Pair;

const VECTORS: &str = include_str!("../../../scenarios/vectors/sprite-draw-list.toml");

#[derive(Deserialize)]
struct Cases {
    publication: Vec<Publication>,
    append: Vec<Append>,
    vector: Vec<Frame>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
enum DisplayAction {
    Publish,
    Hold,
}

#[derive(Clone, Copy, Deserialize)]
enum Retention {
    Retained,
    Changed,
}

#[derive(Clone, Copy, Deserialize)]
enum PublicationRefusal {
    PastTheReach,
    OutsideTheTable,
    StrayWrite,
}

impl PublicationRefusal {
    const fn refusal(self) -> Refusal {
        match self {
            Self::PastTheReach => Refusal::PastTheReach,
            Self::OutsideTheTable => Refusal::Unencodable(Unencodable::OutsideTheTable),
            Self::StrayWrite => Refusal::Unencodable(Unencodable::StrayWrite),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum SpriteExtent {
    Small,
    Large,
}

impl Retention {
    const fn is_retained(self) -> bool {
        matches!(self, Self::Retained)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    id: String,
    source: String,
    entries: Vec<String>,
    plan: String,
    start: Option<u16>,
    publish: Option<DisplayAction>,
    #[serde(default)]
    before_settings: BTreeMap<String, u8>,
    before_settings_bytes: Option<[u8; 4]>,
    #[serde(default)]
    preclear: Vec<usize>,
    refusal: Option<PublicationRefusal>,
    prepared_retained: Option<Retention>,
    display_retained: Option<Retention>,
    cursor: Option<u16>,
    #[serde(default)]
    after_settings: BTreeMap<String, u8>,
    after_settings_bytes: Option<[u8; 4]>,
    #[serde(default)]
    final_rows: BTreeMap<String, u8>,
    #[serde(default)]
    final_columns: BTreeMap<String, u16>,
    #[serde(default)]
    final_sizes: BTreeMap<String, SpriteExtent>,
    #[serde(default)]
    final_low: BTreeMap<String, [u8; 4]>,
    #[serde(default)]
    display_rows: BTreeMap<String, u8>,
}

#[derive(Deserialize)]
struct Append {
    id: String,
    start: u16,
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    runs: Vec<Run>,
    pieces: Option<Vec<InputPiece>>,
}

#[derive(Clone, Copy, Deserialize)]
struct Run {
    mode: Placing,
    count: usize,
}

#[derive(Clone, Copy, Deserialize)]
struct InputPiece {
    column: i16,
    row: u8,
    picture: u16,
    size: u8,
}

#[derive(Deserialize)]
struct Frame {
    id: String,
    slots: Option<u16>,
    order: SpriteFrameOrder,
    figures: BTreeMap<String, Vec<Piece>>,
    requests: Vec<Request>,
}

#[derive(Deserialize)]
struct Piece {
    x: i16,
    y: i8,
    picture: u16,
    count: Option<usize>,
}

#[derive(Deserialize)]
struct Request {
    layer: SpriteLayer,
    figure: String,
    place: Pair<i16>,
    placing: PlacingName,
    clip: SpriteClip,
}

fn piece(x: i16, y: u8, tile: u16, size: u8) -> SpritePiece {
    SpritemapEntry {
        x,
        y,
        size: match size {
            0 => Some(SpriteSize::Small),
            1 => Some(SpriteSize::Large),
            _ => None,
        }
        .expect("invalid size"),
        attributes: SpriteAttributes {
            tile,
            ..SpriteAttributes::default()
        },
    }
    .wrapping_piece()
    .unwrap()
}

struct AppendFigure {
    figure: SpriteFigure,
    placing: Placing,
}

impl AppendFigure {
    fn request(&self, layer: SpriteLayer) -> SpriteDrawRequest {
        SpriteDrawRequest::unclipped(
            layer,
            self.figure.clone(),
            Pair { x: 0, y: 0 },
            self.placing,
        )
    }
}

fn append_figure(
    input: &mut impl Iterator<Item = SpritePiece>,
    &Run { mode, count }: &Run,
) -> AppendFigure {
    let pieces: Vec<SpritePiece> = input.by_ref().take(count).collect();
    assert_eq!(pieces.len(), count);
    AppendFigure {
        figure: SpriteFigure::new(pieces, Vec::new()).unwrap(),
        placing: mode,
    }
}

fn append_figures(group: &Group) -> Vec<AppendFigure> {
    let mut input = group
        .pieces
        .as_ref()
        .expect("explicit publication pieces")
        .iter()
        .map(|input| piece(input.column, input.row, input.picture, input.size));
    let figures = group
        .runs
        .iter()
        .map(|run| append_figure(&mut input, run))
        .collect();
    assert_eq!(input.len(), 0);
    figures
}

fn append(batch: &mut NmiBatch, groups: &[Group], resets: &[usize]) -> Result<(), Refusal> {
    let layer = SpriteLayer::SceneObjects;
    let order = SpriteFrameOrder::only(layer);
    for (index, group) in groups.iter().enumerate() {
        let figures = append_figures(group);
        let requests = Vec::from_iter(figures.iter().map(|row| row.request(layer)));
        let placed = sprite::contribution(
            SpriteFrameInputs {
                rules: Rules::REFERENCE,
                sets: &BASE_COLOURS,
            },
            &order,
            batch.sprites.used(),
            &requests,
        )
        .map_err(|_| Refusal::PastTheReach)?;
        let reset = match resets.get(index) {
            Some(&i) => i..i.strict_add(1),
            None => 0..0,
        };
        batch.write_sprite_group(&placed, reset)?;
    }
    batch.finalise_oam()?;
    Ok(())
}

impl Piece {
    fn repeated(&self) -> std::iter::RepeatN<SpritePiece> {
        let item = piece(self.x, self.y.cast_unsigned(), self.picture, 0);
        std::iter::repeat_n(item, self.count.unwrap_or(1))
    }
}

impl Piece {
    fn figure(rows: &[Self]) -> SpriteFigure {
        let pieces = rows.iter().flat_map(Self::repeated);
        SpriteFigure::new(pieces.collect(), Vec::new()).unwrap()
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PlacingName {
    Lone,
    Wrapping,
    Capped,
}

impl PlacingName {
    const fn placing(self) -> Placing {
        match self {
            Self::Lone => Placing::Lone,
            Self::Wrapping => Placing::Wrapping,
            Self::Capped => Placing::Capped,
        }
    }
}

impl Frame {
    fn rules(&self) -> Rules {
        match self.slots {
            Some(count) => Rules {
                slots: TableSize::new(count).unwrap(),
            },
            None => Rules::REFERENCE,
        }
    }

    fn write(&self, batch: &mut NmiBatch) -> Result<(), Refusal> {
        let figures: BTreeMap<&String, SpriteFigure> = self
            .figures
            .iter()
            .map(|(name, rows)| (name, Piece::figure(rows)))
            .collect();
        let requests = Vec::from_iter(self.requests.iter().map(|row| SpriteDrawRequest {
            clip: row.clip,
            ..SpriteDrawRequest::unclipped(
                row.layer,
                figures.get(&row.figure).expect("a named figure").clone(),
                row.place,
                row.placing.placing(),
            )
        }));
        let frame = sprite::frame(self.rules(), &BASE_COLOURS, &self.order, &requests)
            .map_err(Refusal::NoOwnerSet)?;
        batch.publish_frame(&frame)
    }
}

fn slots<T>(map: &BTreeMap<String, T>) -> BTreeMap<usize, &T> {
    map.iter()
        .map(|(slot, value)| (slot.parse().unwrap(), value))
        .collect()
}

const HIGH_BYTE_SLOTS: usize = OAM_SPRITES / OAM_HIGH_BYTES;
const SETTING_BITS: usize = 2;
const X_HIGH: u8 = 1;
const LARGE_SPRITE: u8 = 1 << 1;
const SETTINGS_MASK: u8 = X_HIGH | LARGE_SPRITE;

struct SettingsSlot {
    byte: usize,
    shift: usize,
}

impl SettingsSlot {
    fn checked(slot: usize) -> Self {
        assert_eq!(
            slot.checked_sub(OAM_SPRITES),
            None,
            "OAM settings slot {slot} is outside low OAM"
        );
        Self {
            byte: slot / HIGH_BYTE_SLOTS,
            shift: (slot % HIGH_BYTE_SLOTS).strict_mul(SETTING_BITS),
        }
    }

    fn read(self, oam: &Oam) -> u8 {
        (oam.high.get(self.byte).expect("a high OAM byte") >> self.shift) & SETTINGS_MASK
    }

    fn merge(self, oam: &mut Oam, value: u8) {
        oam.high
            .get_mut(self.byte)
            .expect("a high OAM byte")
            .bitor_assign(value << self.shift);
    }
}

impl Publication {
    fn check(&self, video: &Video, prepared: &Oam, display: &Oam) {
        let oam = &video.batch.oam;
        let shown = &video.memory.oam;
        let id = &self.id;
        assert_eq!(
            video.batch.sprites.used().count(),
            self.cursor.unwrap_or(0),
            "{id}"
        );
        if let Some(kept) = self.prepared_retained {
            assert_eq!(oam == prepared, kept.is_retained(), "{id}");
        }
        if let Some(kept) = self.display_retained {
            assert_eq!(shown == display, kept.is_retained(), "{id}");
        }
        if self.publish != Some(DisplayAction::Hold) && self.refusal.is_none() {
            assert_eq!(shown, oam, "{id}");
        }
        for (i, &expected) in slots(&self.after_settings) {
            assert_eq!(
                SettingsSlot::checked(i).read(oam),
                expected,
                "{id} settings {i}"
            );
        }
        if let Some(bytes) = self.after_settings_bytes {
            assert_eq!(oam.high.first_chunk(), Some(&bytes), "{id}");
        }
        self.check_slots(oam, shown);
    }

    fn check_slots(&self, oam: &Oam, shown: &Oam) {
        let id = &self.id;
        for (i, &expected) in slots(&self.final_rows) {
            let entry = oam.low.get(i).expect("a low OAM slot");
            assert_eq!(entry.y, expected, "{id} row {i}");
        }
        for (i, &expected) in slots(&self.display_rows) {
            let entry = shown.low.get(i).expect("a low OAM slot");
            assert_eq!(entry.y, expected, "{id} display {i}");
        }
        for (i, &expected) in slots(&self.final_low) {
            let entry = oam.low.get(i).expect("a low OAM slot");
            assert_eq!(
                [entry.x, entry.y, entry.tile, entry.attributes],
                expected,
                "{id} low {i}"
            );
        }
        for (i, &expected) in slots(&self.final_columns) {
            let high_x = SettingsSlot::checked(i).read(oam) & X_HIGH;
            let entry = oam.low.get(i).expect("a low OAM slot");
            assert_eq!(
                u16::from_le_bytes([entry.x, high_x]),
                expected,
                "{id} column {i}"
            );
        }
        for (i, expected) in slots(&self.final_sizes) {
            assert_eq!(
                if SettingsSlot::checked(i).read(oam) & LARGE_SPRITE == 0 {
                    SpriteExtent::Small
                } else {
                    SpriteExtent::Large
                },
                *expected,
                "{id} size {i}"
            );
        }
    }

    fn expected(&self) -> Result<(), Refusal> {
        match self.refusal {
            None => Ok(()),
            Some(refusal) => Err(refusal.refusal()),
        }
    }

    fn write_before_settings(&self, oam: &mut Oam) {
        for (i, &value) in slots(&self.before_settings) {
            let slot = SettingsSlot::checked(i);
            assert_eq!(
                value & !SETTINGS_MASK,
                0,
                "before_settings[{i}] value {value} does not fit two bits"
            );
            slot.merge(oam, value);
        }
        if let Some(bytes) = self.before_settings_bytes {
            oam.high
                .first_chunk_mut::<4>()
                .expect("four high OAM bytes")
                .copy_from_slice(&bytes);
        }
    }

    fn write_frame(&self, frame: &Frame, batch: &mut NmiBatch) -> Result<(), Refusal> {
        if self.publish == Some(DisplayAction::Hold) {
            Ok(())
        } else {
            frame.write(batch)
        }
    }

    fn run(&self, cases: &Cases) {
        assert_eq!(self.source, "constructed");
        assert_eq!(self.entries, ["SpritePicturePublication"]);
        let appends: Vec<&Append> = cases.append.iter().filter(|a| a.id == self.plan).collect();
        let frames: Vec<&Frame> = cases.vector.iter().filter(|v| v.id == self.plan).collect();
        let start = self
            .start
            .or_else(|| appends.first().map(|a| a.start))
            .unwrap_or(0);
        let rules = frames
            .first()
            .map(|frame| frame.rules())
            .unwrap_or(Rules::REFERENCE);
        let mut video = cleared_video(render::budget::Cursor::restore(rules, start).unwrap());
        let batch = &mut video.batch;
        self.write_before_settings(&mut batch.oam);
        let prepared = batch.oam;
        let display = video.memory.oam;
        let planned = match (appends.as_slice(), frames.as_slice()) {
            ([group], []) => Some(append(batch, &group.groups, &self.preclear)),
            ([], [frame]) => Some(self.write_frame(frame, batch)),
            _ => None,
        };
        assert_ne!(planned, None, "no unique plan for {}", self.id);
        let result = planned.expect("a unique plan");
        assert_eq!(result, self.expected(), "{}", self.id);
        if result.is_ok() && self.publish != Some(DisplayAction::Hold) {
            video.upload_oam();
            video.upload_cgram();
        }
        self.check(&video, &prepared, &display);
    }
}

fn cleared_video(sprites: render::budget::Cursor) -> Video {
    let defaults = Video::default();
    let cleared = defaults.batch;
    let blank = cleared.oam;
    Video {
        batch: NmiBatch {
            sprites,
            oam: Oam {
                low: blank.low.map(|row| OamEntry { y: 200, ..row }),
                ..blank
            },
            ..cleared
        },
        ..defaults
    }
}

#[test]
fn ordered_sprite_writes_reach_the_display_only_on_success() {
    let cases: Cases = toml::from_str(VECTORS).unwrap();
    assert_eq!(cases.publication.len(), 11);
    for row in &cases.publication {
        row.run(&cases);
    }
}
