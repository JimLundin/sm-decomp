use super::{PictureScope, Selection, check_hall_publication, picture};
use crate::replay::{
    data_failure,
    played::{Run, ordinary, read_lock, rows::Turn, seed_controller, tests, witnesses},
    result::Outcome,
};
use game::production::{RoomAdmission, played};
use rooms::doors::Doors;
use session::progress::Progress;

#[derive(Clone)]
pub(in crate::replay::played) struct Witness {
    right: played::State,
    right_clock: played::frame::State,
    right_video: Box<played::room_video::RoomVideo>,
    right_progress: Progress,
    ordinary_turns: u64,
    dust_changes: u64,
}

impl Witness {
    pub(in crate::replay::played) fn advance(
        &mut self,
        cut: u64,
        (frame, room): (played::Frame<'_>, &RoomAdmission),
        (left, left_video, left_clock, progress, output): (
            &played::State,
            &played::room_video::RoomVideo,
            played::frame::State,
            &Progress,
            &played::Outputs,
        ),
    ) -> Result<(), Outcome> {
        if self.right.passage.doors == Doors::Play && !self.right.arrival.preparing() {
            self.ordinary_turns = self.ordinary_turns.saturating_add(1);
        }
        let previous_dust = self.right.samus.appearance.dust;
        let before = self.right_video.video.batch.oam;
        let used = self.right_video.video.batch.sprites;
        let right_output = self
            .right
            .step_with_shaft_picture_sink(
                (
                    &mut self.right_video,
                    &mut self.right_clock,
                    &mut self.right_progress,
                ),
                frame,
                (room, room.rules(), played::ShaftPictureSink::Discard),
            )
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!(
                    "paired played frame {}",
                    crate::replay::failure_text(&fault)
                ),
            })?;
        assert_eq!(self.right_clock, left_clock, "frame clock at {cut}");
        if self.right.samus.appearance.dust != previous_dust {
            self.dust_changes = self.dust_changes.saturating_add(1);
        }
        let video = &self.right_video;
        if cut >= 239
            && (video.pending_platform().is_some()
                || video.video.batch.oam != before
                || video.video.batch.sprites != used)
        {
            return Err(data_failure(
                Some(cut),
                "discarded shaft picture wrote the batch",
            ));
        }
        if cut == 239
            && (left_video.pending_platform().is_none()
                || left_video.video.batch.oam == video.video.batch.oam)
        {
            return Err(data_failure(
                Some(cut),
                "enabled shaft picture did not write the batch",
            ));
        }
        if self.right_progress != *progress {
            return Err(Outcome::Difference {
                cut,
                field: "paired.state.progress".into(),
            });
        }
        compare(cut, (left, &self.right), (output, &right_output))
    }
}

fn compare(
    cut: u64,
    (left, right): (&played::State, &played::State),
    (output, paired): (&played::Outputs, &played::Outputs),
) -> Result<(), Outcome> {
    macro_rules! fields {
        ($kind:literal, $a:expr, $b:expr; $($($field:ident).+),+ $(,)?) => {
            $(if $a.$($field).+ != $b.$($field).+ {
                return Err(Outcome::Difference {
                    cut,
                    field: concat!("paired.", $kind, ".", stringify!($($field).+)).into(),
                });
            })+
        };
    }

    if let (Some(left), Some(right)) = (&left.station.escape_shaft, &right.station.escape_shaft) {
        if left.actor_clocks.overlay().shake != right.actor_clocks.overlay().shake {
            return Err(Outcome::Difference {
                cut,
                field: "paired.state.station.escape_shaft.actor_clocks.overlay.shake".into(),
            });
        }
        fields!("state.station.escape_shaft", left, right; actor_clocks, effects);
    }
    fields!("state", left, right;
        samus, health, hud, camera, passage, station, quake,
        play_time, shaft_sound, arrival, palette,
    );
    fields!("output", output, paired;
        movement, sounds, contact, doors, health, hud, early_map_position,
        station.ceres_doors, station.shaft_actors, station.shaft_sound_offer, blackout_handoff, next_mode, quake,
    );
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn carried_shaft_gameplay_pairs_the_admitted_turns() -> Result<(), Outcome> {
    let sources = tests::sources();
    let lock = read_lock(&sources)?;
    let mut rows = super::super::super::open_rows(&sources, &lock, super::super::HALL)?;
    let mut previous = rows.record(0)?;
    let mut controller = seed_controller(&previous)?;
    let content = ordinary::Content {
        movement: crate::replay::movement::Content::load(&sources.rom)?,
        appearance: crate::replay::appearance::Content::load(&sources.rom)?,
    };
    let witnesses = witnesses::indexed()?;
    let mut run = Run::from_record(&previous, &content, &witnesses)?;
    run.picture_scope = PictureScope::ShaftActors;
    let mut checked_pictures = 0_usize;
    for cut in 1..=434 {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        let turn = Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        };
        let prior = if cut > 224 { Some(run.clone()) } else { None };
        turn.fields(&mut run)?;
        if let Some(prior) = prior {
            let selected = Selection::at(&witnesses, &turn)?;
            check_hall_publication(&prior, &run, cut, selected.writer)?;
            let retained = usize::from(witnesses.shaft()?.locked_prefix);
            let (physical, _) = picture(
                (&run.room_video, &prior.room_video),
                &turn,
                &selected,
                retained,
            )?;
            checked_pictures = checked_pictures.saturating_add(physical.len());
        } else {
            turn.fields(&mut run)?;
        }
        if cut == 224 {
            run.paired_gameplay = Some(Witness {
                right: run.state.clone(),
                right_video: run.room_video.clone(),
                right_clock: run.clock,
                right_progress: run.progress.clone(),
                ordinary_turns: 0,
                dust_changes: 0,
            });
        }
        controller = controller.read(&current);
        previous = current;
    }
    let pair = run.paired_gameplay.expect("shaft pair admitted at cut 224");
    if pair.ordinary_turns == 0 || pair.dust_changes == 0 || checked_pictures == 0 {
        return Err(data_failure(
            Some(434),
            "paired gameplay route or physical picture coverage",
        ));
    }
    tests::diagnostic(format_args!(
        "paired 210 cuts, ordinary {}, dust changes {}, positive picture fields {checked_pictures}",
        pair.ordinary_turns, pair.dust_changes,
    ));
    Ok(())
}
