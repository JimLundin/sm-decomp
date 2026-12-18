use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionRules,
    Rules, SavedProduction, SceneContent, played,
};
use crate::production::played::station::ActorFault;
use std::ops::Deref;
use std::sync::Arc;

#[derive(Clone)]
pub struct RoomAdmission {
    content: Arc<played::Content>,
    rules: Arc<played::Rules>,
    identity: Identity,
}

impl RoomAdmission {
    pub fn new(
        state: &played::State,
        content: played::Content,
        rules: played::Rules,
    ) -> Result<Self, AdmissionFault> {
        validate(state, &content)?;
        let content = Arc::new(content);
        let rules = Arc::new(rules);
        let identity = Identity::new(
            &context_content(Arc::clone(&content)),
            &context_rules(Arc::clone(&rules)),
        )?;
        Ok(Self {
            content,
            rules,
            identity,
        })
    }

    #[must_use]
    pub fn rules(&self) -> &played::Rules {
        &self.rules
    }

    pub fn save(&self, state: &played::State) -> Result<SavedProduction, canonical::EncodeError> {
        SavedProduction::for_scene(
            crate::ModeState::Played(Box::new(state.clone())),
            self.identity,
        )
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<played::State, AdmissionFault> {
        let context = Context {
            content: context_content(Arc::clone(&self.content)),
            rules: context_rules(Arc::clone(&self.rules)),
            identity: self.identity,
        };
        let world = Production::restore_admitted(saved, &context)?;
        let Some(crate::ModeState::Played(state)) = world.mode else {
            return Err(AdmissionFault::WrongScope);
        };
        Ok(*state)
    }
}

fn context_content(content: Arc<played::Content>) -> ProductionContent {
    Content {
        scene: Some(SceneContent::Played(content)),
        ..Content::default()
    }
}

fn context_rules(rules: Arc<played::Rules>) -> ProductionRules {
    Rules {
        played: Some(rules),
        ..Rules::default()
    }
}

impl Deref for RoomAdmission {
    type Target = played::Content;

    fn deref(&self) -> &Self::Target {
        &self.content
    }
}

pub(super) fn validate(
    state: &played::State,
    content: &played::Content,
) -> Result<(), AdmissionFault> {
    use played::Fault;
    content.movement.validate()?;
    if state.room_video.video.memory.vram.len() != crate::state::video::VRAM_WORDS {
        return Err(AdmissionFault::Played(Fault::VideoMemory));
    }
    let Some(shaft) = &state.station.escape_shaft else {
        return Ok(());
    };
    if content
        .shaft_track
        .as_ref()
        .and_then(|track| track.get(shaft.rotation.next))
        .is_none()
    {
        return Err(AdmissionFault::Played(Fault::Actor(
            ActorFault::SHAFT_CURSOR,
        )));
    }
    if shaft.actor_clocks.vents.len() != shaft.vents.len() {
        return Err(AdmissionFault::Played(Fault::Actor(
            ActorFault::SHAFT_VENT_CLOCKS,
        )));
    }
    shaft
        .effects
        .validate(content.shaft_burst_art.as_ref())
        .map_err(AdmissionFault::Played)
}
