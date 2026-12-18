use super::{
    AdmissionFault, Context, Identity, OwnedState, Production, ProductionContent, ProductionRules,
    SavedProduction, played,
};
use std::ops::Deref;
use std::sync::Arc;

#[derive(Clone)]
pub struct RoomAdmission(Arc<Context>);

impl RoomAdmission {
    pub fn new(
        state: &played::State,
        content: played::Content,
        rules: played::Rules,
    ) -> Result<Self, AdmissionFault> {
        validate(state, &content)?;
        let content = ProductionContent::Played(Arc::new(content));
        let rules = ProductionRules::Played(Box::new(rules));
        let identity = Identity::new(&content, &rules)?;
        Ok(Self(Arc::new(Context {
            content,
            rules,
            identity,
        })))
    }

    #[must_use]
    pub fn rules(&self) -> &played::Rules {
        let ProductionRules::Played(rules) = &self.0.rules else {
            unreachable!();
        };
        rules
    }

    pub fn save(&self, state: &played::State) -> Result<SavedProduction, AdmissionFault> {
        let identity = self.0.identity.ok_or(AdmissionFault::ContentEncoding)?;
        Ok(SavedProduction {
            state: canonical::to_bytes(state),
            selection: None,
            identity,
        })
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<played::State, AdmissionFault> {
        let OwnedState::Played(state) = Production::restore_admitted(saved, &self.0)? else {
            return Err(AdmissionFault::WrongScope);
        };
        Ok(*state)
    }
}

impl Deref for RoomAdmission {
    type Target = played::Content;

    fn deref(&self) -> &Self::Target {
        let ProductionContent::Played(content) = &self.0.content else {
            unreachable!();
        };
        content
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
        return Err(AdmissionFault::Played(Fault::ShaftCursor));
    }
    if shaft.actor_clocks.vents.len() != shaft.vents.len() {
        return Err(AdmissionFault::Played(Fault::ShaftVentClocks));
    }
    shaft
        .effects
        .validate(content.shaft_burst_art.as_ref())
        .map_err(AdmissionFault::Played)
}
