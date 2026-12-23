use super::{Fault, Input, State, advance, power_on};
use crate::exact::save_files::{Format, Unencodable};
use ::save_files::{
    BatteryImage, CheckPair, Destination, EncodedRun, IMAGE_BYTES, MenuInspection, PendingAction,
    RunSnapshot, SaveFilesState, Stored, StoredArea,
};
use save_files::{SaveCut, SaveFormat, WriteStage};
use types::file_select::Slot;
use types::save_files::{Binding, Control, OpaqueValue};
use types::supplies::{Ammo, Selectable};
use types::{Area, ControllerButton, StationId};

#[test]
fn a_save_of_a_run_binding_start_is_refused_and_changes_nothing() {
    let format = Format::test_format();
    let mut state = power_on(&format, &BatteryImage::zeroed());
    state.active = Some(Slot::First);
    let mut run = format.decode(&EncodedRun::zeroed());
    let write = |files: &mut SaveFilesState, snapshot: &RunSnapshot| {
        advance(
            files,
            &format,
            Input::Write {
                cut: SaveCut::CeresEscape {
                    area: Area::Ceres,
                    station: StationId(0),
                },
                run: snapshot,
                live_map: &snapshot.maps[Area::Ceres],
                stage: WriteStage::PayloadWritten,
            },
        )
        .map(drop)
    };
    run.profile.controls[Control::Shoot] = Binding::Button(ControllerButton::Start);
    let before = state.clone();
    assert_eq!(
        write(&mut state, &run),
        Err(Fault::Unencodable(Unencodable(ControllerButton::Start)))
    );
    assert_eq!(state, before);
    run.profile.controls[Control::Shoot] = Binding::Button(ControllerButton::X);
    assert_eq!(write(&mut state, &run), Ok(()));
}

#[test]
fn checkpoint_wire_preserves_the_save_state() {
    let format = Format::test_format();
    let image = BatteryImage::new(
        (0..IMAGE_BYTES)
            .map(|index| (index.wrapping_mul(53) ^ (index >> 4)).to_le_bytes()[0])
            .collect(),
    )
    .unwrap();
    let mut state = State::new(SaveFilesState {
        menu: MenuInspection::Inspected,
        active: Some(Slot::Second),
        ..power_on(&format, &image)
    });
    let mut run = format.decode(&EncodedRun::zeroed());
    run.restart.destination = Destination::Unrecognized(OpaqueValue::Word(0x9234));
    run.restart.area = StoredArea::Unrecognized(OpaqueValue::Byte(0xcd));
    for (pending, weapon) in [
        (PendingAction::Idle, Stored::Known(None)),
        (
            PendingAction::Choice(Slot::Second),
            Stored::Known(Some(Selectable::Ammo(Ammo::Missiles))),
        ),
        (
            PendingAction::Write {
                slot: Slot::Second,
                pair: CheckPair {
                    sum: 0x9876,
                    complement: 0x6789,
                },
            },
            Stored::Unrecognized(OpaqueValue::Word(0x8134)),
        ),
    ] {
        run.profile.weapon = weapon;
        state.cartridge.run = Some(run.clone());
        state.cartridge.pending = pending;
        let model = Box::new(state.clone());
        let bytes = canonical::try_to_bytes(&model).unwrap();
        assert_eq!(
            canonical::from_bytes::<Box<crate::production::save_files::State>>(&bytes).unwrap(),
            model
        );
    }
}
