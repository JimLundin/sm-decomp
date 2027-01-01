use core::num::Wrapping;

use player::appearance::{
    ArtDisplacement, BodyDraw, BodyDrawing, BodyLook, BodyObject, BodyPiece, ChestPiece, Figure,
    MissingLook, MountedFrame, OrdinaryBodyDraw, RotatingView, ShaftView, Step, StepPicture,
    TimedSpecialColour,
};
use player::health::ProtectionFrames;
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use render::budget::{Placing, Rules, SlotsUsed};
use render::sprite::{
    PlanePosition, SpriteArtBase, SpriteClip, SpriteColours, SpriteContribution, SpriteFrameInputs,
    SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePriority, SpriteSize,
    contribution,
};
use render::{OwnerSets, SpriteSet};
use serde::{Deserialize, Serialize};
use types::{Facing, Flip, Pair, Parity, PushFrames};
use vector_file::NonEmpty;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    placing: Placing,
    pieces: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenPiece {
    signed: [i16; 2],
    plane: [u16; 2],
    look: SpriteLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Example {
    Projected,
    Wrap,
    Empty,
    Malformed,
    LateRefusal,
    Stray,
    MissingStep,
    Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Refusal {
    Pieces,
    StrayWrite,
    SamusBody,
    PastTheReach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Opportunity {
    None,
    Ordinary,
    Flicker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum GivenArt {
    Unread,
    Unavailable,
    MissingLook,
    EmptyUpper,
    OversizedUpper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Missing {
    SelectedFigure,
    SelectedStep,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
enum AssetSize {
    Small,
    Large,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RawLook {
    tile: u16,
    palette: u8,
    size: AssetSize,
    priority: u8,
    flip: Flip,
}

#[derive(Serialize)]
struct RawPiece {
    position: Pair<i32>,
    style: RawLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AppendVector {
    id: String,
    example: Example,
    entries: Vec<String>,
    start: Option<u16>,
    centre: Option<[u16; 2]>,
    pivot: Option<[u16; 2]>,
    view: Option<[i16; 2]>,
    layer_origin: Option<[u16; 2]>,
    picture: Option<StepPicture>,
    projected: Option<[i64; 2]>,
    art_origin: Option<[i16; 2]>,
    writes: Option<Vec<WrittenPiece>>,
    groups: Option<Vec<Group>>,
    raw_look: Option<RawLook>,
    normalized_look: Option<SpriteLook>,
    first_lower_settings: Option<u8>,
    cases: Option<NonEmpty<Case>>,
    refusal: Option<Refusal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    opportunity: Option<Opportunity>,
    art: Option<GivenArt>,
    group_counts: Option<Vec<usize>>,
    refusal: Option<Refusal>,
    missing: Option<Missing>,
}

const ENTRY: &str = "OrdinaryBodyAppends";

fn read() -> crate::VectorFile {
    vector_file::load("samus-appearance").expect("expected the ordinary append vectors to read")
}

const fn figure() -> Figure {
    Figure {
        pose: Pose {
            body: Body::Upright,
            action: Action::Still,
            facing: Facing::Right,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        sprite: Sprite::Plain,
    }
}

const LOOK: BodyLook = BodyLook {
    figure: figure(),
    step: Step(0),
};

struct MountedAt {
    look: BodyLook,
    frame: MountedFrame,
}

struct Art(Option<MountedAt>);

impl Art {
    fn at(look: BodyLook, picture: StepPicture) -> Self {
        Self(Some(MountedAt {
            look,
            frame: MountedFrame {
                picture: Some(picture),
                tiles: None,
            },
        }))
    }
}

impl Art {
    fn mounted_frame(&self, look: BodyLook) -> Option<&MountedFrame> {
        match &self.0 {
            Some(mounted) if mounted.look == look => Some(&mounted.frame),
            _ => None,
        }
    }
}

const fn point([x, y]: [u16; 2]) -> Pair<Wrapping<u16>> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

const PLAIN_STYLE: SpriteLook = SpriteLook {
    picture: SpritePicture::from_wrapped(1),
    colour_row: SpriteSet::FIRST,
    priority: SpritePriority::BEHIND_ALL,
    size: SpriteSize::Small,
    flip: Flip::None,
};

const CHEST: ChestPiece = ChestPiece {
    left: 0,
    up: 0,
    tile: PLAIN_STYLE.picture,
    palette: PLAIN_STYLE.colour_row,
    priority: PLAIN_STYLE.priority,
    flip: Flip::None,
};

const fn plain_piece(style: SpriteLook) -> BodyPiece {
    BodyObject {
        position: Pair { x: 0, y: 0 },
        style,
    }
}

fn plain_map(count: usize, size: SpriteSize) -> Vec<BodyPiece> {
    std::iter::repeat_n(
        plain_piece(SpriteLook {
            size,
            ..PLAIN_STYLE
        }),
        count,
    )
    .collect()
}

const fn picture(
    upper: Option<Vec<BodyPiece>>,
    chest: Option<ChestPiece>,
    lower: Option<Vec<BodyPiece>>,
) -> StepPicture {
    StepPicture {
        displacement: ArtDisplacement(0),
        upper,
        chest,
        lower,
    }
}

fn flat_drawing() -> BodyDrawing {
    BodyDrawing {
        look: LOOK,
        centre: point([100, 100]),
        layer_origin: point([0, 0]),
        rotating: None,
    }
}

fn resolved(drawing: &BodyDrawing, step: StepPicture) -> Vec<BodyDraw> {
    drawing
        .picture(Art::at(LOOK, step).mounted_frame(drawing.look))
        .expect("expected the selected step picture")
}

fn shape(draws: &[BodyDraw]) -> Vec<Group> {
    draws
        .iter()
        .map(|draw| Group {
            placing: draw.placing,
            pieces: draw.pieces.len(),
        })
        .collect()
}

fn checked_group(draw: &BodyDraw) -> player::appearance::BodySpriteGroup {
    let group = draw
        .sprite_group()
        .expect("expected a figure for the group");
    let request = group.request();
    assert_eq!(request.layer, SpriteLayer::Samus);
    assert_eq!(request.place, Pair { x: 0, y: 0 });
    assert_eq!(request.clip, SpriteClip::Wraps);
    assert_eq!(request.colours, SpriteColours::Own);
    assert_eq!(request.art_base, SpriteArtBase::ZERO);
    assert_eq!(request.window, None);
    assert_eq!(request.placing, draw.placing);
    assert_eq!(request.figure.pieces().len(), draw.pieces.len());
    group
}

fn appended(draws: &[BodyDraw], start: u16) -> SpriteContribution {
    let groups = Vec::from_iter(draws.iter().map(checked_group));
    let requests = Vec::from_iter(
        groups
            .iter()
            .map(player::appearance::BodySpriteGroup::request),
    );
    let order = SpriteFrameOrder::only(SpriteLayer::Samus);
    let sets = OwnerSets {
        beam: SpriteSet::FIRST,
        suit: SpriteSet::FIRST,
        flashing: SpriteSet::FIRST,
        common: SpriteSet::FIRST,
        actors_by_number: Vec::new(),
    };
    contribution(
        SpriteFrameInputs {
            rules: Rules::REFERENCE,
            sets: &sets,
        },
        &order,
        SlotsUsed::restore(Rules::REFERENCE, start).unwrap(),
        &requests,
    )
    .expect("expected the contribution to be placed")
}

impl AppendVector {
    fn projected_drawing(&self) -> BodyDrawing {
        let [diagonal, cross] = self.view.unwrap();
        BodyDrawing {
            look: LOOK,
            centre: point(self.centre.unwrap()),
            layer_origin: point(self.layer_origin.unwrap()),
            rotating: Some(RotatingView {
                pivot: point(self.pivot.unwrap()),
                view: ShaftView { diagonal, cross },
            }),
        }
    }
}

fn widened([x, y]: [u16; 2]) -> Pair<i64> {
    Pair {
        x: i64::from(x),
        y: i64::from(y),
    }
}

fn from_origin([origin_x, origin_y]: [i16; 2], piece: &BodyPiece) -> [i32; 2] {
    [
        i32::from(origin_x).strict_add(piece.position.x),
        i32::from(origin_y).strict_add(piece.position.y),
    ]
}

fn check_offsets(id: &str, origin: [i16; 2], draw: &BodyDraw, parts: &[BodyPiece]) {
    let actual = draw
        .pieces
        .iter()
        .map(|piece| [i32::from(piece.position.x), i32::from(piece.position.y)]);
    let from_origin = parts.iter().map(|piece| from_origin(origin, piece));
    assert_eq!(
        Vec::from_iter(actual),
        Vec::from_iter(from_origin),
        "{id}: each map piece is at the art origin plus its offset"
    );
}

#[derive(Debug, PartialEq, Eq)]
struct WrittenObject {
    plane: [u16; 2],
    look: SpriteLook,
}

fn written(piece: &render::sprite::SpritePlacedPiece) -> WrittenObject {
    let PlanePosition { column, row } = piece.decoded.encoded_position();
    WrittenObject {
        plane: [column, u16::from(row)],
        look: piece.look,
    }
}

fn check_signed(vector: &AppendVector, draws: &[BodyDraw]) {
    let id = &vector.id;
    let expected = vector.writes.as_ref().unwrap();
    let signed = Vec::from_iter(
        draws
            .iter()
            .flat_map(|draw| &draw.pieces)
            .map(|piece| [piece.position.x, piece.position.y]),
    );
    assert_eq!(
        signed,
        expected
            .iter()
            .map(|piece| piece.signed)
            .collect::<Vec<_>>(),
        "{id}: her signed screen positions"
    );
}

fn check_writes(vector: &AppendVector, draws: &[BodyDraw]) {
    let id = &vector.id;
    let expected = vector.writes.as_ref().unwrap();
    let placed = appended(draws, vector.start.unwrap()).writes;
    let actual = Vec::from_iter(placed.iter().map(written));
    let written: Vec<WrittenObject> = expected
        .iter()
        .map(|piece| WrittenObject {
            plane: piece.plane,
            look: piece.look,
        })
        .collect();
    assert_eq!(actual, written, "{id}: positions and looks");
    let modes: Vec<Placing> = placed.iter().map(|piece| piece.mode).collect();
    assert_eq!(
        modes,
        [
            Placing::Wrapping,
            Placing::Wrapping,
            Placing::Lone,
            Placing::Wrapping
        ],
        "{id}: each piece's drawing mode"
    );
}

fn check_projected(vector: &AppendVector) {
    let id = &vector.id;
    let drawing = vector.projected_drawing();
    let rotating = drawing.rotating.unwrap();
    let [x, y] = vector.projected.unwrap();
    assert_eq!(
        rotating.view.project(
            widened(vector.centre.unwrap()),
            widened(vector.pivot.unwrap())
        ),
        Pair { x, y },
        "{id}: the projected room centre"
    );
    let step = vector.picture.as_ref().unwrap();
    let draws = resolved(&drawing, step.clone());
    assert_eq!(
        shape(&draws),
        *vector.groups.as_ref().unwrap(),
        "{id}: the groups in order"
    );
    check_signed(vector, &draws);
    let origin = vector.art_origin.unwrap();
    let [upper, _, lower] = draws.first_chunk::<3>().unwrap();
    let StepPicture {
        upper: authored_upper,
        lower: authored_lower,
        ..
    } = step;
    let upper_art = authored_upper.as_ref().unwrap();
    let lower_art = authored_lower.as_ref().unwrap();
    check_offsets(id, origin, upper, upper_art);
    check_offsets(id, origin, lower, lower_art);
    check_writes(vector, &draws);
}

fn check_shape(vector: &AppendVector, step: StepPicture) -> Vec<BodyDraw> {
    let draws = resolved(&flat_drawing(), step);
    assert_eq!(
        shape(&draws),
        *vector.groups.as_ref().unwrap(),
        "{}: the groups in order",
        vector.id
    );
    draws
}

fn check_wrap(vector: &AppendVector, projected: &AppendVector) {
    let _ = check_shape(vector, projected.picture.clone().unwrap());
}

const fn hidden() -> OrdinaryBodyDraw {
    OrdinaryBodyDraw {
        protection_while_drawn: ProtectionFrames::new(1).unwrap(),
        push_time: PushFrames::NONE,
        timed_special_colour: TimedSpecialColour::Inactive,
        finished_frame_parity: Parity::Odd,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum EmptyCase {
    Known,
    Unknown,
}

fn check_empty(vector: &AppendVector) {
    let id = &vector.id;
    for case in vector.cases.as_ref().unwrap() {
        let opportunity = case.opportunity.unwrap();
        let art = case.art.unwrap();
        assert_eq!(
            check_empty_case(vector, opportunity, art),
            EmptyCase::Known,
            "{id}: unknown case ({opportunity:?}, {art:?})"
        );
    }
}

fn check_empty_case(vector: &AppendVector, opportunity: Opportunity, art: GivenArt) -> EmptyCase {
    let id = &vector.id;
    match (opportunity, art) {
        (Opportunity::None, GivenArt::Unread) | (Opportunity::Ordinary, GivenArt::Unavailable) => {
            EmptyCase::Known
        }
        (Opportunity::Flicker, GivenArt::MissingLook) => {
            assert_eq!(
                Some(hidden()).filter(|draw| draw.is_body_drawn()),
                None,
                "{id}: the flicker hides her body"
            );
            assert_eq!(
                flat_drawing().picture(Art(None).mounted_frame(LOOK)),
                Err(MissingLook(LOOK)),
                "{id}: a hidden body must not read the missing look"
            );
            EmptyCase::Known
        }
        (Opportunity::Ordinary, GivenArt::EmptyUpper) => {
            let draws = resolved(&flat_drawing(), picture(Some(Vec::new()), None, None));
            assert_eq!(
                shape(&draws),
                Vec::from([Group {
                    placing: Placing::Wrapping,
                    pieces: 0
                }]),
                "{id}: an empty upper map is one empty wrapping group"
            );
            let start = vector.start.unwrap();
            let appended = appended(&draws, start);
            assert_eq!(appended.writes.len(), 0, "{id}: an empty map takes no slot");
            assert_eq!(appended.next().count(), start, "{id}: the cursor stays");
            EmptyCase::Known
        }
        _ => EmptyCase::Unknown,
    }
}

fn check_malformed(vector: &AppendVector) {
    let id = &vector.id;
    let encoded = toml::to_string(&RawPiece {
        position: Pair { x: 0, y: 0 },
        style: vector.raw_look.unwrap(),
    })
    .unwrap();
    assert!(
        toml::from_str::<BodyPiece>(&encoded).is_err(),
        "{id}: malformed art is rejected at decode"
    );
    let normalized = vector.normalized_look.unwrap();
    let draws = resolved(
        &flat_drawing(),
        picture(Some(Vec::from([plain_piece(normalized)])), None, None),
    );
    let group = draws.first().and_then(BodyDraw::sprite_group).unwrap();
    assert_eq!(
        group
            .request()
            .figure
            .pieces()
            .first()
            .map(|piece| piece.look),
        vector.normalized_look,
        "{id}: admitted art preserves the observed look"
    );
    check_oversized_upper(vector);
}

fn check_oversized_upper(vector: &AppendVector) {
    let id = &vector.id;
    for case in vector.cases.as_ref().unwrap() {
        assert_eq!(case.art, Some(GivenArt::OversizedUpper));
        assert_eq!(case.refusal, Some(Refusal::Pieces));
        let counts = case.group_counts.as_deref().unwrap();
        assert_eq!(counts.len(), 1, "{id}: expected one group");
        let &[count] = counts.as_array().expect("one group");
        let resolved_draws = resolved(
            &flat_drawing(),
            picture(Some(plain_map(count, SpriteSize::Small)), None, None),
        );
        assert_eq!(
            resolved_draws
                .first()
                .expect("a resolved draw")
                .sprite_group(),
            None,
            "{id}: an oversized group has no figure"
        );
    }
}

fn group_shape<const GROUPS: usize>(vector: &AppendVector) -> &[Group; GROUPS] {
    let groups = vector.groups.as_deref().map(<[Group]>::len);
    assert_eq!(
        groups,
        Some(GROUPS),
        "{}: unexpected group shape",
        vector.id
    );
    vector
        .groups
        .as_deref()
        .and_then(<[Group]>::as_array)
        .expect("a group shape")
}

fn check_late_refusal(vector: &AppendVector) {
    let id = &vector.id;
    assert_eq!(vector.refusal, Some(Refusal::Pieces));
    let [upper_shape, _chest, lower_shape] = group_shape(vector);
    let draws = check_shape(
        vector,
        picture(
            Some(plain_map(upper_shape.pieces, SpriteSize::Small)),
            Some(CHEST),
            Some(plain_map(lower_shape.pieces, SpriteSize::Small)),
        ),
    );
    assert_eq!(draws.len(), 3, "{id}: expected three groups");
    let [upper, chest, lower] = draws.as_array().expect("three groups");
    assert_ne!(upper.sprite_group(), None, "{id}: upper resolves");
    assert_ne!(chest.sprite_group(), None, "{id}: chest resolves");
    assert_eq!(
        lower.sprite_group(),
        None,
        "{id}: oversized lower is refused"
    );
    let _ = appended(draws.get(..2).expect("two draws"), vector.start.unwrap());
}

fn check_stray(vector: &AppendVector) {
    let id = &vector.id;
    assert_eq!(vector.refusal, Some(Refusal::StrayWrite));
    let [_chest, lower_shape] = group_shape(vector);
    let draws = check_shape(
        vector,
        picture(
            None,
            Some(CHEST),
            Some(plain_map(lower_shape.pieces, SpriteSize::Large)),
        ),
    );
    let placed = appended(&draws, vector.start.unwrap()).writes;
    let first_lower = placed.get(1).copied().expect("a first lower write");
    let settings = u8::from(first_lower.decoded.encoded_position().column >= 256)
        | (u8::from(first_lower.look.size == SpriteSize::Large) << 1);
    assert_eq!(
        Some(settings),
        vector.first_lower_settings,
        "{id}: the first lower piece's column half and size"
    );
}

fn check_missing_step(vector: &AppendVector) {
    let id = &vector.id;
    let step = picture(Some(plain_map(1, SpriteSize::Small)), None, None);
    for case in vector.cases.as_ref().unwrap() {
        assert_eq!(case.refusal, Some(Refusal::SamusBody));
        let other = match case.missing.unwrap() {
            Missing::SelectedFigure => BodyLook {
                figure: Figure {
                    sprite: Sprite::ScrewAttack,
                    ..figure()
                },
                ..LOOK
            },
            Missing::SelectedStep => BodyLook {
                step: Step(1),
                ..LOOK
            },
        };
        assert_eq!(
            flat_drawing().picture(Art::at(other, step.clone()).mounted_frame(LOOK)),
            Err(MissingLook(LOOK)),
            "{id}: the selected look resolves before any sprite work"
        );
    }
}

fn check_reach(vector: &AppendVector) {
    assert_eq!(vector.refusal, Some(Refusal::PastTheReach));
    let [_chest, lower_shape] = group_shape(vector);
    let _ = check_shape(
        vector,
        picture(
            None,
            Some(CHEST),
            Some(plain_map(lower_shape.pieces, SpriteSize::Small)),
        ),
    );
}

#[test]
fn every_ordinary_append_vector_passes() {
    let file = read();
    let projected: Vec<&AppendVector> = file
        .append
        .iter()
        .filter(|case| case.example == Example::Projected)
        .collect();
    let &[only] = projected
        .as_array()
        .expect("the wrap case shares exactly one projected picture");
    for vector in &file.append {
        assert_eq!(vector.entries, [ENTRY], "{}: its entries", vector.id);
        match vector.example {
            Example::Projected => check_projected(vector),
            Example::Wrap => check_wrap(vector, only),
            Example::Empty => check_empty(vector),
            Example::Malformed => check_malformed(vector),
            Example::LateRefusal => check_late_refusal(vector),
            Example::Stray => check_stray(vector),
            Example::MissingStep => check_missing_step(vector),
            Example::Reach => check_reach(vector),
        }
    }
}
