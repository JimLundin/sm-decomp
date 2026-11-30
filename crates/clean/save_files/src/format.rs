use types::save_files::{BatteryImage, Cartridge, CompletionMark, EncodedRun, RunSnapshot};

pub trait SaveFormat {
    fn completed_mark(&self) -> CompletionMark;

    fn incomplete_mark(&self) -> CompletionMark;

    fn encode(&self, run: &RunSnapshot) -> EncodedRun;

    fn decode(&self, payload: &EncodedRun) -> RunSnapshot;

    fn cartridge(&self, image: &BatteryImage) -> Cartridge;

    fn image(&self, cartridge: &Cartridge) -> BatteryImage;
}
