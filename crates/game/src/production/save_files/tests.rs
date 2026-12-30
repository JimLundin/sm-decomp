use super::{Fault, Input, State, advance, power_on};
use crate::exact::save_files::{Format, Unencodable};
use ::save_files::{
    BatteryImage, CheckPair, Destination, EncodedRun, IMAGE_BYTES, MenuInspection, PendingAction,
    PlayerProfile, RestartPoint, RunSnapshot, SaveFilesState, Stored, StoredArea,
};
use save_files::{SaveCut, SaveFormat, WriteStage};
use types::file_select::Slot;
use types::save_files::{Binding, Control, OpaqueValue};
use types::supplies::{Ammo, Selectable};
use types::{Area, ControllerButton, StationId};

#[test]
fn a_save_of_a_run_binding_start_is_refused_and_changes_nothing() {
    let format = Format::test_format();
    let mut state = SaveFilesState {
        active: Some(Slot::First),
        ..power_on(&format, &BatteryImage::zeroed())
    };
    let decoded = format.decode(&EncodedRun::zeroed());
    let write = |files: &mut SaveFilesState, snapshot: &RunSnapshot| {
        let _ = advance(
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

fn inspected_files(format: &Format) -> SaveFilesState {
    let image = BatteryImage::new(
        (0..IMAGE_BYTES)
            .map(|index| (index.wrapping_mul(53) ^ (index >> 4)).to_le_bytes()[0])
            .collect(),
    )
    .unwrap();
    SaveFilesState {
        menu: MenuInspection::Inspected,
        active: Some(Slot::Second),
        ..power_on(format, &image)
    }
}

const fn unrecognized_restart(restart: RestartPoint) -> RestartPoint {
    RestartPoint {
        destination: Destination::Unrecognized(OpaqueValue::Word(0x9234)),
        area: StoredArea::Unrecognized(OpaqueValue::Byte(0xcd)),
        ..restart
    }
}

fn modelled(
    files: &SaveFilesState,
    run: RunSnapshot,
    pending: PendingAction,
    weapon: Stored<Option<Selectable>>,
) -> Box<State> {
    let prior_profile = run.profile;
    Box::new(State::new(SaveFilesState {
        run: Some(RunSnapshot {
            profile: PlayerProfile {
                weapon,
                ..prior_profile
            },
            ..run
        }),
        pending,
        ..files.clone()
    }))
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
        let model = modelled(&files, restarted.clone(), pending, weapon);
        let bytes = canonical::try_to_bytes(&model).unwrap();
        assert_eq!(
            canonical::from_bytes::<Box<crate::production::save_files::State>>(&bytes).unwrap(),
            model
        );
    }
}
