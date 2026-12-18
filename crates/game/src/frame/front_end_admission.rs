use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionRules,
    Rules, SavedProduction, SceneContent, played::front_end,
};
use crate::state::video::Video;
use std::ops::Deref;
use std::sync::Arc;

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
        state.advance((video, cartridge, clock), &self.content, &self.rules, cut)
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
        SavedProduction::for_scene(
            crate::State {
                mode: Some(crate::ModeState::FrontEnd(Box::new(state.clone()))),
                video: Some(Box::new(video.clone()).into()),
                cartridge: Some(Box::new(cartridge.clone())),
                frame_clock: clock,
                ..crate::State::default()
            },
            self.identity,
        )
    }

    pub fn restore(
        &self,
        saved: &SavedProduction,
    ) -> Result<
        (
            front_end::Continuation,
            Box<Video>,
            Box<front_end::Cartridge>,
            Option<super::played::frame::State>,
        ),
        AdmissionFault,
    > {
        let context = Context {
            content: context_content(Arc::clone(&self.content)),
            rules: context_rules(self.rules),
            identity: self.identity,
        };
        let world = Production::restore_admitted(saved, &context)?;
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
