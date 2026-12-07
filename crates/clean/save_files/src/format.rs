use crate::state::{BatteryImage, Cartridge, EncodedRun, RunSnapshot};
use types::save_files::CompletionMark;

pub trait SaveFormat {
    fn completed_mark(&self) -> CompletionMark;

    fn incomplete_mark(&self) -> CompletionMark;

    fn encode(&self, run: &RunSnapshot) -> EncodedRun;

    fn decode(&self, payload: &EncodedRun) -> RunSnapshot;

    fn cartridge(&self, image: &BatteryImage) -> Cartridge;

    fn image(&self, cartridge: &Cartridge) -> BatteryImage;
}
