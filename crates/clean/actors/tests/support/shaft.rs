use core::num::Wrapping;

use actors::clock::{ActorClock, Participation};
use actors::passage_fade::FadeSteps;
use actors::population::contact::SamusTarget;
use actors::population::rules::Rules;
use actors::population::stage::{ColourSet, DoorOwner, Stage};
use actors::shaft::lights::LightsInputs;
use actors::shaft::look::AlternatingLook;
use actors::shaft::overlay::{
    BurstPoint, BurstWait, OverlayModel, OverlayProgram, RumbleParticle, RumbleTurns, ShaftOverlay,
    ShaftOverlayPhase, StartShaftRotation, place_shaft_overlay, turn_shaft_overlay,
};
use actors::shaft::picture::FigureId;
use actors::shaft::rotation::{
    EarlierShaftPose, ElevatorAnimation, ElevatorLock, ShaftPlacement, ShaftRotation,
    ShaftRotationMode, TiltDirection, TiltSample, TiltTrack, elevator_reached, turn_shaft_rotation,
};
use actors::vent::puff::VentFacing;
use actors::vent::{
    FirstPuffWait, MountedVent, MountedVentParticipation, Vent, VentContent, VentDrawOffset,
    VentPhase, VentSetup, VentSight, VentTurn,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use types::ceres_shaft::ShaftView;
use types::program::clip;
use types::program::{At, Cursor, Frames, StepIndex};
use types::{Facing, Hit, Pair, PushFrames, Px, Side, VerticalSpeed};

use super::source::Source;
use crate::vent_fixture::vent_content;

const TILT_SAMPLES: [TiltSample; 2] = [
    TiltSample {
        hold: 0,
        diagonal: 250,
        cross: 13,
    },
    TiltSample {
        hold: 0,
        diagonal: 256,
        cross: 0,
    },
];

const SHAFT_PLACEMENT: ShaftPlacement = ShaftPlacement {
    centre: point([144, 75]),
    vertical_speed: VerticalSpeed(types::ZERO),
    facing: Facing::Left,
    earlier_pose: EarlierShaftPose::Other,
};

const STILL_ROTATION: ShaftRotation = ShaftRotation {
    mode: ShaftRotationMode::Still,
    next: 0,
    direction: TiltDirection::Forward,
    hold: 0,
    view: ShaftView {
        pivot: point([100, 100]),
        matrix: [256, 0, 0, 256],
    },
};

#[test]
fn shaft_turn_publishes_after_vent_and_locks_only_in_play() {
    let rules = Rules::default();
    let anchor = point([99, 99]);
    let mut vent = MountedVent::new(Vent::place(VentFacing::Left, anchor, 0));
    let mut rotation = STILL_ROTATION;
    let track = TiltTrack::from_array(&TILT_SAMPLES);
    let content = vent_content();
    let setup = VentSetup {
        content: &content,
        rules,
    };
    let sight = VentSight {
        camera: anchor,
        view: rotation.view,
    };
    let _ = vent.run(sight, None, setup);
    let turn = actors::shaft::rotation::turn_shaft(
        &mut rotation,
        Some(StartShaftRotation::Requested),
        &track,
        Some(SHAFT_PLACEMENT),
    );
    assert_eq!(vent.offset, VentDrawOffset::ZERO);
    assert_eq!(turn.view.matrix, [250, 13, -13, 250]);
    assert_eq!(
        turn.elevator.unwrap().animation,
        ElevatorAnimation::StartStanding
    );

    let turned = VentSight {
        view: turn.view,
        ..sight
    };
    let _ = vent.run(turned, None, setup);
    let during_scene = actors::shaft::rotation::turn_shaft(&mut rotation, None, &track, None);
    assert_eq!(vent.offset, VentDrawOffset(Pair { x: 0, y: 1 }));
    assert_eq!(during_scene.view.matrix, [256, 0, 0, 256]);
    assert_eq!(during_scene.elevator, None);
}

fn turn_output(turn: actors::shaft::overlay::OverlayTurn) -> OverlayOutput {
    OverlayOutput {
        figure: match turn.figure {
            Some(_) => OverlayFigure::Drawn,
            None => OverlayFigure::Omitted,
        },
        beacon: turn
            .lights
            .and_then(|lights| lights.beacon)
            .map(actors::shaft::lights::BeaconStep::place),
        platform: turn
            .lights
            .and_then(|lights| lights.platform)
            .map(|look| match look {
                AlternatingLook::First => PlatformRow::First,
                AlternatingLook::Second => PlatformRow::Second,
            }),
        particle: turn.burst.map(|burst| match burst.particle {
            RumbleParticle::Smoke => ParticleRow::Smoke,
            RumbleParticle::SmallExplosion => ParticleRow::SmallExplosion,
        }),
        centre: turn.burst.map(|burst| coordinates(burst.centre)),
        sound_limit: turn.burst.map(explosion_limit),
        start_rotation: match turn.start_rotation {
            Some(_) => RotationRequest::Starts,
            None => RotationRequest::Unchanged,
        },
        upload: OverlayUpload::Unchanged,
        door_colours: None,
    }
}

fn explosion_limit(burst: actors::shaft::overlay::RumbleBurst) -> u8 {
    let result = super::effects::resolve(burst.sound, sound::CueId::ShaftExplosion);
    assert_eq!(result.queue, sound::SoundGroup::Ambient);
    result.allowance.cues()
}

const fn point([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

fn coordinates(p: Pair<Px>) -> [u16; 2] {
    let Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    } = p;
    [x, y]
}

fn restore<T: Serialize + DeserializeOwned>(state: &T) -> T {
    toml::from_str(&toml::to_string(state).unwrap()).unwrap()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OverlayVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    before: Option<OverlayPhaseRow>,
    input: OverlayInput,
    after: OverlayPhaseRow,
    output: OverlayOutput,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "phase", deny_unknown_fields)]
enum OverlayPhaseRow {
    Opening,
    Rumbling {
        remaining: u8,
        wait: u8,
        point: usize,
    },
    Hidden,
}

impl OverlayPhaseRow {
    fn phase(&self) -> ShaftOverlayPhase {
        match self {
            Self::Opening => ShaftOverlayPhase::Opening,
            Self::Hidden => ShaftOverlayPhase::Hidden,
            &Self::Rumbling {
                remaining,
                wait,
                point,
            } => ShaftOverlayPhase::Rumbling {
                remaining: RumbleTurns::new(remaining).unwrap(),
                wait: BurstWait::new(wait).unwrap(),
                point: [
                    BurstPoint::First,
                    BurstPoint::Second,
                    BurstPoint::Third,
                    BurstPoint::Fourth,
                ]
                .get(point)
                .copied()
                .expect("a burst point is 0 to 3"),
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OverlayInput {
    operation: Option<OverlayOperation>,
    anchor: [u16; 2],
    stage: Option<Stage>,
    count: Option<u16>,
    fade_steps: Option<u8>,
    drawn_random: Option<u16>,
}

#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq)]
enum PlatformRow {
    First,
    Second,
}

#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq)]
enum ParticleRow {
    Smoke,
    SmallExplosion,
}

#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq)]
enum DoorColoursRow {
    Calm,
    Escape,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct OverlayOutput {
    upload: OverlayUpload,
    door_colours: Option<DoorColoursRow>,
    figure: OverlayFigure,
    beacon: Option<u16>,
    platform: Option<PlatformRow>,
    particle: Option<ParticleRow>,
    centre: Option<[u16; 2]>,
    sound_limit: Option<u8>,
    start_rotation: RotationRequest,
}

struct OverlayExpectation {
    count: u16,
    picture: Option<Cursor>,
}

struct OverlayObservation {
    overlay: ShaftOverlay,
    output: OverlayOutput,
}

impl OverlayVector {
    fn stage(&self) -> Stage {
        self.input.stage.unwrap_or(Stage::Escape)
    }

    pub(crate) fn check(&self) {
        let anchor = point(self.input.anchor);
        let OverlayObservation {
            overlay,
            output: actual,
        } = if self.input.operation() == OverlayOperation::Place {
            self.place(anchor)
        } else {
            self.turn(anchor)
        };
        let phase = self.after.phase();
        let OverlayExpectation { count, picture } = match (self.input.operation(), phase) {
            (OverlayOperation::Place, _) => OverlayExpectation {
                count: 0,
                picture: Some(clip::START),
            },
            (OverlayOperation::Turn, ShaftOverlayPhase::Hidden) => OverlayExpectation {
                count: 1,
                picture: None,
            },
            (OverlayOperation::Turn, _) => OverlayExpectation {
                count: 1,
                picture: Some(reference_show()),
            },
        };
        assert_eq!(
            overlay,
            ShaftOverlay {
                clock: ActorClock { count, shake: 0 },
                anchor,
                phase,
                picture,
            },
            "{}: overlay state",
            self.id
        );
        assert_eq!(actual, self.output, "{}: overlay outputs", self.id);
    }

    fn place(&self, anchor: Pair<Px>) -> OverlayObservation {
        assert_eq!(self.before, None);
        let placed = place_shaft_overlay(self.stage(), anchor);
        assert_eq!(placed.door_colours.over, DoorOwner::Doors);
        let actors::shaft::overlay::OverlaySpriteUpload::Queued = placed.upload;
        OverlayObservation {
            overlay: placed.overlay,
            output: OverlayOutput {
                upload: OverlayUpload::Upload,
                door_colours: Some(match placed.door_colours.colours {
                    ColourSet::Calm => DoorColoursRow::Calm,
                    ColourSet::Escape => DoorColoursRow::Escape,
                }),
                figure: OverlayFigure::Omitted,
                beacon: None,
                platform: None,
                particle: None,
                centre: None,
                sound_limit: None,
                start_rotation: RotationRequest::Unchanged,
            },
        }
    }

    fn lights(&self) -> LightsInputs {
        LightsInputs {
            stage: self.stage(),
            finished_frames: self.input.count.unwrap_or(0),
            fade_steps_taken: FadeSteps::new(self.input.fade_steps.unwrap_or(0)).unwrap(),
        }
    }

    fn turn(&self, anchor: Pair<Px>) -> OverlayObservation {
        let phase = self.before.as_ref().unwrap().phase();
        let picture = match phase {
            ShaftOverlayPhase::Hidden => None,
            ShaftOverlayPhase::Opening | ShaftOverlayPhase::Rumbling { .. } => {
                Some(reference_show())
            }
        };
        let program = reference_overlay_program();
        let saved = ShaftOverlay {
            clock: ActorClock::PLACED,
            anchor,
            phase,
            picture,
        };
        let mut overlay = restore(&saved);
        assert_eq!(overlay, saved);
        assert_eq!(
            Some(overlay).filter(|restored| restored.is_admitted_by(&program)),
            Some(overlay)
        );
        let mut random = self.input.drawn_random;
        let turn = turn_shaft_overlay(
            &mut overlay,
            self.lights(),
            || random.take().expect("only a due burst may draw"),
            OverlayModel {
                program: &program,
                rules: Rules::default(),
            },
        );
        assert_eq!(random, None, "{}: expected a random draw", self.id);
        if let Some(figure) = turn.figure {
            assert_eq!(figure.anchor, anchor, "{}: figure anchor", self.id);
        }
        OverlayObservation {
            overlay,
            output: turn_output(turn),
        }
    }
}

pub(super) fn reference_overlay_program() -> OverlayProgram {
    OverlayProgram::new(FigureId(0), Frames::ONE)
}

const fn reference_show() -> Cursor {
    Cursor {
        at: At::On(StepIndex(0)),
        hold: Frames::ONE,
        counter: None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RotationVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    track: Vec<TiltRow>,
    start: RotationRequest,
    before: RotationRow,
    after: RotationRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TiltRow {
    hold: u16,
    cross: i16,
    diagonal: i16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RotationRow {
    mode: ShaftRotationMode,
    next: usize,
    direction: TiltDirection,
    hold: u16,
    matrix: [i16; 4],
}

impl RotationRow {
    fn state(&self) -> ShaftRotation {
        ShaftRotation {
            mode: self.mode,
            next: self.next,
            direction: self.direction,
            hold: self.hold,
            view: ShaftView {
                pivot: point([123, 231]),
                matrix: self.matrix,
            },
        }
    }
}

impl RotationVector {
    pub(crate) fn check(&self) {
        let samples: Vec<TiltSample> = self
            .track
            .iter()
            .map(|row| TiltSample {
                hold: row.hold,
                cross: row.cross,
                diagonal: row.diagonal,
            })
            .collect();
        let track = TiltTrack::new(&samples).unwrap();
        let saved = self.before.state();
        let mut state = restore(&saved);
        assert_eq!(state, saved);
        let start = if self.start == RotationRequest::Starts {
            Some(StartShaftRotation::Requested)
        } else {
            None
        };
        let view = turn_shaft_rotation(&mut state, start, &track);
        let expected = self.after.state();
        assert_eq!(state, expected, "{}: shaft rotation", self.id);
        assert_eq!(view, expected.view, "{}: published view", self.id);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReachVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    input: ReachInput,
    arrival: Option<ArrivalRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReachInput {
    mode: ShaftRotationMode,
    play: ReachOpportunity,
    whole_centre: [u16; 2],
    speed: i32,
    facing: Facing,
    earlier_pose: EarlierPoseRow,
}

#[derive(Deserialize, Copy, Clone)]
enum EarlierPoseRow {
    Other,
    StandingLeft,
    StandingRight,
}

#[derive(Deserialize, Copy, Clone)]
enum StandingRow {
    StandingLeft,
    StandingRight,
}

#[derive(Deserialize, Copy, Clone)]
enum AnimationRow {
    Preserve,
    StartStanding,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrivalRow {
    standing_pose: StandingRow,
    animation: AnimationRow,
    hold: u8,
    scene_fade: [u8; 2],
}

impl ArrivalRow {
    fn lock(&self) -> ElevatorLock {
        ElevatorLock {
            standing: match self.standing_pose {
                StandingRow::StandingLeft => Side::Left,
                StandingRow::StandingRight => Side::Right,
            },
            animation: match self.animation {
                AnimationRow::Preserve => ElevatorAnimation::Preserve,
                AnimationRow::StartStanding => ElevatorAnimation::StartStanding,
            },
            hold: self.hold,
            scene_fade: self.scene_fade,
        }
    }
}

impl ReachVector {
    pub(crate) fn check(&self) {
        let placement = ShaftPlacement {
            centre: point(self.input.whole_centre),
            vertical_speed: VerticalSpeed(Wrapping(self.input.speed.cast_unsigned())),
            facing: self.input.facing,
            earlier_pose: match self.input.earlier_pose {
                EarlierPoseRow::Other => EarlierShaftPose::Other,
                EarlierPoseRow::StandingLeft => EarlierShaftPose::Standing(Side::Left),
                EarlierPoseRow::StandingRight => EarlierShaftPose::Standing(Side::Right),
            },
        };
        let next_placement = if self.input.play == ReachOpportunity::Ordinary {
            Some(placement)
        } else {
            None
        };
        let actual = elevator_reached(self.input.mode, next_placement);
        assert_eq!(
            actual,
            self.arrival.as_ref().map(ArrivalRow::lock),
            "{}: elevator lock",
            self.id
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectionVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    before: [i32; 2],
    input: ProjectionInput,
    after: [i32; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectionInput {
    participation: Participation,
    anchor: [u16; 2],
    pivot: [u16; 2],
    diagonal: i16,
    cross: i16,
}

impl ProjectionVector {
    fn view(&self) -> ShaftView {
        let ProjectionInput {
            diagonal,
            cross,
            pivot,
            ..
        } = self.input;
        ShaftView {
            pivot: point(pivot),
            matrix: [diagonal, cross, cross.wrapping_neg(), diagonal],
        }
    }

    fn camera(&self, anchor: Pair<Px>) -> Pair<Px> {
        if self.input.participation == Participation::Ran {
            anchor
        } else {
            point([1000, 1000])
        }
    }

    pub(crate) fn check(&self) {
        let anchor = point(self.input.anchor);
        let fresh = MountedVent::new(Vent::place(VentFacing::Left, anchor, 0));
        assert_eq!(fresh.offset, VentDrawOffset::ZERO);
        let [x, y] = self.before;
        let mut vent = MountedVent {
            offset: restore(&VentDrawOffset(Pair { x, y })),
            ..fresh
        };
        let expected_participation = self.input.participation;
        let view = self.view();
        let camera = self.camera(anchor);
        let participation = run_untouched(&mut vent, camera, view, &vent_content());
        assert_eq!(
            participation,
            untouched_participation(expected_participation),
            "{}: participation",
            self.id
        );
        let VentDrawOffset(Pair {
            x: offset_x,
            y: offset_y,
        }) = vent.offset;
        assert_eq!(
            [offset_x, offset_y],
            self.after,
            "{}: projected offset",
            self.id
        );
        assert_eq!(vent.vent.position, anchor, "{}: contact anchor", self.id);
        assert_eq!(
            matches!(
                vent.vent.phase,
                actors::vent::VentPhase::AwaitingFirstPuff(_)
            ),
            expected_participation == Participation::Ran
        );
    }
}

fn run_untouched(
    vent: &mut MountedVent,
    camera: Pair<Px>,
    view: ShaftView,
    content: &VentContent,
) -> MountedVentParticipation {
    let setup = VentSetup {
        content,
        rules: Rules::default(),
    };
    vent.run(VentSight { camera, view }, None, setup)
}

const fn untouched_participation(participation: Participation) -> MountedVentParticipation {
    match participation {
        Participation::Ran => MountedVentParticipation::Ran { touch: None },
        Participation::Skipped => MountedVentParticipation::Skipped,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MountedVentVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    input: MountedVentInput,
    after: MountedVentAfter,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MountedVentInput {
    offer: VentOffer,
    mount: Option<[u16; 2]>,
    camera: Option<[u16; 2]>,
    phase: Option<MountedVentPhase>,
    remaining: Option<u8>,
}

#[derive(Clone, Copy, Deserialize)]
enum MountedVentPhase {
    Placed,
    Puffing,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum ParticipationRow {
    Ran,
    Skipped,
}

#[derive(Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct MountedVentAfter {
    participation: Option<ParticipationRow>,
    shown: Option<VentVisibility>,
    touch: Option<VentTouch>,
}

fn identity_view(pivot: Pair<Px>) -> ShaftView {
    ShaftView {
        pivot,
        matrix: [256, 0, 0, 256],
    }
}

struct OfferedVent {
    mount: Pair<Px>,
    camera: Pair<Px>,
    phase: MountedVentPhase,
    remaining: u8,
}

impl MountedVentInput {
    fn offered(&self) -> Option<OfferedVent> {
        match (
            self.offer,
            self.mount,
            self.camera,
            self.phase,
            self.remaining,
        ) {
            (VentOffer::Withheld, None, None, None, None) => Some(None),
            (VentOffer::Offered, Some(mount), Some(camera), Some(phase), Some(remaining)) => {
                Some(Some(OfferedVent {
                    mount: point(mount),
                    camera: point(camera),
                    phase,
                    remaining,
                }))
            }
            _ => None,
        }
        .expect("only an offered turn specifies a mount, camera, phase and remaining count")
    }

    fn run(&self) -> MountedVentAfter {
        let Some(OfferedVent {
            mount: active_mount,
            camera: current_camera,
            phase: active_phase,
            remaining: active_remaining,
        }) = self.offered()
        else {
            return MountedVentAfter::default();
        };
        let content = vent_content();
        let phase_name = active_phase.restored(active_remaining, &content);
        let mut vent = MountedVent::new(Vent {
            facing: VentFacing::Left,
            position: active_mount,
            phase: phase_name,
        });
        let turn = run_untouched(
            &mut vent,
            current_camera,
            identity_view(active_mount),
            &content,
        );
        MountedVentAfter {
            participation: Some(match turn {
                MountedVentParticipation::Ran { .. } => ParticipationRow::Ran,
                MountedVentParticipation::Skipped => ParticipationRow::Skipped,
            }),
            shown: Some(if vent.vent.is_shown(&content.programs) {
                VentVisibility::Shown
            } else {
                VentVisibility::Hidden
            }),
            touch: Some(match VentTurn::Mounted(turn).touch() {
                Some(_) => VentTouch::Touches,
                None => VentTouch::Clear,
            }),
        }
    }
}

impl MountedVentPhase {
    fn restored(self, remaining: u8, content: &VentContent) -> VentPhase {
        match self {
            Self::Placed => VentPhase::Placed(FirstPuffWait::new(remaining).unwrap()),
            Self::Puffing => VentPhase::Playing(
                content
                    .programs
                    .for_facing(VentFacing::Left)
                    .puff_cursor(1, Frames::new(u16::from(remaining)).unwrap())
                    .unwrap(),
            ),
        }
    }
}

impl MountedVentVector {
    pub(crate) fn check(&self) {
        assert_eq!(
            self.input.run(),
            self.after,
            "{}: mounted vent turn",
            self.id
        );
    }
}

#[test]
fn mounted_vent_keeps_touch_at_its_mount_even_when_hidden_and_projected() {
    let position = point([100, 90]);
    let mut vent = MountedVent::new(Vent::place(VentFacing::Left, position, 0));
    let samus = SamusTarget {
        position,
        body: point([1, 1]),
        protection: 0,
    };
    let view = ShaftView {
        pivot: point([0, 0]),
        matrix: [128, 0, 0, 128],
    };
    let participation = vent.run(
        VentSight {
            camera: position,
            view,
        },
        Some(&samus),
        VentSetup {
            content: &vent_content(),
            rules: Rules::default(),
        },
    );
    assert_eq!(
        participation,
        MountedVentParticipation::Ran {
            touch: Some(Hit {
                side: Side::Right,
                push: PushFrames::new(5).unwrap()
            }),
        }
    );
    assert_eq!(vent.vent.shown_puff_figure(&vent_content().programs), None);
    assert_eq!(vent.offset, VentDrawOffset(Pair { x: -50, y: -45 }));
}

impl OverlayInput {
    const fn operation(&self) -> OverlayOperation {
        match self.operation {
            Some(operation) => operation,
            None => OverlayOperation::Turn,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum OverlayOperation {
    Turn,
    Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum OverlayUpload {
    Unchanged,
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum OverlayFigure {
    Omitted,
    Drawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RotationRequest {
    Unchanged,
    Starts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ReachOpportunity {
    OutsidePlay,
    Ordinary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum VentOffer {
    Withheld,
    Offered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum VentVisibility {
    Hidden,
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum VentTouch {
    Clear,
    Touches,
}
