use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionFault,
    ProductionRules, Rules, SavedProduction, SceneContent, SceneFrame, SceneOutputs, Unsupported,
    played::front_end,
};
use crate::state::video::Video;
use std::ops::Deref;
use std::sync::Arc;

pub type FrontEndSnapshot = (
    front_end::Continuation,
    Box<Video>,
    Box<front_end::Cartridge>,
    Option<super::played::frame::State>,
);

#[derive(Clone)]
pub struct FrontEndAdmission {
    content: Arc<front_end::CheckpointContent>,
    rules: front_end::Rules,
    identity: Identity,
}

impl FrontEndAdmission {
    pub fn new(
        content: front_end::CheckpointContent,
        rules: front_end::Rules,
    ) -> Result<Self, AdmissionFault> {
        let content = Arc::new(content);
        let identity = Identity::new(
            &context_content(Arc::clone(&content)),
            &context_rules(rules),
        )?;
        Ok(Self {
            content,
            rules,
            identity,
        })
    }

    pub fn advance(
        &self,
        (state, video, cartridge, clock): (
            &mut front_end::Continuation,
            &mut Video,
            &mut front_end::Cartridge,
            &mut Option<super::played::frame::State>,
        ),
        cut: front_end::Cut<'_>,
    ) -> Result<front_end::FrameReport, front_end::Fault> {
        let mut production =
            Production::admit_known_scene(world(state, (video, cartridge, *clock)), self.context())
                .map_err(|_| front_end::Fault::CheckpointContent)?;
        let output = match production.advance(SceneFrame::FrontEnd(cut).into()) {
            Ok(output) => output,
            Err(ProductionFault::Unsupported(Unsupported::FrontEnd(fault))) => return Err(fault),
            Err(_) => {
                return Err(front_end::Fault::CheckpointContent);
            }
        };
        let Some(SceneOutputs::FrontEnd(report)) = output.scene else {
            return Err(front_end::Fault::CheckpointContent);
        };
        let (next, next_video, next_cartridge, next_clock) =
            snapshot(*production.state).map_err(|_| front_end::Fault::CheckpointContent)?;
        *state = next;
        *video = *next_video;
        *cartridge = *next_cartridge;
        *clock = next_clock;
        Ok(*report)
    }

    pub fn save(
        &self,
        state: &front_end::Continuation,
        (video, cartridge, clock): (
            &Video,
            &front_end::Cartridge,
            Option<super::played::frame::State>,
        ),
    ) -> Result<SavedProduction, canonical::EncodeError> {
        SavedProduction::for_scene(&world(state, (video, cartridge, clock)), self.identity)
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<FrontEndSnapshot, AdmissionFault> {
        let world = Production::restore_admitted(saved, &self.context())?;
        snapshot(*world)
    }

    fn context(&self) -> Context {
        Context {
            content: context_content(Arc::clone(&self.content)),
            rules: context_rules(self.rules),
            identity: self.identity,
        }
    }
}

fn world(
    state: &front_end::Continuation,
    (video, cartridge, clock): (
        &Video,
        &front_end::Cartridge,
        Option<super::played::frame::State>,
    ),
) -> crate::State {
    crate::State {
        mode: Some(crate::ModeState::FrontEnd(Box::new(state.clone()))),
        video: Some(Box::new(video.clone()).into()),
        cartridge: Some(Box::new(cartridge.clone())),
        frame_clock: clock,
        ..crate::State::default()
    }
}

fn snapshot(world: crate::State) -> Result<FrontEndSnapshot, AdmissionFault> {
    let Some(crate::ModeState::FrontEnd(state)) = world.mode else {
        return Err(AdmissionFault::WrongScope);
    };
    Ok((
        *state,
        world
            .video
            .and_then(crate::VideoState::into_platform)
            .ok_or(AdmissionFault::WrongScope)?,
        world.cartridge.ok_or(AdmissionFault::WrongScope)?,
        world.frame_clock,
    ))
}

fn context_content(content: Arc<front_end::CheckpointContent>) -> ProductionContent {
    Content {
        scene: Some(SceneContent::FrontEnd(content)),
        ..Content::default()
    }
}

fn context_rules(rules: front_end::Rules) -> ProductionRules {
    Rules {
        front_end: Some(rules),
        ..Rules::default()
    }
}

impl Deref for FrontEndAdmission {
    type Target = front_end::CheckpointContent;

    fn deref(&self) -> &Self::Target {
        &self.content
    }
}
