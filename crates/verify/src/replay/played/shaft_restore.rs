#![cfg(test)]

use super::Run;
use super::rows::RowLocation;
use crate::replay::result::Outcome;
use game::production::played::station::ActorFault;
use game::production::played::{Fault, Outputs};
use game::production::{AdmissionFault, RoomAdmission, RoomSnapshot};
use oracle_record::NmiKind;

const RETURN: &str = "chain-any-0006-E0B5";
const HALL: &str = "chain-any-0010-DF8D";
const SHAFT: &str = "chain-any-0011-DF45";
const HALL_START: u64 = 2631;
const SHAFT_START: u64 = 2910;

const HALL_CHECKPOINTS: [u64; 10] = [222, 224, 225, 234, 235, 238, 239, 240, 241, 278];
const SHAFT_CHECKPOINTS: [u64; 9] = [0, 33, 34, 93, 94, 96, 162, 163, 164];

struct Restored<'a> {
    origin: RowLocation<String>,
    run: Run<'a>,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_actor_checkpoints_continue_from_the_live_return() -> Result<(), Outcome> {
    let fixture = super::tests::RoomFixture::load()?;
    let start = 1270_u64;
    let (mut live, mut rows, previous) = fixture.start(RETURN, start)?;
    let mut cursor = super::RoomTurnCursor::seeded(previous)?;
    let mut checkpoints = Checkpoints::default();
    let mut edges = WorkEdges::default();
    for cut in start.saturating_add(1)..=SHAFT_START + 165 {
        let current = rows.record(cut)?;
        check_next_frame(&cursor.previous, &current);
        let place = rows.place(cut)?;
        let turn = cursor.turn(current, cut, place);
        let direct = live.step_with_outputs(&turn)?;
        let outputs = &direct.outputs;
        check_work_edge(turn.place.borrowed(), &turn.current, outputs);
        checkpoints.check(&live, &turn, &direct)?;
        edges.observe(cut, outputs);
        if turn.place.borrowed() == RowLocation::new(SHAFT, 163) {
            check_admission(&live);
        }
        if let Some(origin) = checkpoint_origin(turn.place.borrowed()) {
            checkpoints.retain(Restored {
                origin,
                run: live.restore_room(cut)?,
            });
        }
        cursor.finish(turn.current);
    }
    report_checkpoints(&edges, checkpoints.restored.len(), checkpoints.suffix_cuts);
    Ok(())
}

#[derive(Default)]
struct Checkpoints<'a> {
    restored: Vec<Restored<'a>>,
    suffix_cuts: usize,
}

impl<'a> Checkpoints<'a> {
    fn check(
        &mut self,
        live: &Run,
        turn: &super::rows::Turn,
        direct: &super::TurnOutput,
    ) -> Result<(), Outcome> {
        self.suffix_cuts = self.suffix_cuts.saturating_add(self.restored.len());
        check_checkpoints(&mut self.restored, live, turn, direct)
    }

    fn retain(&mut self, checkpoint: Restored<'a>) {
        self.restored.push(checkpoint);
    }
}

fn checkpoint_origin(
    RowLocation { row, local_cut }: RowLocation<&str>,
) -> Option<RowLocation<String>> {
    let checkpoints = match row {
        HALL => HALL_CHECKPOINTS.as_slice(),
        SHAFT => SHAFT_CHECKPOINTS.as_slice(),
        _ => [].as_slice(),
    };
    if checkpoints.contains(&local_cut) {
        Some(RowLocation::new(row.to_owned(), local_cut))
    } else {
        None
    }
}

#[derive(Default)]
struct WorkEdges {
    placement: Vec<u64>,
    reach: Vec<u64>,
}

impl WorkEdges {
    fn observe(&mut self, cut: u64, outputs: &Outputs) {
        if outputs.station.shaft_overlay_placement.is_some() {
            self.placement.push(cut);
        }
        if outputs.blackout_handoff.is_some() {
            self.reach.push(cut);
        }
    }
}

fn report_checkpoints(edges: &WorkEdges, restored: usize, suffix_cuts: usize) {
    assert_eq!(edges.placement, [HALL_START + 169]);
    assert_eq!(edges.reach, [SHAFT_START + 164]);
    assert_eq!(
        restored,
        HALL_CHECKPOINTS.len().strict_add(SHAFT_CHECKPOINTS.len())
    );
    super::tests::diagnostic(&format!(
        "SHAFT RESTORE {restored} checkpoints, {suffix_cuts} matching suffix cuts through shaft/165, placement hall/169, reach shaft/164"
    ));
}

fn check_next_frame(previous: &oracle_record::FrameRecord, current: &oracle_record::FrameRecord) {
    assert_eq!(current.video_frame, previous.video_frame.wrapping_add(1));
}

fn check_checkpoints(
    restored: &mut [Restored],
    live: &Run,
    turn: &super::rows::Turn,
    direct: &super::TurnOutput,
) -> Result<(), Outcome> {
    for checkpoint in restored {
        check_restored(checkpoint, live, turn, direct)?;
    }
    Ok(())
}

fn check_restored(
    Restored {
        origin: checkpoint,
        run,
    }: &mut Restored,
    live: &Run,
    turn: &super::rows::Turn,
    direct: &super::TurnOutput,
) -> Result<(), Outcome> {
    let RowLocation {
        row: origin,
        local_cut: origin_cut,
    } = checkpoint;
    let RowLocation {
        row,
        local_cut: local,
    } = turn.place.borrowed();
    let super::TurnOutput {
        fields: replayed,
        outputs: effects,
    } = run.step_with_outputs(turn)?;
    assert!(
        replayed == direct.fields,
        "{origin}/{origin_cut} ordered observations at {row}/{local}"
    );
    assert!(
        effects == direct.outputs,
        "{origin}/{origin_cut} production outputs at {row}/{local}"
    );
    assert!(
        run.view().unwrap().state == live.view().unwrap().state,
        "{origin}/{origin_cut} production State at {row}/{local}"
    );
    assert!(
        run.return_timing == live.return_timing && run.warning_picture == live.warning_picture,
        "{origin}/{origin_cut} retained runner at {row}/{local}"
    );
    Ok(())
}

fn check_admission(live: &Run) {
    let saved = live.production.save().unwrap();
    refuse_changed_content(live, &saved);
    refuse_changed_rules(live, &saved);
    refuse_corrupt_cursor(live);
}

fn admit(
    content: game::production::played::Content,
    rules: game::production::played::Rules,
) -> RoomAdmission {
    RoomAdmission::new(content, rules).unwrap()
}

fn refuse_changed_content(live: &Run, saved: &game::production::SavedProduction) {
    let mut content = live.played.content().clone();
    content.shaft_track.as_mut().unwrap().reverse();
    assert_restore_fault(
        &admit(content, live.played.rules().clone()).restore(saved),
        &AdmissionFault::ContentChanged,
    );
    let mut live_content = live.played.content().clone();
    let graphics = live_content.graphics.as_mut().unwrap();
    let data::assets::art::TileSheet(overlay) = &mut graphics.shaft.overlay;
    let first_byte = overlay
        .first_mut()
        .and_then(|data::assets::art::Tile(rows)| rows.first_mut())
        .and_then(|row| row.first_mut())
        .unwrap();
    *first_byte ^= 1;
    assert_restore_fault(
        &admit(live_content, live.played.rules().clone()).restore(saved),
        &AdmissionFault::ContentChanged,
    );
}

fn refuse_changed_rules(live: &Run, saved: &game::production::SavedProduction) {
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
        &admit(live.played.content().clone(), rules).restore(saved),
        &AdmissionFault::RulesChanged,
    );
}

fn refuse_corrupt_cursor(live: &Run) {
    let current = live.view().unwrap();
    let shaft = current.state.station.escape_shaft.as_ref().unwrap();
    let corrupt = cursor_at(
        current.state,
        shaft,
        live.played
            .content()
            .shaft_track
            .as_ref()
            .unwrap()
            .samples()
            .len(),
    );
    let live_saved = live
        .played
        .save(&game::production::RoomSnapshot {
            room: corrupt,
            video: Box::new(current.video.clone()),
            cartridge: live.production.cartridge().cloned().map(Box::new),
            clock: current.clock,
            progress: current.progress.clone(),
        })
        .unwrap();
    assert_restore_fault(
        &live.played.restore(&live_saved),
        &AdmissionFault::Played(Fault::Actor(ActorFault::SHAFT_CURSOR)),
    );
}

fn cursor_at(
    state: &game::production::played::State,
    shaft: &game::production::played::shaft::EscapeShaft,
    next: usize,
) -> game::production::played::State {
    game::production::played::State {
        station: game::production::played::station::State {
            escape_shaft: Some(game::production::played::shaft::EscapeShaft {
                rotation: actors::shaft::rotation::ShaftRotation {
                    next,
                    ..shaft.rotation
                },
                ..shaft.clone()
            }),
            ..state.station.clone()
        },
        ..state.clone()
    }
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
            assert_ne!(super::tests::nmi_kind(record), Some(NmiKind::Requested));
            assert_ne!(
                outputs.station.shaft_actors.and_then(|turn| turn.figure),
                None
            );
        }
        RowLocation {
            row: HALL,
            local_cut: 240,
        } => {
            assert_eq!(super::tests::nmi_kind(record), Some(NmiKind::Requested));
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
