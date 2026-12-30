use super::AppearanceVectors;
use super::{DrawingPass, Presence, Submission};
use std::collections::BTreeMap;

use enum_map::EnumMap;
use player::appearance::{
    ArtDisplacement, BodyHalf, BodyObject, BodyRow, ElevatorArt, ElevatorBody, ElevatorDrawing,
    ElevatorPictureError, ElevatorProjection, ObjectSize, ObjectStyle, ScreenPoint, ShaftView,
    StandingLook, StandingPoseArt, StandingStepArt, Step, elevator_standing_picture,
};
use player::pose::{Action, Aim, Body, Gun, Legs, Pose};
use serde::Deserialize;
use types::{Facing, Flip, Pair, Side};

use super::read_file;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ElevatorVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    pub(crate) _entries: Vec<String>,
    case: Case,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Case {
    Drawing(DrawingCase),
    OutsidePose(OutsidePoseCase),
    MissingStep(MissingStepCase),
    Interrupted(InterruptedCase),
    Recorded(RecordedCut),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DrawingCase {
    look: LookRow,
    centre: [i32; 2],
    pivot: [i32; 2],
    camera: [i32; 2],
    view: [i16; 2],
    vertical_displacement: i32,
    upper: Vec<PlacedPiece>,
    lower: Vec<PlacedPiece>,
    upper_rows: Vec<String>,
    lower_rows: Vec<String>,
    origin: [i32; 2],
    picture: Vec<PlacedPiece>,
    rows: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
struct LookRow {
    facing: Facing,
    step: u8,
}

#[derive(Clone, Copy, Deserialize)]
enum Size {
    Small,
    Large,
}

#[derive(Clone, Deserialize)]
struct Piece {
    x: i32,
    y: i32,
    tile: u16,
    palette: u8,
    size: Size,
    priority: u8,
    flip: Flip,
}

#[derive(Clone, Deserialize)]
#[serde(from = "Piece")]
struct PlacedPiece {
    offset: Pair<i32>,
    style: ObjectStyle,
}

impl From<Piece> for PlacedPiece {
    fn from(
        Piece {
            x,
            y,
            tile,
            palette,
            size,
            priority,
            flip,
        }: Piece,
    ) -> Self {
        Self {
            offset: Pair { x, y },
            style: ObjectStyle {
                tile,
                palette,
                size: match size {
                    Size::Small => ObjectSize::Small,
                    Size::Large => ObjectSize::Large,
                },
                priority,
                flip,
            },
        }
    }
}

impl PlacedPiece {
    fn object<P>(&self, position: P) -> BodyObject<P> {
        BodyObject {
            position,
            style: self.style,
        }
    }

    fn placement(&self) -> BodyObject<ScreenPoint> {
        self.object(ScreenPoint(Pair {
            x: i64::from(self.offset.x),
            y: i64::from(self.offset.y),
        }))
    }
}

fn pair<T>([x, y]: [T; 2]) -> Pair<T> {
    Pair { x, y }
}

fn standing_pose(facing: Facing) -> Pose {
    Pose {
        body: Body::Upright,
        action: Action::Still,
        facing,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}

fn standing_side(facing: Facing) -> Side {
    match facing {
        Facing::Left => Some(Side::Left),
        Facing::Right => Some(Side::Right),
        Facing::Screen => None,
    }
    .expect("standing art must specify a side")
}

const IDENTITY_PROJECTION: ElevatorProjection = ElevatorProjection {
    centre: Pair { x: 0, y: 0 },
    pivot: Pair { x: 0, y: 0 },
    camera_origin: Pair { x: 0, y: 0 },
    carried_view: ShaftView {
        diagonal: 256,
        cross: 0,
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutsidePoseCase {
    declined_poses: Vec<Pose>,
}

impl OutsidePoseCase {
    fn check(&self, id: &str, art: &ElevatorArt<String>) {
        for &pose in &self.declined_poses {
            let drawing = ElevatorDrawing::Locked {
                pose,
                step: Step(0),
                projection: IDENTITY_PROJECTION,
            };
            assert_eq!(
                elevator_standing_picture(drawing, art),
                Err(ElevatorPictureError::UnsupportedPose),
                "{id}: {pose:?}"
            );
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MissingStepCase {
    missing_looks: Vec<LookRow>,
}

impl MissingStepCase {
    fn check(&self, id: &str, art: &ElevatorArt<String>) {
        for &LookRow { facing, step } in &self.missing_looks {
            let drawing = standing_drawing(facing, step, IDENTITY_PROJECTION);
            let look = StandingLook {
                side: standing_side(facing),
                step: Step(step),
            };
            assert_eq!(
                elevator_standing_picture(drawing, art),
                Err(ElevatorPictureError::MissingArt(look)),
                "{id}: {look:?}"
            );
        }
    }
}

fn half(pieces: &[PlacedPiece], rows: &[String]) -> BodyHalf<String> {
    let objects = pieces
        .iter()
        .map(|piece| piece.object(piece.offset))
        .collect();
    match rows {
        [first] => Some(BodyHalf {
            pieces: objects,
            first_strip: first.clone(),
            second_strip: None,
        }),
        [first, second] => Some(BodyHalf {
            pieces: objects,
            first_strip: first.clone(),
            second_strip: Some(second.clone()),
        }),
        _ => None,
    }
    .expect("expected one or two strips for a body half")
}

fn standing_drawing(facing: Facing, step: u8, projection: ElevatorProjection) -> ElevatorDrawing {
    ElevatorDrawing::Locked {
        pose: standing_pose(facing),
        step: Step(step),
        projection,
    }
}

fn art(vectors: &vector_file::NonEmpty<ElevatorVector>) -> ElevatorArt<String> {
    let empty = StandingPoseArt {
        displacement: ArtDisplacement(0),
        steps: BTreeMap::new(),
    };
    let mut left = empty.clone();
    let mut right = empty;
    let drawings = vectors.iter().filter_map(|vector| match &vector.case {
        Case::Drawing(case) => Some(case),
        Case::OutsidePose(_) | Case::MissingStep(_) | Case::Interrupted(_) | Case::Recorded(_) => {
            None
        }
    });
    for case in drawings {
        match standing_side(case.look.facing) {
            Side::Left => left = drawn(left, case),
            Side::Right => right = drawn(right, case),
        }
    }
    ElevatorArt { left, right }
}

fn drawn(pose: StandingPoseArt<String>, case: &DrawingCase) -> StandingPoseArt<String> {
    let mut steps = pose.steps;
    assert_eq!(
        steps.insert(
            Step(case.look.step),
            StandingStepArt {
                upper: half(&case.upper, &case.upper_rows),
                lower: half(&case.lower, &case.lower_rows),
            }
        ),
        None
    );
    StandingPoseArt {
        displacement: ArtDisplacement(case.vertical_displacement),
        steps,
    }
}

impl DrawingCase {
    fn check(&self, id: &str, art: &ElevatorArt<String>) {
        let [diagonal, cross] = self.view;
        let projection = ElevatorProjection {
            centre: pair(self.centre),
            pivot: pair(self.pivot),
            camera_origin: pair(self.camera),
            carried_view: ShaftView { diagonal, cross },
        };
        assert_eq!(
            projection.origin(ArtDisplacement(self.vertical_displacement)),
            ScreenPoint(pair(self.origin.map(i64::from))),
            "{id}: origin"
        );
        let LookRow { facing, step } = self.look;
        let output = elevator_standing_picture(standing_drawing(facing, step, projection), art)
            .expect(id)
            .expect("new body work");
        assert_eq!(output.placements, picture(&self.picture), "{id}: picture");
        assert_eq!(
            output
                .strips
                .into_values()
                .flatten()
                .cloned()
                .collect::<Vec<_>>(),
            self.rows,
            "{id}: rows"
        );
    }
}

fn picture(pieces: &[PlacedPiece]) -> Vec<BodyObject<ScreenPoint>> {
    pieces.iter().map(PlacedPiece::placement).collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rows {
    #[serde(rename = "UpperFirst")]
    upper_first: Option<String>,
    #[serde(rename = "UpperSecond")]
    upper_second: Option<String>,
    #[serde(rename = "LowerFirst")]
    lower_first: Option<String>,
    #[serde(rename = "LowerSecond")]
    lower_second: Option<String>,
}

impl Rows {
    fn upper(&self) -> Vec<String> {
        self.upper_first
            .iter()
            .chain(&self.upper_second)
            .cloned()
            .collect()
    }

    fn lower(&self) -> Vec<String> {
        self.lower_first
            .iter()
            .chain(&self.lower_second)
            .cloned()
            .collect()
    }
}

fn by_row(rows: &Rows) -> EnumMap<BodyRow, Option<String>> {
    EnumMap::from_fn(|row| match row {
        BodyRow::UpperFirst => rows.upper_first.clone(),
        BodyRow::UpperSecond => rows.upper_second.clone(),
        BodyRow::LowerFirst => rows.lower_first.clone(),
        BodyRow::LowerSecond => rows.lower_second.clone(),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InterruptedCase {
    live_picture: Vec<PlacedPiece>,
    live_rows: Rows,
    drawing: Vec<PlacedPiece>,
    strips: Rows,
    cut: Vec<Cut>,
}

#[derive(Clone, Copy, Deserialize)]
enum Opportunity {
    Prepare,
    Suspend,
    Publish,
}

impl Opportunity {
    const fn drawing(self, draw: ElevatorDrawing) -> ElevatorDrawing {
        match self {
            Self::Prepare => draw,
            Self::Suspend | Self::Publish => ElevatorDrawing::NoNewDrawing,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    opportunity: Opportunity,
    submitted: Submission,
    pending: Presence,
    live_picture: Vec<PlacedPiece>,
    live_rows: Rows,
}

impl InterruptedCase {
    fn check(&self, id: &str) {
        let (upper, lower) = self
            .drawing
            .split_at_checked(1)
            .expect("expected an upper and a lower drawing");
        let step = 0;
        let upper_rows = self.strips.upper();
        let lower_rows = self.strips.lower();
        let pose = StandingPoseArt {
            displacement: ArtDisplacement(0),
            steps: BTreeMap::from([(
                Step(step),
                StandingStepArt {
                    upper: half(upper, &upper_rows),
                    lower: half(lower, &lower_rows),
                },
            )]),
        };
        self.check_cuts(
            id,
            standing_drawing(Facing::Left, step, IDENTITY_PROJECTION),
            &ElevatorArt {
                left: pose.clone(),
                right: pose,
            },
        );
    }

    fn check_cuts(&self, id: &str, draw: ElevatorDrawing, art: &ElevatorArt<String>) {
        let mut pending = None;
        let mut live = Live {
            picture: picture(&self.live_picture),
            rows: by_row(&self.live_rows),
        };
        for (index, cut) in self.cut.iter().enumerate() {
            let submitted = elevator_standing_picture(cut.opportunity.drawing(draw), art);
            assert_eq!(submitted.as_ref().err(), None, "{id} cut {index}");
            let submission = submitted.unwrap();
            assert_eq!(
                submission.is_some(),
                cut.submitted == Submission::Submitted,
                "{id} cut {index}: submitted"
            );
            pending = submission.or(pending);
            live.publish_on(cut.opportunity, &mut pending);
            assert_eq!(
                pending.is_some(),
                cut.pending == Presence::Present,
                "{id} cut {index}: pending"
            );
            assert_eq!(
                live.picture,
                picture(&cut.live_picture),
                "{id} cut {index}: live picture"
            );
            assert_eq!(
                live.rows,
                by_row(&cut.live_rows),
                "{id} cut {index}: live rows"
            );
        }
    }
}

struct Live {
    picture: Vec<BodyObject<ScreenPoint>>,
    rows: EnumMap<BodyRow, Option<String>>,
}

impl Live {
    fn publish_on(
        &mut self,
        opportunity: Opportunity,
        pending: &mut Option<ElevatorBody<&String>>,
    ) {
        if matches!(opportunity, Opportunity::Publish) {
            self.publish(pending.take().expect("publication of prepared room work"));
        }
    }

    fn publish(&mut self, work: ElevatorBody<&String>) {
        self.picture = work.placements;
        for (row, strip) in work.strips {
            self.show_row(row, strip);
        }
    }

    fn show_row(&mut self, row: BodyRow, strip: Option<&String>) {
        if let Some(label) = strip {
            self.rows[row] = Some(label.clone());
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordedCut {
    suspended: DrawingPass,
    #[serde(rename = "look")]
    _look: LookRow,
    #[serde(rename = "centre")]
    _centre: [i32; 2],
    #[serde(rename = "origin")]
    _origin: [i32; 2],
    #[serde(rename = "piece_counts")]
    _piece_counts: [usize; 2],
}

#[test]
fn elevator_body_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    let art = art(&file.elevator_body);
    for vector in &file.elevator_body {
        check_vector(vector, &art);
    }
}

fn check_vector(vector: &ElevatorVector, art: &ElevatorArt<String>) {
    let id = format!("{} ({})", vector.id, vector.source);
    match &vector.case {
        Case::Drawing(case) => case.check(&id, art),
        Case::OutsidePose(case) => case.check(&id, art),
        Case::MissingStep(case) => case.check(&id, art),
        Case::Interrupted(case) => case.check(&id),
        Case::Recorded(case) => case.check(&id, art),
    }
}

impl RecordedCut {
    fn check(&self, id: &str, art: &ElevatorArt<String>) {
        if self.suspended == DrawingPass::Suspended {
            assert_eq!(
                elevator_standing_picture(ElevatorDrawing::NoNewDrawing, art),
                Ok(None),
                "{id}: no submission"
            );
        }
    }
}

#[test]
fn elevator_reader_rejects_unknown_keys() {
    let recorded = "id='test'\nsource='cut'\nentries=[]\n[case.recorded]\nsuspended='Continues'\nlook=['Left',0]\ncentre=[0,0]\norigin=[0,0]\npiece_counts=[4,3]";
    assert_eq!(
        toml::from_str::<ElevatorVector>(recorded).err(),
        None,
        "recorded elevator vector"
    );
    assert_ne!(
        toml::from_str::<ElevatorVector>(&format!("{recorded}\nunknown=1")).err(),
        None,
        "unknown elevator key"
    );
    assert_ne!(
        toml::from_str::<Rows>("UpperFirst='Strip'\nUnknown='Strip'").err(),
        None,
        "unknown row name"
    );
}
