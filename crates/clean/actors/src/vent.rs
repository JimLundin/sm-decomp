pub mod figures;
pub mod program;
pub mod puff;

use collision::has_edge_contact;
use render::sprite::{SpriteDrawRequest, SpriteFigure};
use types::bounded::Bounded;
use types::bounded_quantity;
use types::ceres_shaft::ShaftView;
use types::program::Cursor;
use types::{Hit, Pair, PushFrames, Px, Side, is_pixel_below, shifted_pixel};

use crate::clock::{ActorClock, Participation};
use crate::population::contact::{SamusTarget, placed_edges};
use crate::population::rules::Rules;
use crate::shaft::picture::{Displacement, DrawView, RoomPoint};
use crate::vent::figures::{VentDrawStyle, VentFigures};
use crate::vent::program::{VentPicture, VentProgram, VentPrograms};
use crate::vent::puff::{PuffFigure, VentFacing};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VentMount {
    Facing(VentFacing),
    ShaftLeft,
    ShaftRight,
}

const FIRST_WAIT_MAX: u16 = 32;
struct AxisWindow {
    actor_near: i16,
    camera_far: i16,
}

impl AxisWindow {
    const fn is_inside(&self, actor: Px, camera: Px) -> bool {
        !is_pixel_below(shifted_pixel(actor, self.actor_near), camera)
            && !is_pixel_below(shifted_pixel(camera, self.camera_far), actor)
    }
}

const ACTIVATION_WINDOW: Pair<AxisWindow> = Pair {
    x: AxisWindow {
        actor_near: 8,
        camera_far: 264,
    },
    y: AxisWindow {
        actor_near: 8,
        camera_far: 248,
    },
};
const PUSH_FRAMES: u8 = 5;
const PUSH: PushFrames =
    PushFrames::new(PUSH_FRAMES).expect("the puff's push is within the longest push");

bounded_quantity! {
    pub struct FirstPuffWait(Bounded<u8, 1, FIRST_WAIT_MAX>) as u8;
}

impl FirstPuffWait {
    const DRAW_COUNT: u8 = Self(Bounded::HIGHEST).get();

    #[must_use]
    pub const fn runs(self) -> u8 {
        self.get()
    }

    const fn drawn(random: u16) -> Self {
        let [low, _] = random.to_le_bytes();
        match Self::new((low % Self::DRAW_COUNT).strict_add(1)) {
            Some(wait) => wait,
            None => Self(Bounded::HIGHEST),
        }
    }

    const fn less_one(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VentPhase {
    AwaitingFirstPuff(FirstPuffWait),
    Placed(FirstPuffWait),
    Playing(Cursor),
}

impl VentPhase {
    fn after_turn(self, program: &VentProgram, rules: &Rules) -> Option<Self> {
        match self {
            Self::Placed(wait) => Some(Self::AwaitingFirstPuff(wait)),
            Self::AwaitingFirstPuff(wait) => wait
                .less_one()
                .map(Self::AwaitingFirstPuff)
                .or_else(|| program.start(rules.steam_rest).map(Self::Playing)),
            Self::Playing(cursor) => program.run(cursor, rules.steam_rest).map(Self::Playing),
        }
    }
}

#[derive(Clone, Copy)]
pub struct VentSight {
    pub camera: Pair<Px>,
    pub view: ShaftView,
}

#[derive(Clone, Copy)]
pub struct VentSetup<'a> {
    pub content: &'a VentContent,
    pub rules: Rules,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VentContent {
    pub programs: VentPrograms,
    pub figures: VentFigures,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Vent {
    pub facing: VentFacing,
    pub position: Pair<Px>,
    pub phase: VentPhase,
}

impl Vent {
    #[must_use]
    pub const fn place(facing: VentFacing, position: Pair<Px>, random: u16) -> Self {
        Self {
            facing,
            position,
            phase: VentPhase::Placed(FirstPuffWait::drawn(random)),
        }
    }

    #[must_use]
    pub fn restore(self, programs: &VentPrograms) -> Option<Self> {
        match self.phase {
            VentPhase::Playing(cursor) => self.restore_playing(programs, cursor),
            VentPhase::AwaitingFirstPuff(_) | VentPhase::Placed(_) => Some(self),
        }
    }

    fn restore_playing(self, programs: &VentPrograms, cursor: Cursor) -> Option<Self> {
        if programs.for_facing(self.facing).can_admit(cursor) {
            Some(self)
        } else {
            None
        }
    }

    #[must_use]
    pub fn shown_puff_figure(&self, programs: &VentPrograms) -> Option<PuffFigure> {
        let VentPhase::Playing(cursor) = self.phase else {
            return None;
        };
        match programs.for_facing(self.facing).picture(cursor)? {
            VentPicture::Puff { figure, .. } => Some(figure),
            VentPicture::Rest { .. } => None,
        }
    }

    #[must_use]
    pub fn is_shown(&self, programs: &VentPrograms) -> bool {
        self.shown_puff_figure(programs).is_some()
    }

    #[must_use]
    pub const fn is_in_view(self, camera: Pair<Px>) -> bool {
        ACTIVATION_WINDOW.x.is_inside(self.position.x, camera.x)
            && ACTIVATION_WINDOW.y.is_inside(self.position.y, camera.y)
    }

    #[must_use]
    pub fn draw(
        self,
        content: &VentContent,
        place: Pair<i16>,
        style: VentDrawStyle,
    ) -> Option<SpriteDrawRequest> {
        Some(style.request(self.drawing_figure(content)?.clone(), place))
    }

    fn drawing_figure(self, content: &VentContent) -> Option<&SpriteFigure> {
        let figure = self.shown_puff_figure(&content.programs)?;
        Some(content.figures.puff(self.facing, figure))
    }

    fn contact_figure(self, content: &VentContent) -> Option<&SpriteFigure> {
        match self.phase {
            VentPhase::Placed(_) => Some(&content.figures.placed),
            VentPhase::Playing(_) => self.drawing_figure(content),
            VentPhase::AwaitingFirstPuff(_) => None,
        }
    }

    fn hit(self, samus: &SamusTarget, content: &VentContent) -> Option<Hit> {
        let body = samus.hitbox();
        let side = if is_pixel_below(samus.position.x, self.position.x) {
            Side::Left
        } else {
            Side::Right
        };
        if samus.is_unprotected()
            && self
                .contact_figure(content)?
                .contact_boxes()
                .iter()
                .any(|&offsets| has_edge_contact(placed_edges(offsets, self.position), body))
        {
            Some(Hit { side, push: PUSH })
        } else {
            None
        }
    }

    pub fn run(
        &mut self,
        camera: Pair<Px>,
        samus: Option<&SamusTarget>,
        VentSetup { content, rules }: VentSetup,
    ) -> Option<Hit> {
        if self.is_in_view(camera) {
            self.run_in_view(samus, content, &rules)
        } else {
            None
        }
    }

    fn run_in_view(
        &mut self,
        samus: Option<&SamusTarget>,
        content: &VentContent,
        rules: &Rules,
    ) -> Option<Hit> {
        let hit = samus.and_then(|target| self.hit(target, content));
        let program = content.programs.for_facing(self.facing);
        if let Some(phase) = self.phase.after_turn(program, rules) {
            self.phase = phase;
        }
        hit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountedVentParticipation {
    Ran { touch: Option<Hit> },
    Skipped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VentTurn {
    Unmounted { touch: Option<Hit> },
    Mounted(MountedVentParticipation),
}

impl MountedVentParticipation {
    #[must_use]
    pub const fn participation(self) -> Participation {
        match self {
            Self::Ran { .. } => Participation::Ran,
            Self::Skipped => Participation::Skipped,
        }
    }
}

impl VentTurn {
    #[must_use]
    pub const fn mounted(self) -> Option<MountedVentParticipation> {
        match self {
            Self::Mounted(result) => Some(result),
            Self::Unmounted { .. } => None,
        }
    }

    #[must_use]
    pub const fn touch(self) -> Option<Hit> {
        match self {
            Self::Unmounted { touch } | Self::Mounted(MountedVentParticipation::Ran { touch }) => {
                touch
            }
            Self::Mounted(MountedVentParticipation::Skipped) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VentDrawOffset(pub Pair<i32>);

impl VentDrawOffset {
    pub const ZERO: Self = Self(Pair { x: 0, y: 0 });
}

impl From<VentDrawOffset> for Pair<i32> {
    fn from(VentDrawOffset(offset): VentDrawOffset) -> Self {
        offset
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MountedVent {
    pub clock: ActorClock,
    pub vent: Vent,
    pub offset: VentDrawOffset,
}

impl MountedVent {
    #[must_use]
    pub const fn new(vent: Vent) -> Self {
        Self {
            clock: ActorClock::PLACED,
            vent,
            offset: VentDrawOffset::ZERO,
        }
    }

    #[must_use]
    pub fn draw(
        &mut self,
        content: &VentContent,
        view: DrawView,
        style: VentDrawStyle,
    ) -> Option<SpriteDrawRequest> {
        let figure = self.vent.drawing_figure(content)?;
        let narrow = |value: i32| {
            let [lo, hi, ..] = value.to_le_bytes();
            i16::from_le_bytes([lo, hi])
        };
        let mount = RoomPoint::from(self.vent.position);
        let VentDrawOffset(Pair { x, y }) = self.offset;
        let offset = Displacement {
            dx: narrow(x),
            dy: narrow(y),
        };
        let origin = view.mounted_origin(mount, offset, &mut self.clock)?;
        Some(style.request(
            figure.clone(),
            Pair {
                x: origin.x,
                y: origin.y,
            },
        ))
    }

    pub fn run(
        &mut self,
        VentSight { camera, view }: VentSight,
        samus: Option<&SamusTarget>,
        VentSetup { content, rules }: VentSetup,
    ) -> MountedVentParticipation {
        if self.vent.is_in_view(camera) {
            self.clock.advance(Participation::Ran);
            self.offset = projected_vent_offset(self.vent.position, view);
            MountedVentParticipation::Ran {
                touch: self.vent.run_in_view(samus, content, &rules),
            }
        } else {
            MountedVentParticipation::Skipped
        }
    }
}

fn projected_vent_offset(anchor: Pair<Px>, view: ShaftView) -> VentDrawOffset {
    const AFFINE_UNIT: i32 = 256;
    let anchor_point = RoomPoint::from(anchor);
    let pivot_point = RoomPoint::from(view.pivot);
    let right = i32::from(anchor_point.x).strict_sub(i32::from(pivot_point.x));
    let up = i32::from(pivot_point.y).strict_sub(i32::from(anchor_point.y));
    let [diagonal, cross, ..] = view.matrix.map(i32::from);
    let scaled =
        |coefficient: i32, distance: i32| coefficient.strict_mul(distance).div_euclid(AFFINE_UNIT);
    VentDrawOffset(Pair {
        x: scaled(diagonal, right)
            .strict_add(scaled(cross, up))
            .strict_sub(right),
        y: up
            .strict_sub(scaled(cross.strict_neg(), right))
            .strict_sub(scaled(diagonal, up)),
    })
}

pub struct RanVents {
    pub vents: Vec<Vent>,
    pub hit: Option<Hit>,
}

#[must_use]
pub fn run_vents(
    mut vents: Vec<Vent>,
    camera: Pair<Px>,
    samus: Option<&SamusTarget>,
    setup: VentSetup,
) -> RanVents {
    let mut remaining = vents.iter_mut();
    let hit = remaining.find_map(|vent| vent.run(camera, samus, setup));
    for vent in remaining {
        let _ = vent.run(camera, None, setup);
    }
    RanVents { vents, hit }
}
