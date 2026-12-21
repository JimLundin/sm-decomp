#![cfg(test)]

use core::num::Wrapping;

use player::appearance::{
    ArtDisplacement, BodyContent, BodyDraw, BodyDrawing, BodyLook, BodyObject, BodyPiece,
    ChestPiece, Figure, MissingLook, MountedFrame, ObjectSize, ObjectStyle, OrdinaryBodyDraw,
    RotatingView, ShaftView, Step, StepPicture, TimedSpecialColour,
};
use player::health::ProtectionFrames;
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use render::budget::{Placing, Rules, SlotsUsed};
use render::sprite::{
    SpriteArtBase, SpriteClip, SpriteColourRow, SpriteColours, SpriteContribution,
    SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePriority, SpriteSize,
    contribution,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use types::{Facing, Flip, Pair, Parity, PushFrames};

#[derive(Deserialize)]
struct VectorFile {
    append: Vec<AppendVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Size {
    Small,
    Large,
}

#[derive(Clone, Copy, Deserialize)]
struct Look(u16, u16, u16, Flip);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendVector {
    id: String,
    entries: Vec<String>,
    start: Option<u16>,
    centre: Option<[u16; 2]>,
    pivot: Option<[u16; 2]>,
    view: Option<[i16; 2]>,
    layer_origin: Option<[u16; 2]>,
    displacement: Option<i32>,
    projected: Option<[i64; 2]>,
    art_origin: Option<[i16; 2]>,
    upper_offsets: Option<Vec<[i32; 2]>>,
    chest_offset: Option<[i32; 2]>,
    lower_offsets: Option<Vec<[i32; 2]>>,
    signed_positions: Option<Vec<[i16; 2]>>,
    plane_positions: Option<Vec<[u16; 2]>>,
    groups: Option<Vec<Placing>>,
    group_counts: Option<Vec<usize>>,
    sizes: Option<Vec<Size>>,
    looks: Option<Vec<Look>>,
    raw_look: Option<Look>,
    normalized_look: Option<Look>,
    first_lower_settings: Option<u8>,
    cases: Option<Vec<Case>>,
    refusal: Option<String>,
    #[serde(rename = "existing_settings")]
    _existing_settings: Option<IgnoredAny>,
    #[serde(rename = "introduced_settings")]
    _introduced_settings: Option<IgnoredAny>,
    #[serde(rename = "final_settings")]
    _final_settings: Option<IgnoredAny>,
    #[serde(rename = "low")]
    _low: Option<IgnoredAny>,
    #[serde(rename = "slots")]
    _slots: Option<IgnoredAny>,
    #[serde(rename = "span")]
    _span: Option<IgnoredAny>,
    #[serde(rename = "cleanup_on_publish")]
    _cleanup_on_publish: Option<IgnoredAny>,
    #[serde(rename = "attributes_byte")]
    _attributes_byte: Option<IgnoredAny>,
    #[serde(rename = "written_slots")]
    _written_slots: Option<IgnoredAny>,
    #[serde(rename = "next")]
    _next: Option<IgnoredAny>,
    #[serde(rename = "before_settings")]
    _before_settings: Option<IgnoredAny>,
    #[serde(rename = "after_settings")]
    _after_settings: Option<IgnoredAny>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PictureAccess {
    Unread,
    Opened,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    opportunity: Option<String>,
    art: Option<String>,
    group_counts: Option<Vec<usize>>,
    refusal: Option<String>,
    missing: Option<String>,
    #[serde(rename = "opens_picture")]
    _opens_picture: Option<PictureAccess>,
    #[serde(rename = "span")]
    _span: Option<IgnoredAny>,
    #[serde(rename = "next")]
    _next: Option<IgnoredAny>,
}

const ENTRY: &str = "OrdinaryBodyAppends";

fn read() -> VectorFile {
    toml::from_str(&vector_file::read("samus-appearance").unwrap())
        .expect("expected the ordinary append vectors to read")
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

struct Art(Option<(BodyLook, MountedFrame)>);

impl Art {
    fn at(look: BodyLook, picture: StepPicture) -> Self {
        Self(Some((
            look,
            MountedFrame {
                picture: Some(picture),
                tiles: None,
            },
        )))
    }
}

impl BodyContent for Art {
    fn mounted_frame(&self, look: &BodyLook) -> Option<&MountedFrame> {
        self.0
            .as_ref()
            .filter(|(given, _)| given == look)
            .map(|(_, frame)| frame)
    }

    fn half_height(&self, _: &Figure) -> Option<u16> {
        None
    }
}

const fn point([x, y]: [u16; 2]) -> Pair<Wrapping<u16>> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

fn style(Look(picture, palette, priority, flip): Look, size: Size) -> ObjectStyle {
    ObjectStyle {
        tile: picture,
        palette: u8::try_from(palette).unwrap(),
        size: match size {
            Size::Small => ObjectSize::Small,
            Size::Large => ObjectSize::Large,
        },
        priority: u8::try_from(priority).unwrap(),
        flip,
    }
}

fn sprite_look(Look(picture, palette, priority, flip): Look, size: Size) -> SpriteLook {
    SpriteLook {
        size: match size {
            Size::Small => SpriteSize::Small,
            Size::Large => SpriteSize::Large,
        },
        picture: SpritePicture::new(picture).unwrap(),
        colour_row: SpriteColourRow::new(u8::try_from(palette).unwrap()).unwrap(),
        priority: SpritePriority::new(u8::try_from(priority).unwrap()).unwrap(),
        flip,
    }
}

fn map_piece([x, y]: [i32; 2], look: Look, size: Size) -> BodyPiece {
    BodyObject {
        position: Pair { x, y },
        style: style(look, size),
    }
}

fn chest([left, up]: [i32; 2], Look(picture, palette, priority, flip): Look) -> ChestPiece {
    ChestPiece {
        left,
        up,
        tile: picture,
        palette: u8::try_from(palette).unwrap(),
        priority: u8::try_from(priority).unwrap(),
        flip,
    }
}

fn map_pieces(
    offsets: &[[i32; 2]],
    styles: &mut impl Iterator<Item = (Look, Size)>,
) -> Vec<BodyPiece> {
    offsets
        .iter()
        .zip(styles)
        .map(|(offset, (look, size))| map_piece(*offset, look, size))
        .collect()
}

const PLAIN_LOOK: Look = Look(1, 0, 0, Flip::None);

fn plain_map(count: usize, size: Size) -> Vec<BodyPiece> {
    vec![map_piece([0, 0], PLAIN_LOOK, size); count]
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
        .picture(&Art::at(LOOK, step))
        .expect("expected the selected step picture")
}

fn shape(draws: &[BodyDraw]) -> (Vec<Placing>, Vec<usize>) {
    draws
        .iter()
        .map(|draw| (draw.placing, draw.pieces.len()))
        .unzip()
}

fn appended(draws: &[BodyDraw], start: u16) -> SpriteContribution {
    let groups: Vec<_> = draws
        .iter()
        .map(|draw| {
            draw.sprite_group()
                .expect("expected a figure for the group")
        })
        .collect();
    let requests: Vec<_> = groups.iter().map(|group| group.request()).collect();
    for (request, draw) in requests.iter().zip(draws) {
        assert_eq!(request.layer, SpriteLayer::Samus);
        assert_eq!(request.place, Pair { x: 0, y: 0 });
        assert_eq!(request.clip, SpriteClip::Wraps);
        assert_eq!(request.colours, SpriteColours::Own);
        assert_eq!(request.art_base, SpriteArtBase::ZERO);
        assert_eq!(request.window, None);
        assert_eq!(request.placing, draw.placing);
        assert_eq!(request.figure.pieces().len(), draw.pieces.len());
    }
    let order = SpriteFrameOrder::only(SpriteLayer::Samus);
    contribution(Rules::REFERENCE, &order, SlotsUsed(start), &requests)
        .expect("expected the contribution to be placed")
}

struct Projected<'v> {
    vector: &'v AppendVector,
}

impl Projected<'_> {
    fn sizes(&self) -> &[Size] {
        self.vector.sizes.as_deref().unwrap()
    }

    fn looks(&self) -> &[Look] {
        self.vector.looks.as_deref().unwrap()
    }

    fn step(&self) -> StepPicture {
        let vector = self.vector;
        let (sizes, looks) = (self.sizes(), self.looks());
        let upper = vector.upper_offsets.as_deref().unwrap();
        let lower = vector.lower_offsets.as_deref().unwrap();
        let mut styles = looks.iter().copied().zip(sizes.iter().copied());
        let upper = map_pieces(upper, &mut styles);
        let (chest_look, chest_size) = styles.next().unwrap();
        assert_eq!(chest_size, Size::Small, "the chest piece is small");
        let lower = map_pieces(lower, &mut styles);
        StepPicture {
            displacement: ArtDisplacement(vector.displacement.unwrap()),
            upper: Some(upper),
            chest: Some(chest(vector.chest_offset.unwrap(), chest_look)),
            lower: Some(lower),
        }
    }

    fn drawing(&self) -> BodyDrawing {
        let vector = self.vector;
        let [diagonal, cross] = vector.view.unwrap();
        BodyDrawing {
            look: LOOK,
            centre: point(vector.centre.unwrap()),
            layer_origin: point(vector.layer_origin.unwrap()),
            rotating: Some(RotatingView {
                pivot: point(vector.pivot.unwrap()),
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

fn check_projected(vector: &AppendVector) {
    let id = &vector.id;
    let projected = Projected { vector };
    let drawing = projected.drawing();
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
    let draws = resolved(&drawing, projected.step());
    assert_eq!(
        shape(&draws),
        (
            vector.groups.clone().unwrap(),
            vector.group_counts.clone().unwrap()
        ),
        "{id}: the groups in order"
    );
    let signed: Vec<[i16; 2]> = draws
        .iter()
        .flat_map(|draw| &draw.pieces)
        .map(|piece| [piece.position.x, piece.position.y])
        .collect();
    assert_eq!(
        &signed,
        vector.signed_positions.as_ref().unwrap(),
        "{id}: her signed screen positions"
    );
    let [origin_x, origin_y] = vector.art_origin.unwrap();
    let maps = [
        (&draws[0], vector.upper_offsets.as_ref().unwrap()),
        (&draws[2], vector.lower_offsets.as_ref().unwrap()),
    ];
    for (draw, offsets) in maps {
        for (piece, [dx, dy]) in draw.pieces.iter().zip(offsets) {
            assert_eq!(
                [
                    i32::from(piece.position.x).strict_sub(*dx),
                    i32::from(piece.position.y).strict_sub(*dy)
                ],
                [i32::from(origin_x), i32::from(origin_y)],
                "{id}: a map piece sits at the art origin plus its offset"
            );
        }
    }
    let placed = appended(&draws, vector.start.unwrap()).writes;
    let plane: Vec<[u16; 2]> = placed
        .iter()
        .map(|piece| {
            let (column, row) = piece.decoded.encoded_position();
            [column, u16::from(row)]
        })
        .collect();
    assert_eq!(
        &plane,
        vector.plane_positions.as_ref().unwrap(),
        "{id}: the plane positions"
    );
    let looks: Vec<SpriteLook> = projected
        .looks()
        .iter()
        .zip(projected.sizes())
        .map(|(look, size)| sprite_look(*look, *size))
        .collect();
    let placed_looks: Vec<SpriteLook> = placed.iter().map(|piece| piece.look).collect();
    assert_eq!(placed_looks, looks, "{id}: each piece's look and size");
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

fn check_shape(vector: &AppendVector, step: StepPicture) -> Vec<BodyDraw> {
    let draws = resolved(&flat_drawing(), step);
    assert_eq!(
        shape(&draws),
        (
            vector.groups.clone().unwrap(),
            vector.group_counts.clone().unwrap()
        ),
        "{}: the groups in order",
        vector.id
    );
    draws
}

fn check_wrap(vector: &AppendVector, projected: &AppendVector) {
    let fight = Projected { vector: projected };
    check_shape(vector, fight.step());
}

const fn hidden() -> OrdinaryBodyDraw {
    OrdinaryBodyDraw {
        protection_while_drawn: ProtectionFrames::new(1).unwrap(),
        push_time: PushFrames::NONE,
        timed_special_colour: TimedSpecialColour::Inactive,
        finished_frame_parity: Parity::Odd,
    }
}

fn check_empty(vector: &AppendVector) {
    let id = &vector.id;
    for case in vector.cases.as_ref().unwrap() {
        let opportunity = case.opportunity.as_deref().unwrap();
        match (opportunity, case.art.as_deref().unwrap()) {
            ("None", "Unread") | ("Ordinary", "Unavailable") => {}
            ("Flicker", "MissingLook") => {
                assert!(!hidden().body_drawn(), "{id}: the flicker hides her body");
                assert_eq!(
                    flat_drawing().picture(&Art(None)),
                    Err(MissingLook(LOOK)),
                    "{id}: a hidden body must not read the missing look"
                );
            }
            ("Ordinary", "EmptyUpperAbsentOthers") => {
                let draws = resolved(&flat_drawing(), picture(Some(Vec::new()), None, None));
                assert_eq!(
                    shape(&draws),
                    (vec![Placing::Wrapping], vec![0]),
                    "{id}: an empty upper map is one empty wrapping group"
                );
                let start = vector.start.unwrap();
                let appended = appended(&draws, start);
                assert!(
                    appended.writes.is_empty(),
                    "{id}: an empty map takes no slot"
                );
                assert_eq!(appended.next, SlotsUsed(start), "{id}: the cursor stays");
            }
            other => panic!("{id}: unknown case {other:?}"),
        }
    }
}

fn check_malformed(vector: &AppendVector) {
    let id = &vector.id;
    let raw = vector.raw_look.unwrap();
    let draws = resolved(
        &flat_drawing(),
        picture(Some(vec![map_piece([0, 0], raw, Size::Small)]), None, None),
    );
    let group = draws[0].sprite_group().unwrap();
    assert_eq!(
        group.request().figure.pieces()[0].look,
        sprite_look(vector.normalized_look.unwrap(), Size::Small),
        "{id}: the content look taken modulo its ranges"
    );
    for case in vector.cases.as_ref().unwrap() {
        assert_eq!(case.art.as_deref(), Some("OversizedUpper"));
        assert_eq!(case.refusal.as_deref(), Some("Pieces"));
        let [count] = case.group_counts.as_deref().unwrap() else {
            panic!("{id}: expected one group");
        };
        let draws = resolved(
            &flat_drawing(),
            picture(Some(plain_map(*count, Size::Small)), None, None),
        );
        assert_eq!(
            draws[0].sprite_group(),
            None,
            "{id}: an oversized group has no figure"
        );
    }
}

fn check_late_refusal(vector: &AppendVector) {
    let id = &vector.id;
    assert_eq!(vector.refusal.as_deref(), Some("Pieces"));
    let counts = vector.group_counts.as_deref().unwrap();
    let draws = check_shape(
        vector,
        picture(
            Some(plain_map(counts[0], Size::Small)),
            Some(chest([0, 0], PLAIN_LOOK)),
            Some(plain_map(counts[2], Size::Small)),
        ),
    );
    let [upper, chest, lower] = draws.as_slice() else {
        panic!("{id}: expected three groups");
    };
    assert!(upper.sprite_group().is_some(), "{id}: upper resolves");
    assert!(chest.sprite_group().is_some(), "{id}: chest resolves");
    assert!(
        lower.sprite_group().is_none(),
        "{id}: oversized lower is refused"
    );
    appended(&draws[..2], vector.start.unwrap());
}

fn check_stray(vector: &AppendVector) {
    let id = &vector.id;
    assert_eq!(vector.refusal.as_deref(), Some("StrayWrite"));
    let counts = vector.group_counts.as_deref().unwrap();
    let draws = check_shape(
        vector,
        picture(
            None,
            Some(chest([0, 0], PLAIN_LOOK)),
            Some(plain_map(counts[1], Size::Large)),
        ),
    );
    let placed = appended(&draws, vector.start.unwrap()).writes;
    let first_lower = placed[1];
    let settings = u8::from(first_lower.decoded.encoded_position().0 >= 256)
        | (u8::from(first_lower.look.size == SpriteSize::Large) << 1);
    assert_eq!(
        Some(settings),
        vector.first_lower_settings,
        "{id}: the first lower piece's column half and size"
    );
}

fn check_missing_step(vector: &AppendVector) {
    let id = &vector.id;
    let step = picture(Some(plain_map(1, Size::Small)), None, None);
    for case in vector.cases.as_ref().unwrap() {
        assert_eq!(case.refusal.as_deref(), Some("SamusBody"));
        let other = match case.missing.as_deref().unwrap() {
            "SelectedFigure" => BodyLook {
                figure: Figure {
                    sprite: Sprite::ScrewAttack,
                    ..figure()
                },
                ..LOOK
            },
            "SelectedStep" => BodyLook {
                step: Step(1),
                ..LOOK
            },
            missing => panic!("{id}: unknown missing part {missing}"),
        };
        assert_eq!(
            flat_drawing().picture(&Art::at(other, step.clone())),
            Err(MissingLook(LOOK)),
            "{id}: the selected look resolves before any sprite work"
        );
    }
}

fn check_reach(vector: &AppendVector) {
    assert_eq!(vector.refusal.as_deref(), Some("PastTheReach"));
    let counts = vector.group_counts.as_deref().unwrap();
    check_shape(
        vector,
        picture(
            None,
            Some(chest([0, 0], PLAIN_LOOK)),
            Some(plain_map(counts[1], Size::Small)),
        ),
    );
}

#[expect(
    clippy::print_stdout,
    reason = "report how many ordinary append vectors ran"
)]
fn report(count: usize) {
    println!("{count} ordinary append vectors passed");
}

#[test]
fn every_ordinary_append_vector_passes() {
    let file = read();
    let projected = file
        .append
        .iter()
        .find(|vector| vector.id == "C-ordinary-append-projected")
        .expect("expected the projected vector");
    for vector in &file.append {
        assert_eq!(vector.entries, [ENTRY], "{}: its entries", vector.id);
        match vector.id.as_str() {
            "C-ordinary-append-projected" => check_projected(vector),
            "C-ordinary-append-wrap" => check_wrap(vector, projected),
            "C-ordinary-append-empty" => check_empty(vector),
            "C-ordinary-append-malformed" => check_malformed(vector),
            "C-ordinary-append-late-refusal" => check_late_refusal(vector),
            "C-ordinary-append-stray" => check_stray(vector),
            "C-ordinary-append-missing-step" => check_missing_step(vector),
            "C-ordinary-append-reach" => check_reach(vector),
            other => panic!("unknown ordinary append vector {other}"),
        }
    }
    report(file.append.len());
}
