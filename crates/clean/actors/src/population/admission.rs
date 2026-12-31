use crate::bosses::ridley::waking::RidleyContent;
use crate::door::DoorProgram;
use crate::population::roster::StationActors;
use crate::shaft::overlay::OverlayProgram;
use crate::slots::Slot;
use crate::vent::program::VentPrograms;
use crate::warning::picture::WarningContent;

pub struct ActorContent<'a, T> {
    pub doors: &'a DoorProgram,
    pub vents: &'a VentPrograms,
    pub overlay: &'a OverlayProgram,
    pub ridley: &'a RidleyContent,
    pub warning: Option<&'a WarningContent<'a, T>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorRestoreRefusal {
    MissingWarningContent,
    WarningPhase,
    Door(Slot),
    Vent(Slot),
    Overlay,
    Ridley,
}

impl StationActors {
    pub fn admit<T>(&self, content: &ActorContent<'_, T>) -> Result<(), ActorRestoreRefusal> {
        if let Some(state) = self.warning() {
            let warning = content
                .warning
                .ok_or(ActorRestoreRefusal::MissingWarningContent)?;
            warning.admit_state(state)?;
        }
        if let Some(entry) = self.door_slots().find(|entry| {
            !content
                .doors
                .can_admit(entry.occupant.variant, entry.occupant.cursor)
        }) {
            return Err(ActorRestoreRefusal::Door(entry.slot));
        }
        if let Some(entry) = self
            .vent_slots()
            .find(|entry| entry.occupant.restore(content.vents).is_none())
        {
            return Err(ActorRestoreRefusal::Vent(entry.slot));
        }
        if matches!(self.overlay(), Some(overlay) if !overlay.is_admitted_by(content.overlay)) {
            return Err(ActorRestoreRefusal::Overlay);
        }
        if matches!(self.last_ridley(), Some(ridley) if ridley.restore(content.ridley).is_none()) {
            return Err(ActorRestoreRefusal::Ridley);
        }
        Ok(())
    }
}

impl<T> WarningContent<'_, T> {
    fn admit_state(
        &self,
        state: crate::warning::state::WarningState,
    ) -> Result<(), ActorRestoreRefusal> {
        if self.can_accept(state) {
            Ok(())
        } else {
            Err(ActorRestoreRefusal::WarningPhase)
        }
    }
}
