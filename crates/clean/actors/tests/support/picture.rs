use actors::bosses::ridley::picture::BodyView;
use actors::bosses::ridley::picture::RidleyPictureContent;
use core::num::Wrapping;
use render::SpriteSet;
use std::collections::{BTreeMap, BTreeSet};

use actors::ColourRun;
use actors::bosses::ridley::art::{
    BodyPart, LinkFigure, PictureFigure, RidleyArt, TIP_LOOKS, WING_BEATS, WingFigures,
};
use actors::bosses::ridley::baby::{BabyColours, BabyLook};
use actors::bosses::ridley::colours::{RidleyColourRun, RidleyColours};
use actors::bosses::ridley::fight::WingBeat;
use actors::bosses::ridley::fight::picture::{
    FightColours, FightParts, FightPictureInputs, FightPictureOrder, RoomLayerOrder, TailIntent,
    TailTipLook, WingIntent,
};
use actors::bosses::ridley::flyby::{FlybyZoom, GetawayEffects, GetawayView};
use actors::bosses::ridley::getaway::{GetawayBackdrop, GetawayContent};
use actors::bosses::ridley::picture::{
    BodyDraw, BodyShake, BodyShakeFrames, HisPicture, RoomAsDrawn,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::waking::Fade;
use actors::bosses::ridley::waking::{Fades, RidleyContent};
use actors::bosses::ridley::{CeresRidley, Drawn, RidleyRun};
use actors::clock::ActorClock;
use actors::door::{CeresDoor, DoorVariant};
use actors::population::stage::Stage;
use enum_map::EnumMap;
use render::budget::{self, Placing};
use render::piece::PieceOffset;
use render::sprite::{
    PlanePosition, SpriteActorDepth, SpriteDrawRequest, SpriteFigure, SpriteFrameOrder,
    SpriteLayer, SpriteLook, SpritePicture, SpritePiece, SpritePlacedPiece, SpritePriority,
    SpriteRequestIndex, SpriteSize, frame,
};
use render::{Colour, SeenColours};
use serde::Deserialize;
use types::program::StepIndex;
use types::{Flip, Pair, Px, Side};

use super::population::{OwnerName, PALETTE_OWNERS, sprite_sets};

#[derive(Deserialize)]
#[serde(untagged)]
enum PieceRow {
    Plain(u16, i8, String),
    Coloured(u16, i8, String, u8),
}

#[derive(Clone, Copy)]
struct PiecePlacement {
    word: u16,
    y: i8,
    palette: u8,
}

impl PieceRow {
    fn look(&self) -> &str {
        match self {
            Self::Plain(_, _, look) | Self::Coloured(_, _, look, _) => look,
        }
    }

    const fn placement(&self) -> PiecePlacement {
        match *self {
            Self::Plain(word, y, _) => PiecePlacement {
                word,
                y,
                palette: 0,
            },
            Self::Coloured(word, y, _, palette) => PiecePlacement { word, y, palette },
        }
    }

    fn piece(&self, names: &[&str]) -> SpritePiece {
        sprite_piece(self.placement(), self.look(), names)
    }
}

fn sprite_piece(placement: PiecePlacement, look: &str, names: &[&str]) -> SpritePiece {
    let PiecePlacement { word, y, palette } = placement;
    let x = match word {
        0..=255 => Some(word.cast_signed()),
        256..=511 => Some(word.cast_signed().strict_sub(512)),
        _ => None,
    }
    .expect("a fixture column is 0 to 511");
    let picture = names.iter().position(|&name| name == look).unwrap();
    SpritePiece {
        offset: PieceOffset::new(x, y).unwrap(),
        look: SpriteLook {
            picture: SpritePicture::new(u16::try_from(picture).unwrap()).unwrap(),
            size: SpriteSize::Small,
            colour_row: SpriteSet::new(palette).unwrap(),
            priority: SpritePriority::BEHIND_ALL,
            flip: Flip::None,
        },
    }
}

fn sprite_figure(rows: &[PieceRow], names: &[&str]) -> SpriteFigure {
    SpriteFigure::new(
        rows.iter().map(|row| row.piece(names)).collect(),
        Vec::new(),
    )
    .unwrap()
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct SignedPiece {
    x: i16,
    y: i8,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct DrawnPiece {
    x: i16,
    y: i16,
    look: String,
    row: u8,
}

impl SignedPiece {
    fn plain(self) -> PieceRow {
        PieceRow::Plain(self.x.rem_euclid(512).cast_unsigned(), self.y, self.name)
    }
}

pub(crate) fn signed_figure(rows: &[SignedPiece], names: &[&str]) -> SpriteFigure {
    let look_index: Vec<PieceRow> = rows.iter().cloned().map(SignedPiece::plain).collect();
    sprite_figure(&look_index, names)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartRow {
    offset: [i16; 2],
    pieces: Vec<PieceRow>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum BodyName {
    Rest,
    Open,
    Wide,
    TakeOff1,
    TakeOff2,
}

const fn ridley_look(name: BodyName) -> RidleyLook {
    match name {
        BodyName::Rest => RidleyLook::Rest,
        BodyName::Open => RidleyLook::Open,
        BodyName::Wide => RidleyLook::Wide,
        BodyName::TakeOff1 => RidleyLook::TakeOff1,
        BodyName::TakeOff2 => RidleyLook::TakeOff2,
    }
}

#[derive(Deserialize, Clone, Copy)]
enum BabyName {
    First,
    Second,
    Third,
}

const fn baby_look(name: BabyName) -> BabyLook {
    match name {
        BabyName::First => BabyLook::First,
        BabyName::Second => BabyLook::Second,
        BabyName::Third => BabyLook::Third,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacedRow<N> {
    look: N,
    position: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TailRow {
    tip: u8,
    places: [[u16; 2]; 7],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WingRow {
    side: Side,
    beat: u8,
    anchor: [u16; 2],
}

#[derive(Deserialize, Clone, Copy)]
enum ColoursName {
    Normal,
    Hurt,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartsRow {
    tail: Option<TailRow>,
    wing: Option<WingRow>,
    colours: ColoursName,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorRow {
    position: [u16; 2],
    before: DoorDraw,
    after: DoorDraw,
}

#[derive(Deserialize, Clone, Copy)]
enum OpportunityName {
    Before,
    After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrderRow {
    opportunity: OpportunityName,
    baby: actors::bosses::ridley::fight::picture::BabyPicture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BodyShakeRow {
    frames: u8,
    runs: u16,
}

#[derive(Clone, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DrawRow {
    figure: String,
    placing: Placing,
    pieces: Vec<DrawnPiece>,
}

#[derive(Clone, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ColourRow {
    set: RidleyColours,
    over: OwnerName,
    colours: Vec<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct SetsRow {
    baby: Option<Vec<u16>>,
    eye: Option<Vec<u16>>,
    body: Option<Vec<u16>>,
    #[serde(default)]
    eye_steps: Vec<Vec<u16>>,
    getaway_body: Option<Vec<u16>>,
    walls: Option<Vec<u16>>,
    flyby_body: Option<Vec<u16>>,
}

#[derive(Clone, Deserialize, Debug, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
struct PictureAfter {
    #[serde(default)]
    early: Vec<DrawRow>,
    body: Option<DrawRow>,
    #[serde(default)]
    late: Vec<DrawRow>,
    body_shake: Option<u8>,
    colours: Option<Vec<ColourRow>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PictureVector {
    pub id: String,
    pub entries: Vec<String>,
    #[serde(default)]
    view: [u16; 2],
    view_before: Option<[u16; 2]>,
    #[serde(default)]
    shaking: u16,
    body_shake: Option<BodyShakeRow>,
    #[serde(default)]
    figures: BTreeMap<String, Vec<PieceRow>>,
    #[serde(default)]
    bodies: BTreeMap<BodyName, Vec<PartRow>>,
    parts: Option<PartsRow>,
    body: Option<PlacedRow<BodyName>>,
    baby: Option<PlacedRow<BabyName>>,
    door: Option<DoorRow>,
    order: Option<OrderRow>,
    colours: Option<Vec<RidleyColours>>,
    sets: Option<SetsRow>,
    after: PictureAfter,
}

fn point([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

struct NamedFigure {
    name: String,
    figure: PictureFigure,
}

impl NamedFigure {
    const fn new(name: String, figure: PictureFigure) -> Self {
        Self { name, figure }
    }
}

fn named_tip(look: usize) -> NamedFigure {
    let wing_beat = u8::try_from(look).unwrap();
    NamedFigure::new(
        format!("Tip{wing_beat}"),
        PictureFigure::Tip(TailTipLook::new(wing_beat).unwrap()),
    )
}

fn named_wing(facing: Side, beat: usize) -> NamedFigure {
    let first_beat = WingBeat::new(u8::try_from(beat).unwrap()).unwrap();
    let figure = PictureFigure::Wings {
        facing,
        beat: first_beat,
    };
    NamedFigure::new(figure_name(figure), figure)
}

fn named_baby(look: BabyLook) -> NamedFigure {
    NamedFigure::new(
        figure_name(PictureFigure::Baby(look)),
        PictureFigure::Baby(look),
    )
}

fn figure_names() -> Vec<NamedFigure> {
    let tips = (0..TIP_LOOKS).map(named_tip);
    let links = [
        NamedFigure::new("Outer".to_owned(), PictureFigure::Link(LinkFigure::Outer)),
        NamedFigure::new("Middle".to_owned(), PictureFigure::Link(LinkFigure::Middle)),
        NamedFigure::new("Base".to_owned(), PictureFigure::Link(LinkFigure::Base)),
    ];
    let wings = [Side::Left, Side::Right]
        .into_iter()
        .flat_map(|facing| (0..WING_BEATS).map(move |beat| named_wing(facing, beat)));
    let babies = [BabyLook::First, BabyLook::Second, BabyLook::Third].map(named_baby);
    tips.chain(links)
        .chain(wings)
        .chain(babies)
        .chain([NamedFigure::new("Door".to_owned(), PictureFigure::Door)])
        .collect()
}

fn figure_name(figure: PictureFigure) -> String {
    match figure {
        PictureFigure::Tip(look) => format!("Tip{}", look.get()),
        PictureFigure::Link(link) => format!("{link:?}"),
        PictureFigure::Wings { facing, beat } => format!("Wing{facing:?}{}", beat.get()),
        PictureFigure::Baby(look) => format!("Baby{look:?}"),
        PictureFigure::Door => "Door".to_owned(),
    }
}

const BODY_DEPTH: SpriteActorDepth = SpriteActorDepth::new(3).unwrap();
const BODY_LAYER: SpriteLayer = SpriteLayer::Actors(BODY_DEPTH);

pub(crate) fn drawn_piece(piece: &SpritePlacedPiece, names: &[&str]) -> DrawnPiece {
    let PlanePosition { column: x, row: y } = piece.decoded.encoded_position();
    DrawnPiece {
        x: x.cast_signed(),
        y: i16::from(y),
        look: names
            .get(usize::from(piece.look.picture.get()))
            .copied()
            .expect("the piece picture is named")
            .to_owned(),
        row: piece.look.colour_row.get(),
    }
}

struct RequestWrites<'frame> {
    first: usize,
    writes: &'frame [SpritePlacedPiece],
}

impl RequestWrites<'_> {
    const fn from(first: usize, writes: &[SpritePlacedPiece]) -> RequestWrites<'_> {
        RequestWrites { first, writes }
    }

    fn rows(self, requests: &[SpriteDrawRequest], art: &RidleyArt, names: &[&str]) -> Vec<DrawRow> {
        let Self { first, writes } = self;
        let figures = figure_names();
        let rows = DrawRows {
            figures: &figures,
            art,
            writes,
            names,
        };
        requests
            .iter()
            .enumerate()
            .map(|(index, request)| rows.row(request, SpriteRequestIndex(first.strict_add(index))))
            .collect()
    }
}

struct DrawRows<'frame> {
    figures: &'frame [NamedFigure],
    art: &'frame RidleyArt,
    writes: &'frame [SpritePlacedPiece],
    names: &'frame [&'frame str],
}

impl DrawRows<'_> {
    fn row(&self, request: &SpriteDrawRequest, at: SpriteRequestIndex) -> DrawRow {
        let figure = self
            .figures
            .iter()
            .find(|entry| self.art.figure(entry.figure) == &request.figure)
            .unwrap();
        DrawRow {
            figure: figure.name.clone(),
            placing: request.placing,
            pieces: self
                .writes
                .iter()
                .filter(|piece| piece.request == at)
                .map(|piece| drawn_piece(piece, self.names))
                .collect(),
        }
    }
}

impl PictureAfter {
    fn with_plane_coordinates(self) -> Self {
        Self {
            early: self.early.into_iter().map(DrawRow::on_plane).collect(),
            body: self.body.map(DrawRow::on_plane),
            late: self.late.into_iter().map(DrawRow::on_plane).collect(),
            ..self
        }
    }
}

impl DrawnPiece {
    fn on_plane(self) -> Self {
        Self {
            x: self.x.rem_euclid(512),
            y: self.y.rem_euclid(256),
            ..self
        }
    }
}

impl DrawRow {
    fn on_plane(self) -> Self {
        let pieces = self.pieces.into_iter().map(DrawnPiece::on_plane).collect();
        Self { pieces, ..self }
    }
}

fn wing_figures(
    facing: Side,
    figure: impl Fn(PictureFigure) -> SpriteFigure,
) -> [SpriteFigure; WING_BEATS] {
    core::array::from_fn(|beat| {
        let next_beat = WingBeat::new(u8::try_from(beat).unwrap()).unwrap();
        figure(PictureFigure::Wings {
            facing,
            beat: next_beat,
        })
    })
}

fn picture_art(vector: &PictureVector, names: &[&str]) -> RidleyArt {
    RidleyArt {
        tips: core::array::from_fn(|look| {
            picture_figure(
                vector,
                names,
                PictureFigure::Tip(TailTipLook::new(u8::try_from(look).unwrap()).unwrap()),
            )
        }),
        links: EnumMap::from_fn(|link| picture_figure(vector, names, PictureFigure::Link(link))),
        wings: WingFigures {
            left: wing_figures(Side::Left, |wanted| picture_figure(vector, names, wanted)),
            right: wing_figures(Side::Right, |wanted| picture_figure(vector, names, wanted)),
        },
        babies: EnumMap::from_fn(|look| picture_figure(vector, names, PictureFigure::Baby(look))),
        door: picture_figure(vector, names, PictureFigure::Door),
        bodies: EnumMap::from_fn(|look| body_parts(vector, names, look)),
        body_reactions: None,
    }
}

fn picture_figure(vector: &PictureVector, names: &[&str], wanted: PictureFigure) -> SpriteFigure {
    let name = figure_name(wanted);
    match vector.figures.get(&name) {
        Some(rows) => sprite_figure(rows, names),
        None => sprite_figure(&[], names),
    }
}

fn body_parts(vector: &PictureVector, names: &[&str], look: RidleyLook) -> Vec<BodyPart> {
    vector
        .bodies
        .iter()
        .find(|&(&name, _)| ridley_look(name) == look)
        .into_iter()
        .flat_map(|(_, parts)| parts)
        .map(|row| body_part(row, names))
        .collect()
}

fn body_part(row: &PartRow, names: &[&str]) -> BodyPart {
    let [x, y] = row.offset;
    BodyPart {
        offset: Pair { x, y },
        figure: sprite_figure(&row.pieces, names),
    }
}

impl PictureVector {
    pub(crate) fn check(&self) -> Option<String> {
        match &self.colours {
            Some(shown) => self.check_colours(shown),
            None => self.check_picture(),
        }
    }

    fn check_picture(&self) -> Option<String> {
        let actual = self.picture();
        let expected = self.after.clone().with_plane_coordinates();
        if actual == expected {
            None
        } else {
            Some(format!(
                "{}: expected {:?}, got {actual:?}",
                self.id, self.after
            ))
        }
    }

    fn expected_colours(&self) -> Vec<RidleyColourRun> {
        self.after
            .colours
            .iter()
            .flatten()
            .map(|row| RidleyColourRun {
                set: row.set,
                run: ColourRun {
                    over: render::ColourBand::visible(row.over.owner()),
                    colours: colours(&row.colours),
                },
            })
            .collect()
    }

    fn check_colours(&self, shown: &[RidleyColours]) -> Option<String> {
        let sets = self
            .sets
            .as_ref()
            .expect("ColoursWhere's vectors give sets");
        let content = ridley_content(sets);
        let run = shown_run(sets, &content);
        let mut actual = run.colour_runs(&content, PALETTE_OWNERS);
        if let Some(flyby) = run.flyby_colours(PALETTE_OWNERS) {
            actual.push(RidleyColourRun {
                set: RidleyColours::FlybyBody,
                run: flyby,
            });
        }
        let mut actual_sets = actual
            .iter()
            .map(|laid| laid.set)
            .collect::<Vec<RidleyColours>>();
        actual_sets.dedup();
        assert_eq!(actual_sets, shown);
        let expected = self.expected_colours();
        if actual == expected {
            None
        } else {
            Some(format!(
                "{}: expected {expected:?}, got {actual:?}",
                self.id
            ))
        }
    }

    fn picture(&self) -> PictureAfter {
        let figures = figure_names();
        for name in self.figures.keys() {
            assert_ne!(
                figures.iter().position(|known| &known.name == name),
                None,
                "{}: no figure {name}",
                self.id
            );
        }
        let looks: BTreeSet<&str> = self
            .figures
            .values()
            .flatten()
            .chain(self.bodies.values().flatten().flat_map(|part| &part.pieces))
            .map(PieceRow::look)
            .collect();
        let names = Vec::from_iter(looks);

        let art = picture_art(self, &names);
        self.draws(&art, &names)
    }

    fn his_picture(&self) -> HisPicture {
        let order = self.order.as_ref().expect("a picture names its order");
        HisPicture {
            parts: self.parts.as_ref().map(parts),
            order: FightPictureOrder {
                opportunity: match order.opportunity {
                    OpportunityName::Before => RoomLayerOrder::Before,
                    OpportunityName::After => RoomLayerOrder::After,
                },
                baby: order.baby,
            },
            body: self.body.as_ref().map(|body| Drawn {
                look: ridley_look(body.look),
                position: point(body.position),
            }),
            baby: self.baby.as_ref().map(|baby| Drawn {
                look: baby_look(baby.look),
                position: point(baby.position),
            }),
        }
    }

    fn door(&self, when: RoomLayerOrder) -> Option<Pair<Px>> {
        let door = self.door.as_ref()?;
        let drawn = match when {
            RoomLayerOrder::Before => door.before,
            RoomLayerOrder::After => door.after,
        };
        if drawn == DoorDraw::Drawn {
            Some(point(door.position))
        } else {
            None
        }
    }

    fn room_before(&self, view: Pair<Px>) -> RoomAsDrawn {
        RoomAsDrawn {
            view: match self.view_before {
                Some(before) => point(before),
                None => view,
            },
            door: self.door(RoomLayerOrder::Before),
            shaking: self.shaking,
        }
    }

    fn room_after(&self, view: Pair<Px>) -> RoomAsDrawn {
        RoomAsDrawn {
            view,
            door: self.door(RoomLayerOrder::After),
            shaking: self.shaking,
        }
    }

    fn shake(&self) -> BodyShake {
        match &self.body_shake {
            Some(row) => BodyShake {
                frames_left: BodyShakeFrames::new(row.frames).expect("his shake is 0 to 64"),
                runs: row.runs,
            },
            None => BodyShake {
                frames_left: BodyShakeFrames::NONE,
                runs: 0,
            },
        }
    }

    fn draws(&self, art: &RidleyArt, names: &[&str]) -> PictureAfter {
        let picture = self.his_picture();
        let view = point(self.view);
        let early = picture.early_draws(
            RidleyPictureContent {
                art,
                owners: PALETTE_OWNERS,
            },
            self.room_before(view),
        );
        let shake = self.shake();
        let body = body_with_clock(picture, art, view, shake);
        let late = picture.late_draws(
            RidleyPictureContent {
                art,
                owners: PALETTE_OWNERS,
            },
            self.room_after(view),
        );
        let body_shake = if shake.frames_left.get() > 0 {
            Some(body.frames_left.get())
        } else {
            None
        };
        let frame = render_draws(early.requests(), &body.requests, late.requests());
        let body_start = early.requests().len();
        let late_start = body_start.strict_add(body.requests.len());
        let body_requests = SpriteRequestIndex(body_start)..SpriteRequestIndex(late_start);
        PictureAfter {
            early: RequestWrites::from(0, &frame.writes).rows(early.requests(), art, names),
            body: picture
                .body
                .map(|shown| body_row(shown, &frame.writes, &body_requests, names)),
            late: RequestWrites::from(late_start, &frame.writes).rows(late.requests(), art, names),
            body_shake,
            colours: None,
        }
    }
}

fn render_draws(
    early: &[SpriteDrawRequest],
    body: &[SpriteDrawRequest],
    late: &[SpriteDrawRequest],
) -> render::sprite::SpriteFrame {
    let requests = Vec::from_iter(early.iter().chain(body).chain(late).cloned());
    frame(
        budget::Rules::REFERENCE,
        &sprite_sets(),
        &draw_order(),
        &requests,
    )
    .unwrap()
}

fn body_row(
    shown: Drawn<RidleyLook>,
    writes: &[SpritePlacedPiece],
    body_requests: &core::ops::Range<SpriteRequestIndex>,
    names: &[&str],
) -> DrawRow {
    DrawRow {
        figure: format!("Body{:?}", shown.look),
        placing: Placing::Wrapping,
        pieces: writes
            .iter()
            .filter(|piece| body_requests.contains(&piece.request))
            .map(|piece| drawn_piece(piece, names))
            .collect(),
    }
}

fn draw_order() -> SpriteFrameOrder {
    SpriteFrameOrder::new(::std::vec::Vec::from([
        SpriteLayer::ActorsDuringTurns,
        SpriteLayer::Samus,
        SpriteLayer::SamusShots,
        BODY_LAYER,
        SpriteLayer::ActorsLast,
    ]))
    .unwrap()
}

fn body_with_clock(
    picture: HisPicture,
    art: &RidleyArt,
    at: Pair<Px>,
    shake: BodyShake,
) -> BodyDraw {
    let view = BodyView {
        view: at,
        depth: BODY_DEPTH,
    };
    let mut clock = ActorClock {
        count: shake.runs,
        shake: u16::from(shake.frames_left.get()),
    };
    let body = picture
        .clocked_body_draw(
            RidleyPictureContent {
                art,
                owners: PALETTE_OWNERS,
            },
            view,
            &mut clock,
        )
        .expect("the clock holds a bounded shake");
    assert_eq!(
        body,
        picture.body_draw(
            RidleyPictureContent {
                art,
                owners: PALETTE_OWNERS
            },
            view,
            shake
        )
    );
    assert_eq!(clock.shake, u16::from(body.frames_left.get()));
    assert_eq!(clock.count, shake.runs);
    body
}

#[test]
fn body_draw_rejects_a_shake_beyond_64_before_touching_the_clock() {
    let art = empty_art();
    let picture = HisPicture {
        parts: None,
        order: actors::bosses::ridley::fight::picture::FightPictureStage::Getaway.order(),
        body: None,
        baby: None,
    };
    let view = point([0, 0]);
    for shake in [64, 65, 256] {
        let before = ActorClock { count: 3, shake };
        let mut clock = before;
        let result = picture.clocked_body_draw(
            RidleyPictureContent {
                art: &art,
                owners: PALETTE_OWNERS,
            },
            BodyView {
                view,
                depth: BODY_DEPTH,
            },
            &mut clock,
        );
        assert_eq!(result.is_some(), shake == 64);
        assert_eq!(clock, before);
    }
}

fn parts(row: &PartsRow) -> FightParts {
    FightParts {
        tail: row.tail.as_ref().map(|tail| TailIntent {
            anchors: tail.places.map(point),
            tip: TailTipLook::new(tail.tip).expect("the tip's look is 0 to 15"),
        }),
        wing: row.wing.as_ref().map(|wing| WingIntent {
            facing: wing.side,
            beat: WingBeat::new(wing.beat).expect("a wing beat is 0 to 9"),
            anchor: point(wing.anchor),
        }),
        colours: match row.colours {
            ColoursName::Normal => FightColours::Normal,
            ColoursName::Hurt => FightColours::Hurt,
        },
    }
}

pub(crate) fn empty_art() -> RidleyArt {
    RidleyArt {
        tips: core::array::from_fn(no_figure),
        links: EnumMap::from_fn(no_link),
        wings: WingFigures {
            left: core::array::from_fn(no_figure),
            right: core::array::from_fn(no_figure),
        },
        babies: EnumMap::from_fn(no_baby),
        door: SpriteFigure::EMPTY,
        bodies: EnumMap::default(),
        body_reactions: None,
    }
}

const fn no_figure(_: usize) -> SpriteFigure {
    SpriteFigure::EMPTY
}

const fn no_link(_: LinkFigure) -> SpriteFigure {
    SpriteFigure::EMPTY
}

const fn no_baby(_: BabyLook) -> SpriteFigure {
    SpriteFigure::EMPTY
}

const BABY_SHOWN: BabyColours = BabyColours::Glow2;

fn colours(row: &[u16]) -> Vec<Colour> {
    row.iter()
        .map(|&bits| Colour::new(bits).expect("a set's colour is a colour"))
        .collect()
}

fn set<const LENGTH: usize>(row: &[u16]) -> [Colour; LENGTH] {
    colours(row).try_into().expect("a set has its length")
}

fn waking_fades(sets: &SetsRow, fallback: Fades) -> Fades {
    let eyes: Vec<_> = sets
        .eye
        .iter()
        .chain(&sets.eye_steps)
        .map(|step| set(step))
        .collect();
    let body = match sets.body.as_deref() {
        Some(row) => set(row),
        None => [Colour::BLACK; 11],
    };
    if eyes.is_empty() {
        fallback
    } else {
        Fades::new(PALETTE_OWNERS.ridley, &eyes, &[body]).unwrap()
    }
}

fn ridley_content(sets: &SetsRow) -> RidleyContent {
    let stand_in = crate::ridley_content(&crate::stand_in_content());
    let fades = waking_fades(sets, stand_in.fades);
    let getaway = GetawayContent {
        left_wall: stand_in.getaway.left_wall,
        right_wall: stand_in.getaway.right_wall,
        body_colours: match sets.getaway_body.as_deref() {
            Some(row) => set(row),
            None => stand_in.getaway.body_colours,
        },
        wall_colours: match sets.walls.as_deref() {
            Some(row) => set(row),
            None => stand_in.getaway.wall_colours,
        },
    };
    let baby = match sets.baby.as_deref() {
        Some(row) => SeenColours(set(row)),
        None => SeenColours::BLACK,
    };
    RidleyContent {
        baby_sets: EnumMap::from_fn(|shown| {
            if shown == BABY_SHOWN {
                baby
            } else {
                SeenColours::BLACK
            }
        }),
        fades,
        getaway,
        ..stand_in
    }
}

fn flyby_effects(row: &[u16]) -> GetawayEffects {
    GetawayEffects {
        stage: None,
        sound: None,
        push: None,
        quake: None,
        view: GetawayView::Flyby {
            transform: GetawayView::Room.transform(),
            zoom: FlybyZoom::new(0).expect("no zoom is a zoom"),
            body_colours: set(row),
            baby_look: None,
            wing_look: None,
        },
    }
}

fn shown_run(sets: &SetsRow, content: &RidleyContent) -> RidleyRun {
    let wall = |side, position| {
        CeresDoor::place(
            DoorVariant::wall(side),
            position,
            Stage::Calm,
            &crate::door_fixture::reference(),
        )
    };
    let getaway = &content.getaway;
    let backdrop = if sets.getaway_body.is_some() || sets.walls.is_some() {
        Some(GetawayBackdrop {
            left_wall: wall(Side::Left, getaway.left_wall),
            right_wall: wall(Side::Right, getaway.right_wall),
        })
    } else {
        None
    };
    let flyby = sets.flyby_body.as_deref().map(flyby_effects);
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .expect("placed")
        .ridley;
    RidleyRun {
        colours: sets.baby.as_ref().map(|_| BABY_SHOWN),
        fade: sets
            .eye
            .as_ref()
            .map(|_| Fade::Eye(StepIndex(0)))
            .or_else(|| sets.body.as_ref().map(|_| Fade::Body(StepIndex(0)))),
        backdrop,
        getaway: flyby,
        ..crate::picture_turn(placed, FightPictureInputs::LEFT_UNHURT)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DoorDraw {
    Omitted,
    Drawn,
}
