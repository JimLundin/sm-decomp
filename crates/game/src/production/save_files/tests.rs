use super::{SaveFilesPin, State, power_on};
use crate::exact::save_files::Format;
use canonical::model::{Model, Pinned};
use save_files::SaveFormat;
use types::file_select::Slot;
use types::save_files::{
    BatteryImage, CheckPair, Destination, EncodedRun, IMAGE_BYTES, MenuInspection, OpaqueValue,
    PendingAction, StoredArea,
};

#[test]
fn checkpoint_wire_preserves_the_save_state_and_holds_its_pin() {
    let format = Format::test_format();
    let image = BatteryImage::new(
        (0..IMAGE_BYTES)
            .map(|index| (index.wrapping_mul(53) ^ (index >> 4)).to_le_bytes()[0])
            .collect(),
    )
    .unwrap();
    let mut state = State::new(power_on(&format, &image));
    state.cartridge.menu = MenuInspection::Inspected;
    state.cartridge.active = Some(Slot::Second);
    state.menu_cursor = Some(Slot::Third);
    let mut run = format.decode(&EncodedRun::zeroed());
    run.restart.destination = Destination::Unrecognized(OpaqueValue::Word(0x9234));
    run.restart.area = StoredArea::Unrecognized(OpaqueValue::Byte(0xcd));
    state.cartridge.run = Some(run);
    let mut fixture = Vec::new();
    for pending in [
        PendingAction::Idle,
        PendingAction::Choice(Slot::Second),
        PendingAction::Write {
            slot: Slot::Second,
            pair: CheckPair {
                sum: 0x9876,
                complement: 0x6789,
            },
        },
    ] {
        state.cartridge.pending = pending;
        let model = Model::<SaveFilesPin>(Box::new(state.clone()));
        let bytes = canonical::to_bytes(&model);
        assert_eq!(
            canonical::from_bytes::<Model<SaveFilesPin>>(&bytes).unwrap(),
            model
        );
        fixture.extend(bytes);
    }
    let digest = data::rom::sha256(&fixture);
    assert_eq!(
        u64::from_le_bytes(*digest.first_chunk().unwrap()),
        SaveFilesPin::SHAPE
    );
}
