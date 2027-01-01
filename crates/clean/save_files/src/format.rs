use crate::state::{BatteryImage, Cartridge, CompletionMark, EncodedRun, RunSnapshot};

pub trait SaveFormat {
    fn completed_mark(&self) -> CompletionMark;

    fn incomplete_mark(&self) -> CompletionMark;

    fn encode(&self, run: &RunSnapshot) -> Result<EncodedRun, types::ControllerButton>;

    fn decode(&self, payload: &EncodedRun) -> RunSnapshot;

    fn cartridge(&self, image: &BatteryImage) -> Cartridge;

    fn image(&self, cartridge: &Cartridge) -> BatteryImage;
}
