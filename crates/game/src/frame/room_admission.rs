use super::{
    AdmissionFault, Context, Identity, OwnedState, Production, ProductionContent, ProductionRules,
    SavedProduction, played,
};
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
            &ProductionContent::Played(Arc::clone(&content)),
            &ProductionRules::Played(Arc::clone(&rules)),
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
        Ok(SavedProduction {
            state: canonical::try_to_bytes(state)?,
            selection: None,
            identity: self.identity,
        })
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<played::State, AdmissionFault> {
        let context = Context {
            content: ProductionContent::Played(Arc::clone(&self.content)),
            rules: ProductionRules::Played(Arc::clone(&self.rules)),
            identity: self.identity,
        };
        let OwnedState::Played(state) = Production::restore_admitted(saved, &context)? else {
            return Err(AdmissionFault::WrongScope);
        };
        Ok(*state)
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
    use played::{Fault, station::ActorFault};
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
