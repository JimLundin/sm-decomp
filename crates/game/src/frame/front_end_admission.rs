use super::{
    AdmissionFault, Context, Identity, OwnedState, Production, ProductionContent, ProductionRules,
    SavedProduction, played::front_end,
};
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
            &ProductionContent::FrontEnd(Arc::clone(&content)),
            &ProductionRules::FrontEnd(rules),
        )?;
        Ok(Self {
            content,
            rules,
            identity,
        })
    }

    pub fn advance(
        &self,
        state: &mut front_end::Continuation,
        cut: front_end::Cut<'_>,
    ) -> Result<front_end::FrameReport, front_end::Fault> {
        state.advance(&self.content, &self.rules, cut)
    }

    pub fn save(
        &self,
        state: &front_end::Continuation,
    ) -> Result<SavedProduction, canonical::EncodeError> {
        Ok(SavedProduction {
            state: canonical::try_to_bytes(state)?,
            selection: None,
            identity: self.identity,
        })
    }

    pub fn restore(
        &self,
        saved: &SavedProduction,
    ) -> Result<front_end::Continuation, AdmissionFault> {
        let context = Context {
            content: ProductionContent::FrontEnd(Arc::clone(&self.content)),
            rules: ProductionRules::FrontEnd(self.rules),
            identity: self.identity,
        };
        let OwnedState::FrontEnd(state) = Production::restore_admitted(saved, &context)? else {
            return Err(AdmissionFault::WrongScope);
        };
        Ok(*state)
    }
}

impl Deref for FrontEndAdmission {
    type Target = front_end::CheckpointContent;

    fn deref(&self) -> &Self::Target {
        &self.content
    }
}
