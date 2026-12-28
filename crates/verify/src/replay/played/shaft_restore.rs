#![cfg(test)]

use super::rows::RowLocation;
use super::{Run, open_rows, ordinary, read_lock};
use crate::replay::result::Outcome;
use game::production::played::station::ActorFault;
use game::production::played::{Fault, Outputs};
use game::production::{AdmissionFault, RoomAdmission, RoomSnapshot};

const RETURN: &str = "chain-any-0006-E0B5";
const HALL: &str = "chain-any-0010-DF8D";
const SHAFT: &str = "chain-any-0011-DF45";
const HALL_START: u64 = 2631;
const SHAFT_START: u64 = 2910;

struct Restored<'a> {
    origin: RowLocation<&'static str>,
    run: Run<'a>,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_actor_checkpoints_continue_from_the_live_return() -> Result<(), Outcome> {
    let sources = super::tests::sources();
    let lock = read_lock(&sources)?;
    let content = ordinary::Content::load(&sources.rom)?;
    let mut rows = open_rows(&sources, &lock, RETURN)?;
    let start = 1270_u64;
    let previous = rows.record(start)?;
    let witnesses = crate::replay::played::witnesses::indexed()?;
    let mut live = Run::from_record(&previous, &content, &witnesses)?;
    let mut cursor = super::RoomTurnCursor::seeded(previous)?;
    let mut restored: Vec<Restored<'_>> = Vec::new();
    let mut placement = Vec::new();
    let mut reach = Vec::new();
    let hall_checkpoints = [222, 224, 225, 234, 235, 238, 239, 240, 241, 278];
    let shaft_checkpoints = [0, 33, 34, 93, 94, 96, 162, 163, 164];

    let mut suffix_cuts = 0_usize;
    for cut in start.saturating_add(1)..=SHAFT_START + 165 {
        let current = rows.record(cut)?;
        let expected_frame = cursor.previous.video_frame.wrapping_add(1);
        assert_eq!(current.video_frame, expected_frame);
        let located = rows.place(cut)?;
        let place = located.borrowed();
        let RowLocation {
            row,
            local_cut: local,
        } = place;
        let turn = super::rows::Turn {
            controller: cursor.controller,
            previous: &cursor.previous,
            current: &current,
            cut,
            place,
        };
        let super::TurnOutput { fields, outputs } = live.step_with_outputs(&turn)?;
        check_work_edge(place, &current, &outputs);
        suffix_cuts = suffix_cuts.saturating_add(restored.len());
        for Restored {
            origin: checkpoint,
            run,
        } in &mut restored
        {
            let RowLocation {
                row: origin,
                local_cut: origin_cut,
            } = checkpoint;
            let super::TurnOutput {
                fields: replayed,
                outputs: effects,
            } = run.step_with_outputs(&turn)?;
            assert!(
                replayed == fields,
                "{origin}/{origin_cut} ordered observations at {row}/{local}"
            );
            assert!(
                effects == outputs,
                "{origin}/{origin_cut} production outputs at {row}/{local}"
            );
            assert!(
                run.view().unwrap().state == live.view().unwrap().state,
                "{origin}/{origin_cut} production State at {row}/{local}"
            );
            assert!(
                run.return_timing == live.return_timing
                    && run.warning_picture == live.warning_picture,
                "{origin}/{origin_cut} retained runner at {row}/{local}"
            );
        }

        if outputs.station.shaft_overlay_placement.is_some() {
            placement.push(cut);
        }
        if outputs.blackout_handoff.is_some() {
            reach.push(cut);
        }
        if place == RowLocation::new(SHAFT, 163) {
            check_admission(&live);
        }
        let checkpoint_row = match row {
            HALL if hall_checkpoints.contains(&local) => Some(HALL),
            SHAFT if shaft_checkpoints.contains(&local) => Some(SHAFT),
            _ => None,
        };
        if let Some(origin) = checkpoint_row {
            restored.push(Restored {
                origin: RowLocation::new(origin, local),
                run: live.restore_room(cut)?,
            });
        }
        cursor.finish(current);
    }

    assert_eq!(placement, [HALL_START + 169]);
    assert_eq!(reach, [SHAFT_START + 164]);
    assert_eq!(
        restored.len(),
        hall_checkpoints.len() + shaft_checkpoints.len()
    );
    super::tests::diagnostic(&format!(
        "SHAFT RESTORE {} checkpoints, {suffix_cuts} matching suffix cuts through shaft/165, placement hall/169, reach shaft/164",
        restored.len(),
    ));
    Ok(())
}

fn check_admission(live: &Run<'_>) {
    let current = live.view().unwrap();
    let saved = live.production.save().unwrap();
    let admit = |content, rules| RoomAdmission::new(content, rules).unwrap();
    let mut content = live.played.content().clone();
    content.shaft_track.as_mut().unwrap().reverse();
    assert_restore_fault(
        &admit(content, live.played.rules().clone()).restore(&saved),
        &AdmissionFault::ContentChanged,
    );
    let mut live_content = live.played.content().clone();
    let graphics = std::sync::Arc::make_mut(live_content.graphics.as_mut().unwrap());
    graphics.shaft.overlay.0.first_mut().unwrap().0[0][0] ^= 1;
    assert_restore_fault(
        &admit(live_content, live.played.rules().clone()).restore(&saved),
        &AdmissionFault::ContentChanged,
    );
    let live_rules = live.played.rules();
    let ceres = live_rules.ceres;
    let rules = game::production::played::Rules {
        ceres: actors::population::rules::Rules {
            reach: ceres.reach.saturating_add(1),
            ..ceres
        },
        ..live_rules.clone()
    };
    assert_restore_fault(
        &admit(live.played.content().clone(), rules).restore(&saved),
        &AdmissionFault::RulesChanged,
    );
    let mut corrupt = current.state.clone();
    corrupt.station.escape_shaft.as_mut().unwrap().rotation.next =
        live.played.content().shaft_track.as_ref().unwrap().len();
    let live_saved = live
        .played
        .save((
            &corrupt,
            current.video,
            live.production.state().cartridge.as_deref(),
            current.clock,
            current.progress,
        ))
        .unwrap();
    assert_restore_fault(
        &live.played.restore(&live_saved),
        &AdmissionFault::Played(Fault::Actor(ActorFault::SHAFT_CURSOR)),
    );
}

fn check_work_edge(
    place: RowLocation<&str>,
    record: &oracle_record::FrameRecord,
    outputs: &Outputs,
) {
    match place {
        RowLocation {
            row: HALL,
            local_cut: 239,
        } => {
            assert!(!super::finished(record));
            assert_ne!(
                outputs.station.shaft_actors.and_then(|turn| turn.figure),
                None
            );
        }
        RowLocation {
            row: HALL,
            local_cut: 240,
        } => {
            assert!(super::finished(record));
            assert_eq!(outputs.station.shaft_actors, None);
        }
        RowLocation {
            row: HALL,
            local_cut: 241,
        } => {
            assert_ne!(
                outputs.station.shaft_actors.and_then(|turn| turn.burst),
                None
            );
        }
        _ => {}
    }
}

#[track_caller]
fn assert_restore_fault(
    observed: &Result<RoomSnapshot, AdmissionFault>,
    expected: &AdmissionFault,
) {
    assert_eq!(observed.as_ref().err(), Some(expected));
}
