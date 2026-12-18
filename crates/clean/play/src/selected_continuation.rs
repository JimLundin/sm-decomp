use hud::{FrameOutputs, HudState};
use player::movement::Samus;
use rooms::doors::{Exports, Report};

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
    fn completed_camera_subject(&self, candidate: &Self::Candidate) -> Option<Self::CameraSubject>;
    fn held_camera_subject(&self, candidate: &Self::Candidate) -> Self::CameraSubject;
    fn camera(&mut self, subject: Self::CameraSubject) -> Result<Self::Camera, Self::Refusal>;
    fn body(
        &mut self,
        candidate: &Self::Candidate,
        camera: &Self::Camera,
    ) -> Result<Self::Body, Self::Refusal>;
    fn hud(
        &mut self,
        candidate: &Self::Candidate,
    ) -> Result<(HudState, FrameOutputs), Self::Refusal>;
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
    let camera = if let Some(completed) = room.completed_camera_subject(&candidate) {
        room.camera(completed)
    } else {
        let held = room.held_camera_subject(&candidate);
        room.camera(held)
    }?;
    let body = room.body(&candidate, &camera)?;
    let (hud_state, hud_outputs) = room.hud(&candidate)?;
    Ok(OrdinarySamples {
        candidate,
        camera,
        body,
        hud_state,
        hud_outputs,
    })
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
    type Hud;

    fn jump_history(&mut self, player: &mut player::State, report: &Report);
    fn pad(&mut self, movement: &mut Samus, report: &Report) -> Self::Pad;
    fn hud(&mut self, report: &Report) -> Self::Hud;
}

pub struct PassageSamples<R: PassageRoom> {
    pub drawn: player::State,
    pub pad: R::Pad,
    pub hud: R::Hud,
}

pub fn passage_samples<R: PassageRoom>(
    room: &mut R,
    mut player: player::State,
    exports: &Exports,
) -> PassageSamples<R> {
    player.movement.position = exports.scene.her;
    room.jump_history(&mut player, &exports.report);
    let pad = room.pad(&mut player.movement, &exports.report);
    let hud = room.hud(&exports.report);
    PassageSamples {
        drawn: player,
        pad,
        hud,
    }
}
