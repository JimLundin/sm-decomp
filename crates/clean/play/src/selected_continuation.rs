use hud::{FrameOutputs, HudState, OutOfPlayInputs};
use player::movement::Samus;
use rooms::doors::{Exports, Report};

pub trait OrdinaryRoom {
    type Candidate;
    type Camera;
    type Body;
    type Quake;
    type DrawShake;
    type QuakeEffects;
    type Reach;
    type Refusal;

    fn pad(&mut self, candidate: &mut Self::Candidate);
    fn camera(&mut self, candidate: &Self::Candidate) -> Result<Self::Camera, Self::Refusal>;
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
    candidate: &mut R::Candidate,
) -> Result<OrdinarySamples<R>, R::Refusal> {
    room.pad(candidate);
    let camera = room.camera(candidate)?;
    let body = room.body(candidate, &camera)?;
    let (hud_state, hud_outputs) = room.hud(candidate)?;
    Ok(OrdinarySamples {
        camera,
        body,
        hud_state,
        hud_outputs,
    })
}

/// The draw offset is captured before the quake advances.
pub fn ordinary_doors<R: OrdinaryRoom>(
    room: &mut R,
    candidate: &mut R::Candidate,
    samples: OrdinarySamples<R>,
) -> Result<OrdinaryDoors<R>, R::Refusal> {
    let OrdinarySamples {
        camera,
        body,
        hud_state,
        hud_outputs,
    } = samples;
    let mut quake = room.flight(candidate)?;
    let reach = room.reach(candidate)?;
    let draw_shake = room.quake_sample(&quake);
    let shaken = room.quake_advance(&mut quake)?;
    let doors = room.door(candidate, &camera, &hud_state)?;
    Ok(OrdinaryDoors {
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

pub fn room_camera_subject<T>(sample: Option<T>, held: impl FnOnce() -> T) -> T {
    sample.unwrap_or_else(held)
}

pub trait PassageRoom {
    type Pad;

    fn jump_history(&mut self, player: &mut player::State, report: &Report);
    fn pad(&mut self, movement: &mut Samus, report: &Report) -> Self::Pad;
    fn hud(&mut self, report: &Report) -> OutOfPlayInputs<'static>;
}

pub struct PassageSamples<R: PassageRoom> {
    pub drawn: player::State,
    pub pad: R::Pad,
    pub hud: OutOfPlayInputs<'static>,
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
