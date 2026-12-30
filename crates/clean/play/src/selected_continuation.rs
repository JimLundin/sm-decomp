use std::num::Wrapping;

use hud::{FrameOutputs, HudState, PassageInputs};
use player::appearance::BoostStage;
use player::equipment::Equipment;
use player::movement::Samus;
use player::pose::Sprite;
use player::{PlayerReport, State};
use rooms::doors::{Exports, Report};
use tilemap::{Frame, OtherParts, Request, Run, Screens, View};
use types::{Item, Pair, Parts, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollPlayerUnsupported {
    SpeedBooster,
    ScrewAttack,
    Boosting,
    ScrewAttackFigure,
}

struct ItemRefusal {
    item: Item,
    refusal: ScrollPlayerUnsupported,
}

const REFUSED_ITEMS: [ItemRefusal; 2] = [
    ItemRefusal {
        item: Item::SpeedBooster,
        refusal: ScrollPlayerUnsupported::SpeedBooster,
    },
    ItemRefusal {
        item: Item::ScrewAttack,
        refusal: ScrollPlayerUnsupported::ScrewAttack,
    },
];

pub fn admit_scroll_player(
    state: &State,
    equipment: &Equipment,
) -> Result<(), ScrollPlayerUnsupported> {
    let on = equipment.switched_on();
    let refused = REFUSED_ITEMS.iter().find(|row| on.contains(row.item));
    match (
        refused,
        state.appearance.animation.stage,
        state.figure.sprite,
    ) {
        (Some(row), _, _) => Err(row.refusal),
        (None, BoostStage::Boosting, _) => Err(ScrollPlayerUnsupported::Boosting),
        (None, _, Sprite::ScrewAttack) => Err(ScrollPlayerUnsupported::ScrewAttackFigure),
        (None, _, _) => Ok(()),
    }
}

pub trait OrdinaryRoom {
    type Candidate;
    type CameraSubject;
    type Camera;
    type Body;
    type Quake;
    type DrawShake;
    type QuakeEffects;
    type Reach;
    type Refusal;

    fn pad(&mut self, candidate: &mut Self::Candidate);
    fn player_report(candidate: &Self::Candidate) -> &PlayerReport;
    fn block_opportunity(&self) -> Run;
    fn previous_camera(&self) -> camera::Camera;
    fn blocks(
        &mut self,
        candidate: &mut Self::Candidate,
        frame: Frame,
    ) -> Result<Screens, Self::Refusal>;
    fn completed_camera_subject(&self, candidate: &Self::Candidate) -> Option<Self::CameraSubject>;
    fn held_camera_subject(&self, candidate: &Self::Candidate) -> Self::CameraSubject;
    fn camera(
        &mut self,
        subject: Self::CameraSubject,
        screens: &Screens,
    ) -> Result<Self::Camera, Self::Refusal>;
    fn body(
        &mut self,
        candidate: &Self::Candidate,
        camera: &Self::Camera,
    ) -> Result<Self::Body, Self::Refusal>;
    fn hud(&mut self, candidate: &Self::Candidate) -> Result<HudSample, Self::Refusal>;
    fn flight(&mut self, candidate: &mut Self::Candidate) -> Result<Self::Quake, Self::Refusal>;
    fn reach(&mut self, candidate: &mut Self::Candidate) -> Result<Self::Reach, Self::Refusal>;
    fn quake_sample(&mut self, quake: &Self::Quake) -> Self::DrawShake;
    fn quake_advance(
        &mut self,
        quake: &mut Self::Quake,
    ) -> Result<Self::QuakeEffects, Self::Refusal>;
    fn door(
        &mut self,
        candidate: &Self::Candidate,
        camera: &Self::Camera,
        hud_state: &HudState,
    ) -> Result<Exports, Self::Refusal>;
}

pub struct HudSample {
    pub state: HudState,
    pub outputs: FrameOutputs,
}

pub struct OrdinarySamples<R: OrdinaryRoom> {
    candidate: R::Candidate,
    camera: R::Camera,
    body: R::Body,
    hud_state: HudState,
    hud_outputs: FrameOutputs,
}

impl<R: OrdinaryRoom> OrdinarySamples<R> {
    #[must_use]
    pub const fn hud_outputs(&self) -> &FrameOutputs {
        &self.hud_outputs
    }
}

pub struct OrdinaryDoors<R: OrdinaryRoom> {
    pub candidate: R::Candidate,
    pub camera: R::Camera,
    pub body: R::Body,
    pub hud_state: HudState,
    pub hud_outputs: FrameOutputs,
    pub quake: R::Quake,
    pub draw_shake: R::DrawShake,
    pub shaken: R::QuakeEffects,
    pub reach: R::Reach,
    pub doors: Exports,
}

pub fn ordinary_samples<R: OrdinaryRoom>(
    room: &mut R,
    mut candidate: R::Candidate,
) -> Result<OrdinarySamples<R>, R::Refusal> {
    room.pad(&mut candidate);
    let subject = match room.completed_camera_subject(&candidate) {
        Some(completed) => completed,
        None => room.held_camera_subject(&candidate),
    };
    let camera = ordinary_camera(room, &mut candidate, subject)?;
    let body = room.body(&candidate, &camera)?;
    let HudSample {
        state: hud_state,
        outputs: hud_outputs,
    } = room.hud(&candidate)?;
    Ok(OrdinarySamples {
        candidate,
        camera,
        body,
        hud_state,
        hud_outputs,
    })
}

fn ordinary_camera<R: OrdinaryRoom>(
    room: &mut R,
    candidate: &mut R::Candidate,
    subject: R::CameraSubject,
) -> Result<R::Camera, R::Refusal> {
    let requests = block_contacts(R::player_report(candidate));
    let previous = room.previous_camera().position();
    let Wrapping(x) = previous.x.pixel();
    let Wrapping(y) = previous.y.pixel();
    let frame = Frame {
        requests,
        moving: Set::default(),
        run: room.block_opportunity(),
        view: View(Pair { x, y }),
        others: OtherParts {
            transfers_before: 0,
            draws: Vec::new(),
        },
    };
    let screens = room.blocks(candidate, frame)?;
    room.camera(subject, &screens)
}

fn block_contacts(report: &PlayerReport) -> Vec<Request> {
    let Some(moved) = &report.outcome else {
        return Vec::new();
    };
    moved
        .inside
        .iter()
        .copied()
        .map(Request::inside)
        .chain(moved.reached.iter().copied().map(Request::reached))
        .collect()
}

pub fn ordinary_doors<R: OrdinaryRoom>(
    room: &mut R,
    samples: OrdinarySamples<R>,
) -> Result<OrdinaryDoors<R>, R::Refusal> {
    let OrdinarySamples {
        mut candidate,
        camera,
        body,
        hud_state,
        hud_outputs,
    } = samples;
    let mut quake = room.flight(&mut candidate)?;
    let reach = room.reach(&mut candidate)?;
    let draw_shake = room.quake_sample(&quake);
    let shaken = room.quake_advance(&mut quake)?;
    let doors = room.door(&candidate, &camera, &hud_state)?;
    Ok(OrdinaryDoors {
        candidate,
        camera,
        body,
        hud_state,
        hud_outputs,
        quake,
        draw_shake,
        shaken,
        reach,
        doors,
    })
}

pub trait PassageRoom {
    type Pad;

    fn jump_history(&mut self, player: &mut player::State, report: &Report);
    fn pad(&mut self, movement: &mut Samus, report: &Report) -> Self::Pad;
    fn hud(&mut self, report: &Report) -> PassageInputs;
}

pub struct PassageSamples<R: PassageRoom> {
    pub drawn: player::State,
    pub pad: R::Pad,
    pub hud: PassageInputs,
}

pub fn passage_samples<R: PassageRoom>(
    room: &mut R,
    arriving: player::State,
    exports: &Exports,
) -> PassageSamples<R> {
    let mut player = State {
        movement: Samus {
            position: exports.scene.her,
            ..arriving.movement
        },
        ..arriving
    };
    room.jump_history(&mut player, &exports.report);
    let pad = room.pad(&mut player.movement, &exports.report);
    let hud = room.hud(&exports.report);
    PassageSamples {
        drawn: player,
        pad,
        hud,
    }
}
