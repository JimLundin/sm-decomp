use super::{
    AdmissionFault, Production, ProductionFault, Rules, SceneContent, SceneFrame, SceneOutputs,
    Unsupported, played::front_end,
};
use flow::modes::OpeningMusicState;
use std::sync::Arc;

impl Production {
    pub fn power_on(
        battery: &::save_files::BatteryImage,
        content: Arc<front_end::CheckpointContent>,
        rules: front_end::Rules,
    ) -> Result<Self, AdmissionFault> {
        Self::admit_scene_state(
            crate::State {
                mode: Some(crate::ModeState::FrontEnd(Box::new(
                    front_end::Continuation {
                        state: front_end::State::AT_POWER_ON,
                    },
                ))),
                video: Some(Box::<crate::state::video::Video>::default().into()),
                cartridge: Some(Box::new(front_end::Cartridge::power_on(
                    &content.format,
                    battery,
                ))),
                ..crate::State::default()
            },
            SceneContent::FrontEnd(content),
            Rules {
                front_end: Some(rules),
                ..Rules::default()
            },
        )
    }

    #[must_use]
    pub fn front_end(&self) -> Option<&front_end::State<OpeningMusicState>> {
        let crate::ModeState::FrontEnd(front) = self.world().mode.as_ref()? else {
            return None;
        };
        Some(&front.state)
    }

    #[must_use]
    pub fn played(&self) -> Option<&super::played::State> {
        let crate::ModeState::Played(room) = self.world().mode.as_ref()? else {
            return None;
        };
        Some(room)
    }

    pub fn advance_front_end(
        &mut self,
        cut: front_end::Cut<'_>,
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
