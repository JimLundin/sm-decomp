use super::{Cartridge, Fault, Input, advance};
use crate::exact::save_files::{BatteryImage, EncodedRun, Format, IMAGE_BYTES, Unencodable};
use ::save_files::{
    CheckValue, Destination, MenuInspection, PendingAction, PlayerProfile, RestartPoint,
    RunSnapshot, SaveFilesState, Stored, StoredArea,
};
use save_files::{SaveCut, WriteStage};
use types::file_select::Slot;
use types::save_files::{Binding, Control, OpaqueValue};
use types::supplies::{Ammo, Selectable};
use types::{Area, ControllerButton, StationId};

#[test]
fn a_save_of_a_run_binding_start_is_refused_and_changes_nothing() {
    let format = Format::test_format();
    let mut state = Cartridge::power_on(&format, &BatteryImage::zeroed());
    state.state.activate(Slot::First);
    let decoded = format.decode(&EncodedRun::zeroed());
    let write = |files: &mut Cartridge, snapshot: &RunSnapshot| {
        let _ = advance(
            files,
            format.rules(),
            Input::Write {
                cut: SaveCut::CeresEscape {
                    area: Area::Ceres,
                    station: StationId(0),
                },
                run: snapshot,
                live_map: &snapshot.maps[Area::Ceres],
                stage: WriteStage::PayloadWritten,
            },
        )?;
        Ok(())
    };
    let before = state.clone();
    assert_eq!(
        write(
            &mut state,
            &shooting_with(&decoded, ControllerButton::Start)
        ),
        Err(Fault::Unencodable(Unencodable(ControllerButton::Start)))
    );
    assert_eq!(state, before);
    assert_eq!(
        write(&mut state, &shooting_with(&decoded, ControllerButton::X)),
        Ok(())
    );
}

fn shooting_with(run: &RunSnapshot, button: ControllerButton) -> RunSnapshot {
    let mut controls = run.profile.controls;
    controls[Control::Shoot] = Binding::Button(button);
    RunSnapshot {
        profile: PlayerProfile {
            controls,
            ..run.profile.clone()
        },
        ..run.clone()
    }
}

fn inspected_files(format: &Format) -> Cartridge {
    let image = BatteryImage::new(
        (0..IMAGE_BYTES)
            .map(|index| (index.wrapping_mul(53) ^ (index >> 4)).to_le_bytes()[0])
            .collect(),
    )
    .unwrap();
    let mut files = Cartridge::power_on(format, &image);
    files.state.commit(SaveFilesState {
        menu: MenuInspection::Inspected {
            valid: types::Set::default(),
            cursor: Slot::Second,
        },
        ..files.state.clone()
    });
    files.state.activate(Slot::Second);
    files
}

const fn unrecognized_restart(restart: RestartPoint) -> RestartPoint {
    RestartPoint {
        destination: Destination::Unrecognized(OpaqueValue::Word(0x9234)),
        area: StoredArea::Unrecognized(OpaqueValue::Byte(0xcd)),
        ..restart
    }
}

fn modelled(
    files: &Cartridge,
    run: RunSnapshot,
    pending: PendingAction,
    weapon: Option<Stored<Selectable>>,
) -> Box<Cartridge> {
    let prior_profile = run.profile;
    let mut model = files.clone();
    model.state.commit(SaveFilesState {
        run: Some(RunSnapshot {
            profile: PlayerProfile {
                weapon,
                ..prior_profile
            },
            ..run
        }),
        pending,
        ..files.state.clone()
    });
    Box::new(model)
}

#[test]
fn checkpoint_wire_preserves_the_save_state() {
    let format = Format::test_format();
    let files = inspected_files(&format);
    let decoded = format.decode(&EncodedRun::zeroed());
    let restarted = RunSnapshot {
        restart: unrecognized_restart(decoded.restart),
        ..decoded
    };
    for (pending, weapon) in [
        (PendingAction::Idle, None),
        (
            PendingAction::Choice(Slot::Second),
            Some(Stored::Known(Selectable::Ammo(Ammo::Missiles))),
        ),
        (
            PendingAction::Write {
                slot: Slot::Second,
                check: CheckValue(0x9876),
            },
            Some(Stored::Unrecognized(OpaqueValue::Word(0x8134))),
        ),
    ] {
        let model = modelled(&files, restarted.clone(), pending, weapon);
        let bytes = canonical::try_to_bytes(&model).unwrap();
        assert_eq!(
            canonical::from_bytes::<Box<Cartridge>>(&bytes).unwrap(),
            model
        );
    }
}

#[test]
fn confirming_the_remembered_slot_replaces_a_weak_selection() {
    use save_files::ChoiceStage;
    let format = Format::test_format();
    let mut weak = BatteryImage::zeroed();
    let selection = weak.as_mut_slice().get_mut(8172..8176).unwrap();
    selection.copy_from_slice(&[1, 0, 0, 0]);
    let mut files = Cartridge::power_on(&format, &weak);
    assert_eq!(files.state.cartridge.selection, Some(Slot::Second));
    assert_eq!(files.image(&format), Some(weak.clone()));
    let _ = advance(&mut files, format.rules(), Input::Menu).unwrap();
    assert_eq!(files.image(&format), Some(weak.clone()));
    let _ = advance(
        &mut files,
        format.rules(),
        Input::Choose(Slot::Second, ChoiceStage::SelectionWritten),
    )
    .unwrap();
    weak.as_mut_slice()
        .get_mut(8172..8176)
        .unwrap()
        .copy_from_slice(&[1, 0, 254, 255]);
    assert_eq!(files.image(&format), Some(weak));
}

#[test]
fn a_native_pending_write_restores_and_finishes_without_an_image() {
    use save_files::StorageRules;
    let format = Format::test_format();
    let rules = format.rules();
    let mut files = inspected_files(&format);
    let run = shooting_with(&rules.cleared().run, ControllerButton::Y);
    let mut native = Cartridge::from_saved_state(files.state.clone());
    let write = Input::Write {
        cut: SaveCut::CeresArrival,
        run: &run,
        live_map: &run.maps[Area::Ceres],
        stage: WriteStage::PayloadWritten,
    };
    for input in [
        write,
        Input::Hold,
        Input::Menu,
        Input::FinishWrite,
        Input::FinishWrite,
        Input::Menu,
    ] {
        let before = canonical::try_to_bytes(&native).unwrap();
        let mut resumed: Cartridge = canonical::from_bytes(&before).unwrap();
        let expected = advance(&mut files, rules, input);
        assert_eq!(advance(&mut resumed, rules, input), expected);
        assert_eq!(resumed.state, files.state);
        assert_eq!(resumed.image(&format), None);
        native = resumed;
    }
}
