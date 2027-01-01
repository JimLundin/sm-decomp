use super::population::{PALETTE_OWNERS, sprite_sets};
use actors::bosses::ridley::Drawn;
use actors::bosses::ridley::art::{BodyPart, PictureFigure, RidleyArt, WingFigures};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::fight::WingBeat;
use actors::bosses::ridley::fight::picture::{
    FightColours, FightParts, FightPictureStage, TailIntent, TailTipLook, WingIntent,
};
use actors::bosses::ridley::picture::RidleyPictureContent;
use actors::bosses::ridley::picture::{BodyDraw, BodyView};
use actors::bosses::ridley::picture::{BodyShake, BodyShakeFrames, HisPicture, RoomAsDrawn};
use actors::bosses::ridley::roar::RidleyLook;
use actors::door::phase::Phase;
use actors::door::{DoorKind, DoorVariant};
use actors::population::contact::SamusTarget;
use actors::population::roster::{RoomActor, StationActor, StationActors};
use actors::population::rules::Rules;
use actors::shaft::picture::DrawView;
use actors::vent::figures::{VentDrawStyle, VentFigures};
use actors::vent::puff::{PuffFigure, VentFacing};
use actors::vent::{
    MountedVent, MountedVentParticipation, Vent, VentContent, VentPhase, VentSetup, VentSight,
};
use collision::{DoorContact, has_door_overlap, is_wrapped_overlap};
use core::num::Wrapping;
use render::SpriteSet;
use render::budget::{self, Placement, Placing, SlotsUsed, TableSize};
use render::piece::PieceOffset;
use render::sprite::{
    PlanePosition, SpriteActorDepth, SpriteArtBase, SpriteClip, SpriteDrawRequest, SpriteFigure,
    SpriteFrameInputs, SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePiece,
    SpritePlacedPiece, SpritePriority, SpriteRank, SpriteSize, contribution, frame,
};
use serde::Deserialize;
use types::ceres_shaft::ShaftView;
use types::program::Frames;
use types::{ContactBoxOffsets, Flip, Hit, Hitbox, Pair, Px, Side};
use vector_file::NonEmpty;

use super::picture::empty_art;
use crate::vent_fixture::{vent_content, vent_figures};

#[test]
fn admitted_picture_keys_select_their_authored_figures() {
    let art = check_tip_keys();
    for (facing, figures) in [
        (Side::Left, &art.wings.left),
        (Side::Right, &art.wings.right),
    ] {
        for (index, authored) in figures.iter().enumerate() {
            let beat = WingBeat::new(u8::try_from(index).unwrap()).unwrap();
            assert_eq!(
                core::ptr::from_ref(art.figure(PictureFigure::Wings { facing, beat })),
                core::ptr::from_ref(authored)
            );
        }
        assert_eq!(WingBeat::new(u8::try_from(figures.len()).unwrap()), None);
    }
    check_vent_keys();
}

fn check_tip_keys() -> RidleyArt {
    let blank = empty_art();
    let art = RidleyArt {
        tips: core::array::from_fn(point_figure),
        wings: WingFigures {
            left: core::array::from_fn(point_figure),
            right: core::array::from_fn(point_figure),
        },
        ..blank
    };
    for (index, authored) in art.tips.iter().enumerate() {
        let look = TailTipLook::new(u8::try_from(index).unwrap()).unwrap();
        assert_eq!(
            core::ptr::from_ref(art.figure(PictureFigure::Tip(look))),
            core::ptr::from_ref(authored)
        );
    }
    assert_eq!(
        TailTipLook::new(u8::try_from(art.tips.len()).unwrap()),
        None
    );
    art
}

fn check_vent_keys() {
    let blank = vent_figures();
    let vents = VentFigures {
        puffs: blank.puffs.map(|_, _| core::array::from_fn(point_figure)),
        ..blank
    };
    for (facing, puffs) in &vents.puffs {
        for (index, authored) in puffs.iter().enumerate() {
            let look = PuffFigure::new(u8::try_from(index).unwrap().strict_add(1)).unwrap();
            assert_eq!(
                core::ptr::from_ref(vents.puff(facing, look)),
                core::ptr::from_ref(authored)
            );
        }
        let beyond = u8::try_from(puffs.len()).unwrap().strict_add(1);
        assert_eq!(PuffFigure::new(beyond), None);
    }
    assert_eq!(PuffFigure::new(0), None);
}

fn point_figure(index: usize) -> SpriteFigure {
    let x = i16::try_from(index).unwrap();
    let point = ContactBoxOffsets::new(x, 0, x, 0).unwrap();
    SpriteFigure::new(Vec::new(), ::std::vec::Vec::from([point])).unwrap()
}

#[derive(Deserialize)]
pub(crate) struct FigureVector {
    pub id: String,
    pub entries: Vec<String>,
    case: FigureCase,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum FigureCase {
    Steam(SteamVector),
    Door(DoorVector),
    Family(vector_file::EmptyTable),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SteamVector {
    figures: Vec<PuffRow>,
    at: [u16; 2],
    camera: [u16; 2],
    drawing_offset: [i32; 2],
    samus: SamusRow,
    cases: NonEmpty<SteamCase>,
    look_replacement: PuffReplacement,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PuffRow {
    facing: VentFacing,
    index: PuffFigure,
    pieces: Vec<PuffPieceRow>,
    boxes: Vec<ContactBoxOffsets>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SamusRow {
    position: [u16; 2],
    body: [u16; 2],
    protection: u16,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SteamCase {
    facing: VentFacing,
    starting: PuffCursorRow,
    remaining: PuffCursorRow,
    figure: PuffFigure,
    contact: TouchSide,
    hit_count: u8,
    draw: [u16; 3],
}

#[derive(Clone, Deserialize)]
struct PuffCursorRow {
    row: usize,
    hold: Frames,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum TouchSide {
    None,
    Left,
    Right,
}

impl TouchSide {
    const fn of(side: Option<Side>) -> Self {
        match side {
            None => Self::None,
            Some(Side::Left) => Self::Left,
            Some(Side::Right) => Self::Right,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PuffReplacement {
    facing: VentFacing,
    index: PuffFigure,
    pieces: Vec<PuffPieceRow>,
    contact: TouchSide,
    draw: [u16; 3],
}

const ACTOR_DEPTH: SpriteActorDepth = SpriteActorDepth::new(3).unwrap();
const ACTOR_LAYER: SpriteLayer = SpriteLayer::Actors(ACTOR_DEPTH);

pub(super) const VENT_STYLE: VentDrawStyle = VentDrawStyle {
    depth: ACTOR_DEPTH,
    rank: SpriteRank::of::<0>(),
    owner: render::ColourOwner::Common,
    art_base: SpriteArtBase::ZERO,
    placing: Placing::Wrapping,
    clip: SpriteClip::Wraps,
};

pub(crate) fn puff_figures(rows: &[PuffRow]) -> VentFigures {
    let blank = vent_figures();
    VentFigures {
        puffs: blank
            .puffs
            .map(|facing, _| core::array::from_fn(|slot| authored_puff(rows, facing, slot))),
        ..blank
    }
}

fn authored_puff(rows: &[PuffRow], facing: VentFacing, slot: usize) -> SpriteFigure {
    rows.iter()
        .rev()
        .find(|row| row.facing == facing && usize::from(row.index.get()) == slot.strict_add(1))
        .map(|row| SpriteFigure::new(puff_pieces(&row.pieces), row.boxes.clone()).unwrap())
        .unwrap_or(SpriteFigure::EMPTY)
}

#[derive(Deserialize)]
struct PuffPieceRow {
    x: i16,
    y: i8,
    picture: u16,
}

fn puff_pieces(rows: &[PuffPieceRow]) -> Vec<SpritePiece> {
    rows.iter()
        .map(|row| sprite_piece(row.x, row.y, row.picture, SpriteSet::FIRST))
        .collect()
}

const SMALL_SPRITE: SpriteLook = SpriteLook {
    size: SpriteSize::Small,
    picture: SpritePicture::FIRST,
    colour_row: SpriteSet::FIRST,
    priority: SpritePriority::BEHIND_ALL,
    flip: Flip::None,
};

fn sprite_piece(x: i16, y: i8, picture: u16, colour_row: SpriteSet) -> SpritePiece {
    SpritePiece {
        offset: PieceOffset::new(x, y).unwrap(),
        look: SpriteLook {
            picture: SpritePicture::new(picture).unwrap(),
            colour_row,
            ..SMALL_SPRITE
        },
    }
}

pub(super) fn drawn_point(piece: &SpritePlacedPiece) -> [u16; 3] {
    let PlanePosition { column: x, row: y } = piece.decoded.encoded_position();
    [x, u16::from(y), piece.look.picture.get()]
}

impl SteamCase {
    fn is_held_original(&self, replacement: &PuffReplacement) -> bool {
        self.facing == replacement.facing
            && self.starting.row == self.remaining.row
            && self.figure == replacement.index
    }
}

impl SteamVector {
    fn check(&self) {
        let mut content = VentContent {
            figures: puff_figures(&self.figures),
            ..vent_content()
        };
        for case in &self.cases {
            self.check_case(&content, case);
        }
        let replacement = &self.look_replacement;
        let selected = content.figures.puffs[replacement.facing]
            .get_mut(usize::from(replacement.index.get().strict_sub(1)))
            .expect("the replaced puff figure exists");
        let boxes = selected.contact_boxes().to_vec();
        *selected = std::mem::replace(selected, SpriteFigure::EMPTY)
            .with_pieces(puff_pieces(&replacement.pieces))
            .unwrap();
        assert_eq!(selected.contact_boxes(), boxes);
        let original = self
            .cases
            .iter()
            .find(|case| case.is_held_original(replacement))
            .unwrap();
        self.check_case(
            &content,
            &SteamCase {
                contact: replacement.contact,
                draw: replacement.draw,
                ..original.clone()
            },
        );
    }

    fn samus(&self) -> SamusTarget {
        SamusTarget {
            position: crate::point(self.samus.position),
            body: crate::point(self.samus.body),
            protection: self.samus.protection,
        }
    }

    fn pivot(&self) -> Pair<Px> {
        let [dx, dy] = self.drawing_offset;
        let pivot_axis = |anchor: u16, offset: i32| {
            u16::try_from(i32::from(anchor).strict_add(offset.strict_mul(2))).unwrap()
        };
        let Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        } = crate::point(self.at);
        crate::point([pivot_axis(x, dx), pivot_axis(y, dy)])
    }

    fn check_case(&self, content: &VentContent, case: &SteamCase) {
        let position = crate::point(self.at);
        let camera = crate::point(self.camera);
        let samus = self.samus();
        let [dx, dy] = self.drawing_offset;
        let pivot = self.pivot();
        let cursor = |saved: &PuffCursorRow| {
            content
                .programs
                .for_facing(case.facing)
                .puff_cursor(saved.row, saved.hold)
                .unwrap()
        };
        let mut vent = MountedVent::new(Vent {
            facing: case.facing,
            position,
            phase: VentPhase::Playing(cursor(&case.starting)),
        });
        let view = ShaftView {
            pivot,
            matrix: [128, 0, 0, 128],
        };
        let turn = vent.run(
            VentSight { camera, view },
            Some(&samus),
            VentSetup {
                content,
                rules: Rules::default(),
            },
        );
        let RanTurn { touch } = ran_touch(turn).expect("the vent took its turn");
        assert_eq!(TouchSide::of(touch.map(|hit| hit.side)), case.contact);
        assert_eq!(u8::from(touch.is_some()), case.hit_count);
        assert_eq!(vent.offset.0, Pair { x: dx, y: dy });
        assert_eq!(vent.vent.phase, VentPhase::Playing(cursor(&case.remaining)));
        check_steam_draw(&mut vent, content, case, camera);
    }
}

struct RanTurn {
    touch: Option<Hit>,
}

const fn ran_touch(turn: MountedVentParticipation) -> Option<RanTurn> {
    match turn {
        MountedVentParticipation::Ran { touch } => Some(RanTurn { touch }),
        MountedVentParticipation::Skipped => None,
    }
}

fn check_steam_draw(
    vent: &mut MountedVent,
    content: &VentContent,
    case: &SteamCase,
    camera: Pair<Px>,
) {
    let request = vent
        .draw(content, DrawView(camera.into()), VENT_STYLE)
        .unwrap();
    assert_eq!(
        &request.figure,
        content.figures.puff(case.facing, case.figure)
    );
    let frame = frame(
        budget::Rules::REFERENCE,
        &sprite_sets(),
        &SpriteFrameOrder::only(ACTOR_LAYER),
        &[request],
    )
    .unwrap();
    assert_eq!(
        frame.writes.iter().map(drawn_point).collect::<Vec<_>>(),
        [case.draw]
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorVector {
    at: [u16; 2],
    radii: [u16; 2],
    shot_radius: [u16; 2],
    shots: Vec<ShotRow>,
    hitbox: BoxRow,
    reference_box: BoxRow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ShotOverlap {
    Separate,
    Overlaps,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShotRow {
    centre: [u16; 2],
    overlaps: ShotOverlap,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoxRow {
    centre: [u16; 2],
    radius: [u16; 2],
    edges: Option<[u16; 4]>,
}

impl BoxRow {
    fn hitbox(&self) -> Hitbox {
        let hitbox = Hitbox {
            centre: crate::point(self.centre),
            radius: crate::point(self.radius),
        };
        if let Some([left, top, right, bottom]) = self.edges {
            let centre = hitbox.centre;
            let radius = hitbox.radius;
            assert_eq!(
                [
                    (centre.x - radius.x).0,
                    (centre.y - radius.y).0,
                    (centre.x + radius.x).0,
                    (centre.y + radius.y).0,
                ],
                [left, top, right, bottom]
            );
        }
        hitbox
    }
}

impl DoorVector {
    fn check(&self) {
        let program = &crate::door_fixture::reference();
        let door = crate::door_vectors::restored(
            program,
            crate::door_vectors::DoorRestore::one_frame(
                DoorVariant::DoorRight,
                crate::point(self.at),
                Phase::Closed,
            ),
        );
        let reference = Rules::default();
        let adjusted = Rules {
            door_radii: reference.door_radii.map(|kind, radius| match kind {
                DoorKind::Door => crate::point(self.radii),
                DoorKind::GetawayWall | DoorKind::RidleyDoor | DoorKind::ShaftDoor => radius,
            }),
            ..reference
        };
        let actors =
            StationActors::new(Vec::from([StationActor::Room(RoomActor::Door(door))])).unwrap();
        let reference_box = self.reference_box.hitbox();
        let hitbox = self.hitbox.hitbox();
        assert_eq!(actors.blocking(&reference, program), [reference_box]);
        assert_eq!(
            door.shot_contact(&reference, program),
            Some(DoorContact::Box(reference_box))
        );
        let [movement_box]: [Hitbox; 1] = actors
            .blocking(&adjusted, program)
            .try_into()
            .expect("only the placed door blocks movement");
        assert_eq!(
            door.shot_contact(&adjusted, program),
            Some(DoorContact::Box(hitbox)),
            "the door is solid"
        );
        assert_eq!(movement_box, hitbox);
        self.check_shots(hitbox, movement_box);
    }

    fn check_shots(&self, shot_target: Hitbox, movement_box: Hitbox) {
        for shot in &self.shots {
            let figure = Hitbox {
                centre: crate::point(shot.centre),
                radius: crate::point(self.shot_radius),
            };
            assert_eq!(
                has_door_overlap(figure, shot_target),
                shot.overlaps == ShotOverlap::Overlaps
            );
            assert_eq!(
                is_wrapped_overlap(figure, movement_box),
                shot.overlaps == ShotOverlap::Overlaps
            );
        }
    }
}

impl FigureVector {
    pub(crate) fn check(&self) {
        match &self.case {
            FigureCase::Steam(vent) => vent.check(),
            FigureCase::Door(door) => door.check(),
            FigureCase::Family(vector_file::EmptyTable) => {
                assert_eq!(self.entries, ["FigureContactFamilyImport"]);
            }
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct MultipartVector {
    pub id: String,
    pub entries: Vec<String>,
    case: MultipartCase,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum MultipartCase {
    Window(WindowVector),
    Draw(PartDrawVector),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WindowVector {
    origins: NonEmpty<WindowCase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WindowCase {
    body: [i16; 2],
    offset: [i16; 2],
    offered_at: Option<[i16; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartDrawVector {
    origin: [u16; 2],
    parts: NonEmpty<PartRow>,
    points: Vec<[u16; 3]>,
    runs: NonEmpty<BudgetRun>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BudgetRun {
    start: u16,
    destinations: Vec<Destination>,
    next: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartRow {
    offset: [i16; 2],
    pieces: Vec<PieceRow>,
    boxes: Vec<ContactBoxOffsets>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PieceRow {
    x: i16,
    y: i8,
    picture: SpritePicture,
    size: Option<render::sprite::SpriteSize>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
enum Destination {
    Slot(u16),
    Beyond(u16),
}

impl Destination {
    const fn of(placement: Placement) -> Self {
        match placement {
            Placement::Slot(slot) => Self::Slot(slot.get()),
            Placement::Beyond(setting) => Self::Beyond(setting.get()),
        }
    }
}

impl PartRow {
    fn body_part(&self) -> BodyPart {
        let [x, y] = self.offset;
        BodyPart {
            offset: Pair { x, y },
            figure: SpriteFigure::new(
                self.pieces.iter().map(PieceRow::piece).collect(),
                self.boxes.clone(),
            )
            .unwrap(),
        }
    }
}

impl PieceRow {
    fn piece(&self) -> SpritePiece {
        SpritePiece {
            offset: PieceOffset::new(self.x, self.y).unwrap(),
            look: SpriteLook {
                picture: self.picture,
                size: self.size.unwrap_or(SpriteSize::Small),
                ..SMALL_SPRITE
            },
        }
    }
}

const NO_SHAKE: BodyShake = BodyShake {
    frames_left: BodyShakeFrames::NONE,
    runs: 0,
};

fn picture_at(origin: [u16; 2]) -> HisPicture {
    HisPicture {
        body: Some(Drawn {
            look: RidleyLook::Rest,
            position: crate::point(origin),
        }),
        baby: None,
        parts: None,
        order: FightPictureStage::Getaway.order(),
    }
}

impl MultipartVector {
    pub(crate) fn check(&self) {
        match &self.case {
            MultipartCase::Window(window) => window.check(),
            MultipartCase::Draw(draw) => draw.check(),
        }
    }
}

impl WindowVector {
    fn check(&self) {
        for case in &self.origins {
            let [x, y] = case.offset;
            let art = rest_art(&[BodyPart {
                offset: Pair { x, y },
                figure: SpriteFigure::EMPTY,
            }]);
            let draws = picture_at(case.body.map(i16::cast_unsigned)).body_draw(
                RidleyPictureContent {
                    art: &art,
                    owners: PALETTE_OWNERS,
                },
                BodyView {
                    view: crate::point([0, 0]),
                    depth: ACTOR_DEPTH,
                },
                NO_SHAKE,
            );
            let places = Vec::from_iter(
                draws
                    .requests
                    .iter()
                    .map(|request| [request.place.x, request.place.y]),
            );
            assert_eq!(places, case.offered_at.as_slice());
        }
    }
}

fn origin_draw(picture: HisPicture, art: &RidleyArt) -> BodyDraw {
    picture.body_draw(
        RidleyPictureContent {
            art,
            owners: PALETTE_OWNERS,
        },
        BodyView {
            view: crate::point([0, 0]),
            depth: ACTOR_DEPTH,
        },
        NO_SHAKE,
    )
}

fn first_emptied(rest: &[BodyPart]) -> Vec<BodyPart> {
    rest.iter()
        .enumerate()
        .map(|(index, part)| emptied_part(index, part))
        .collect()
}

fn emptied_part(index: usize, part: &BodyPart) -> BodyPart {
    if index == 0 {
        BodyPart {
            figure: SpriteFigure::new(Vec::new(), part.figure.contact_boxes().to_vec()).unwrap(),
            ..part.clone()
        }
    } else {
        part.clone()
    }
}

impl PartDrawVector {
    fn check_runs(
        &self,
        requests: &[SpriteDrawRequest],
        budget: budget::Rules,
        order: &SpriteFrameOrder,
    ) {
        for run in &self.runs {
            let result = contribution(
                SpriteFrameInputs {
                    rules: budget,
                    sets: &sprite_sets(),
                },
                order,
                SlotsUsed::restore(budget, run.start).unwrap(),
                requests,
            )
            .unwrap();
            assert_eq!(
                result.writes.iter().map(drawn_point).collect::<Vec<_>>(),
                self.points
            );
            let destinations: Vec<Destination> = result
                .writes
                .iter()
                .map(|piece| Destination::of(piece.placement))
                .collect();
            assert_eq!(destinations, run.destinations);
            assert_eq!(result.next().count(), run.next);
        }
    }

    fn check(&self) {
        let rest: Vec<BodyPart> = self.parts.iter().map(PartRow::body_part).collect();
        let art = rest_art(&rest);
        let picture = picture_at(self.origin);
        let draw = origin_draw(picture, &art);
        assert_eq!(
            Vec::from_iter(
                draw.requests
                    .iter()
                    .map(|request| request.figure.contact_boxes())
            ),
            Vec::from_iter(self.parts.iter().map(|part| part.boxes.as_slice()))
        );
        let order = SpriteFrameOrder::only(ACTOR_LAYER);
        let budget = budget::Rules {
            slots: TableSize::new(16).unwrap(),
        };
        self.check_runs(&draw.requests, budget, &order);
        let emptied = rest_art(&first_emptied(&rest));
        let body_draw = origin_draw(picture, &emptied);
        assert_eq!(
            body_draw
                .requests
                .first()
                .expect("the body draws its part")
                .figure
                .contact_boxes(),
            self.parts.first().boxes
        );
        let rendered = frame(budget, &sprite_sets(), &order, &body_draw.requests).unwrap();
        assert_eq!(
            rendered
                .writes
                .iter()
                .position(|piece| piece.request.0 == 0),
            None
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FigureColourVector {
    pub id: String,
    pub entries: Vec<String>,
    cases: NonEmpty<ColourCase>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ColourSubject {
    Tail,
    Wings,
    Body,
    Baby,
    Door,
}

#[derive(Deserialize)]
enum ColourCue {
    Normal,
    Hurt,
    NoParts,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ColourCase {
    subject: ColourSubject,
    cue: ColourCue,
    authored_row: SpriteSet,
    placed_row: SpriteSet,
}

impl FigureColourVector {
    pub(crate) fn check(&self) {
        for case in &self.cases {
            case.check();
        }
    }
}

impl ColourCue {
    fn picture(&self, base: HisPicture) -> HisPicture {
        let colour = match self {
            Self::Normal => Some(FightColours::Normal),
            Self::Hurt => Some(FightColours::Hurt),
            Self::NoParts => None,
        };
        HisPicture {
            order: FightPictureStage::BeforeOrdinaryAnimation.order(),
            parts: colour.map(|colours| FightParts {
                wing: None,
                tail: None,
                colours,
            }),
            ..base
        }
    }
}

fn rest_art(rest: &[BodyPart]) -> RidleyArt {
    let blank = empty_art();
    RidleyArt {
        bodies: blank
            .bodies
            .map(|look, parts| rest_parts(look, parts, rest)),
        ..blank
    }
}

fn rest_parts(look: RidleyLook, parts: Vec<BodyPart>, rest: &[BodyPart]) -> Vec<BodyPart> {
    if look == RidleyLook::Rest {
        rest.to_vec()
    } else {
        parts
    }
}

fn first_painted(index: usize, painted: &SpriteFigure) -> SpriteFigure {
    if index == 0 {
        painted.clone()
    } else {
        SpriteFigure::EMPTY
    }
}

fn first_baby(look: BabyLook, figure: SpriteFigure, painted: &SpriteFigure) -> SpriteFigure {
    if look == BabyLook::First {
        painted.clone()
    } else {
        figure
    }
}

fn painted_art(subject: ColourSubject, painted: SpriteFigure) -> RidleyArt {
    let blank = empty_art();
    match subject {
        ColourSubject::Tail => RidleyArt {
            tips: core::array::from_fn(|index| first_painted(index, &painted)),
            ..blank
        },
        ColourSubject::Wings => RidleyArt {
            wings: WingFigures {
                left: core::array::from_fn(|index| first_painted(index, &painted)),
                right: blank.wings.right,
            },
            ..blank
        },
        ColourSubject::Body => rest_art(&[BodyPart {
            offset: Pair { x: 0, y: 0 },
            figure: painted,
        }]),
        ColourSubject::Baby => RidleyArt {
            babies: blank
                .babies
                .map(|look, figure| first_baby(look, figure, &painted)),
            ..blank
        },
        ColourSubject::Door => RidleyArt {
            door: painted,
            ..blank
        },
    }
}

impl ColourCase {
    fn check(&self) {
        let base = picture_at([40, 40]);
        let origin = base.body.unwrap().position;
        let picture = self.cue.picture(base);
        let painted = SpriteFigure::new(
            Vec::from([sprite_piece(0, 0, 1, self.authored_row)]),
            Vec::new(),
        )
        .unwrap();
        let art = painted_art(self.subject, painted);
        let requests = colour_requests(self.subject, picture, &art, origin);
        let order = SpriteFrameOrder::new(::std::vec::Vec::from([
            SpriteLayer::ActorsDuringTurns,
            ACTOR_LAYER,
        ]))
        .unwrap();
        let drawn = frame(budget::Rules::REFERENCE, &sprite_sets(), &order, &requests).unwrap();
        let [piece] = drawn.writes.as_array().expect("one painted piece");

        assert_eq!(piece.look.colour_row, self.placed_row);
    }
}

const COLOUR_ROOM: RoomAsDrawn = RoomAsDrawn {
    view: crate::point([0, 0]),
    door: None,
    shaking: 0,
};

fn colour_requests(
    subject: ColourSubject,
    picture: HisPicture,
    art: &RidleyArt,
    origin: Pair<Px>,
) -> Vec<SpriteDrawRequest> {
    match subject {
        ColourSubject::Tail => with_tail(picture, origin)
            .early_draws(
                RidleyPictureContent {
                    art,
                    owners: PALETTE_OWNERS,
                },
                COLOUR_ROOM,
            )
            .into_requests(),
        ColourSubject::Wings => with_wing(picture, origin)
            .early_draws(
                RidleyPictureContent {
                    art,
                    owners: PALETTE_OWNERS,
                },
                COLOUR_ROOM,
            )
            .into_requests(),
        ColourSubject::Body => {
            picture
                .body_draw(
                    RidleyPictureContent {
                        art,
                        owners: PALETTE_OWNERS,
                    },
                    BodyView {
                        view: COLOUR_ROOM.view,
                        depth: ACTOR_DEPTH,
                    },
                    NO_SHAKE,
                )
                .requests
        }
        ColourSubject::Baby => HisPicture {
            baby: Some(Drawn {
                look: BabyLook::First,
                position: origin,
            }),
            ..picture
        }
        .early_draws(
            RidleyPictureContent {
                art,
                owners: PALETTE_OWNERS,
            },
            COLOUR_ROOM,
        )
        .into_requests(),
        ColourSubject::Door => picture
            .early_draws(
                RidleyPictureContent {
                    art,
                    owners: PALETTE_OWNERS,
                },
                RoomAsDrawn {
                    door: Some(origin),
                    ..COLOUR_ROOM
                },
            )
            .into_requests(),
    }
}

fn with_tail(picture: HisPicture, origin: Pair<Px>) -> HisPicture {
    let parts = picture.parts.unwrap();
    HisPicture {
        parts: Some(FightParts {
            tail: Some(TailIntent {
                anchors: std::array::repeat(origin),
                tip: TailTipLook::new(0).unwrap(),
            }),
            ..parts
        }),
        ..picture
    }
}

fn with_wing(picture: HisPicture, origin: Pair<Px>) -> HisPicture {
    let parts = picture.parts.unwrap();
    HisPicture {
        parts: Some(FightParts {
            wing: Some(WingIntent {
                facing: Side::Left,
                beat: WingBeat::new(0).unwrap(),
                anchor: origin,
            }),
            ..parts
        }),
        ..picture
    }
}
