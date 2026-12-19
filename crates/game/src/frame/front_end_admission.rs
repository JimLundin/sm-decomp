use super::{
    AdmissionFault, Production, ProductionFault, Rules, SceneContent, SceneFrame, SceneOutputs,
    Unsupported, played::front_end,
};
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
                video: Some(Box::new(crate::exact::encode::dma::power_on()).into()),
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
    pub fn front_end(&self) -> Option<&front_end::State> {
        let crate::ModeState::FrontEnd(front) = self.world().mode.as_ref()? else {
            return None;
        };
        Some(&front.state)
    }

    pub fn advance_front_end(
        &mut self,
        cut: front_end::Cut<'_>,
    ) -> Result<front_end::FrameReport, front_end::Fault> {
        let output = match self.advance(SceneFrame::FrontEnd(cut).into()) {
            Ok(output) => output,
            Err(ProductionFault::Unsupported(Unsupported::FrontEnd(fault))) => return Err(fault),
            Err(_) => return Err(front_end::Fault::CheckpointContent),
        };
        let Some(SceneOutputs::FrontEnd(report)) = output.scene else {
            return Err(front_end::Fault::CheckpointContent);
        };
        Ok(*report)
    }
}
