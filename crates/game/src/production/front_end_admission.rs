pub mod boot;
pub(super) mod scope;

use super::{
    AdmissionFault, Production, ProductionFault, Rules, SceneContent, SceneFrame, SceneOutputs,
    Unsupported, played::front_end,
};
use flow::modes::OpeningMusicState;

impl Production {
    pub fn power_on(
        battery: &crate::exact::save_files::BatteryImage,
        content: front_end::CheckpointContent,
        rules: front_end::OpeningRules,
    ) -> Result<Self, AdmissionFault> {
        let files = front_end::Cartridge::power_on(&content.format, battery);
        Self::start_files(files, content, rules)
    }

    pub(super) fn start_files(
        files: front_end::Cartridge,
        content: front_end::CheckpointContent,
        front_end::OpeningRules { screens, flashback }: front_end::OpeningRules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit_scene_state(
            crate::State {
                mode: Some(crate::ModeState::FrontEnd(Box::new(
                    front_end::Continuation {
                        state: front_end::State::AT_POWER_ON,
                    },
                ))),
                video: Some(Box::<crate::state::video::Video>::default().into()),
                cartridge: Some(Box::new(files)),
                ..crate::State::default()
            },
            SceneContent::FrontEnd(Box::new(content)),
            Rules {
                front_end: Some(screens),
                flashback,
                ..Rules::default()
            },
        )
    }

    #[must_use]
    pub fn front_end(&self) -> Option<&front_end::State<OpeningMusicState>> {
        if let Some(opening) = self.opening() {
            return Some(&opening.snapshot.front.state);
        }
        let crate::ModeState::FrontEnd(front) = self.mode()? else {
            return None;
        };
        Some(&front.state)
    }

    #[must_use]
    pub fn played(&self) -> Option<&super::played::State> {
        if let Some(snapshot) = self.room_snapshot() {
            return Some(&snapshot.room);
        }
        let crate::ModeState::Played(room) = self.mode()? else {
            return None;
        };
        Some(room)
    }

    pub fn advance_front_end(
        &mut self,
        cut: front_end::Cut,
    ) -> Result<front_end::FrameReport, front_end::Fault> {
        match self.advance(SceneFrame::FrontEnd(cut).into()) {
            Ok(super::Bus {
                scene: Some(SceneOutputs::FrontEnd(report)),
                ..
            }) => Ok(*report),
            Err(ProductionFault::Unsupported(Unsupported::FrontEnd(fault))) => Err(fault),
            Ok(_) | Err(_) => Err(front_end::Fault::CheckpointContent),
        }
    }
}
