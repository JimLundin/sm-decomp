use actors::bosses::ridley::waking::RidleyContent;
use actors::door::DoorProgram;
use actors::population::ActorContent;
use actors::shaft::overlay::OverlayProgram;
use actors::vent::program::VentPrograms;

pub(crate) struct Programs {
    doors: DoorProgram,
    vents: VentPrograms,
    overlay: OverlayProgram,
    ridley: RidleyContent,
}

impl Programs {
    pub(crate) fn reference() -> Self {
        Self {
            doors: crate::door_fixture::reference(),
            vents: crate::vent_fixture::vent_content().programs,
            overlay: super::shaft::reference_overlay_program(),
            ridley: crate::ridley_content(&crate::stand_in_content()),
        }
    }

    pub(crate) const fn content(&self) -> ActorContent<'_, ()> {
        ActorContent {
            doors: &self.doors,
            vents: &self.vents,
            overlay: &self.overlay,
            ridley: &self.ridley,
            warning: None,
        }
    }
}
