use super::{Run, open_rows, ordinary, read_lock, seed_controller};
use crate::replay::result::Outcome;
use game::production::played::station::ActorFault;
use game::production::played::{Fault, Outputs};
use game::production::{AdmissionFault, RoomAdmission};

const RETURN: &str = "chain-any-0006-E0B5";
const HALL: &str = "chain-any-0010-DF8D";
const SHAFT: &str = "chain-any-0011-DF45";
const HALL_START: u64 = 2631;
const SHAFT_START: u64 = 2910;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn shaft_actor_checkpoints_continue_from_the_live_return() -> Result<(), Outcome> {
    let sources = super::tests::sources();
    let lock = read_lock(&sources)?;
    let content = ordinary::Content::load(&sources.rom)?;
    let mut rows = open_rows(&sources, &lock, RETURN)?;
    let start = 1270_u64;
    let mut previous = rows.record(start)?;
    let witnesses = crate::replay::played::witnesses::indexed()?;
    let mut live = Run::from_record(&previous, &content, &witnesses)?;
    let mut controller = seed_controller(&previous)?;
    let mut restored: Vec<((&str, u64), Run<'_>)> = Vec::new();
    let mut placement = Vec::new();
    let mut reach = Vec::new();
    let checkpoints = [
        (HALL, 222),
        (HALL, 224),
        (HALL, 225),
        (HALL, 234),
        (HALL, 235),
        (HALL, 238),
        (HALL, 239),
        (HALL, 240),
        (HALL, 241),
        (HALL, 278),
        (SHAFT, 0),
        (SHAFT, 33),
        (SHAFT, 34),
        (SHAFT, 93),
        (SHAFT, 94),
        (SHAFT, 96),
        (SHAFT, 162),
        (SHAFT, 163),
        (SHAFT, 164),
    ];

    let mut suffix_cuts = 0_usize;
    for cut in start.saturating_add(1)..=SHAFT_START + 165 {
        let current = rows.record(cut)?;
        assert_eq!(current.video_frame, previous.video_frame.wrapping_add(1));
        let (row, local) = rows.place(cut)?;
        let place = (row.as_str(), local);
        let turn = super::rows::Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place,
        };
        let super::TurnOutput { fields, outputs } = live.step_with_outputs(&turn)?;
        check_work_edge(place, &current, &outputs);
        suffix_cuts = suffix_cuts.saturating_add(restored.len());
        for ((origin, origin_cut), run) in &mut restored {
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
        if place == (SHAFT, 163) {
            check_admission(&live);
        }
        if let Some(&checkpoint) = checkpoints.iter().find(|&&checkpoint| checkpoint == place) {
            restored.push((checkpoint, live.restore_room(cut)?));
        }
        controller = controller.read(&current);
        previous = current;
    }

    assert_eq!(placement, [HALL_START + 169]);
    assert_eq!(reach, [SHAFT_START + 164]);
    assert_eq!(restored.len(), checkpoints.len());
    super::tests::diagnostic(format_args!(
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
    assert_eq!(
        admit(content, live.played.rules().clone()).restore(&saved),
        Err(AdmissionFault::ContentChanged)
    );
    let mut live_content = live.played.content().clone();
    let graphics = std::sync::Arc::make_mut(live_content.graphics.as_mut().unwrap());
    graphics.shaft.overlay.0.first_mut().unwrap().0[0][0] ^= 1;
    assert_eq!(
        admit(live_content, live.played.rules().clone()).restore(&saved),
        Err(AdmissionFault::ContentChanged)
    );
    let mut rules = live.played.rules().clone();
    rules.ceres.reach = rules.ceres.reach.saturating_add(1);
    assert_eq!(
        admit(live.played.content().clone(), rules).restore(&saved),
        Err(AdmissionFault::RulesChanged)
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
    assert_eq!(
        live.played.restore(&live_saved),
        Err(AdmissionFault::Played(Fault::Actor(
            ActorFault::SHAFT_CURSOR
        )))
    );
}

fn check_work_edge(place: (&str, u64), record: &oracle_record::FrameRecord, outputs: &Outputs) {
    match place {
        (HALL, 239) => {
            assert!(!super::finished(record));
            assert!(matches!(outputs.station.shaft_actors, Some(turn) if turn.figure.is_some()));
        }
        (HALL, 240) => {
            assert!(super::finished(record));
            assert!(outputs.station.shaft_actors.is_none());
        }
        (HALL, 241) => {
            assert!(matches!(outputs.station.shaft_actors, Some(turn) if turn.burst.is_some()));
        }
        _ => {}
    }
}
