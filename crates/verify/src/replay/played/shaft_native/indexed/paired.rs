use super::{PictureScope, Selection, check_hall_publication, picture};
use crate::replay::{
    data_failure,
    played::{Run, ordinary, read_lock, rows::Turn, seed_controller, tests, witnesses},
    result::Outcome,
};
use game::production::{RoomAdmission, played};
use game::state::video::Scroll;
use rooms::doors::Doors;

#[derive(Clone)]
pub(in crate::replay::played) struct Witness {
    right: played::State,
    right_clock: played::frame::State,
    right_video: Box<played::room_video::RoomVideo>,
    ordinary_turns: u64,
    dust_changes: u64,
    front: Option<FrontScrollEvidence>,
}

#[derive(Clone, Copy)]
enum RoomRoute {
    Ordinary,
    Passage,
}

#[derive(Clone, Default)]
struct FrontScrollEvidence {
    enabled: Scroll,
    ordinary: u64,
    passage: u64,
}

impl FrontScrollEvidence {
    fn compare(
        &mut self,
        cut: u64,
        route: RoomRoute,
        (seed, enabled, disabled): (Scroll, Scroll, Scroll),
    ) -> Result<(), Outcome> {
        if seed != disabled {
            return Err(data_failure(Some(cut), "discarded front scroll changed"));
        }
        if enabled != self.enabled && enabled != disabled {
            let count = match route {
                RoomRoute::Ordinary => &mut self.ordinary,
                RoomRoute::Passage => &mut self.passage,
            };
            *count = count.saturating_add(1);
        }
        self.enabled = enabled;
        Ok(())
    }
}

impl Witness {
    pub(in crate::replay::played) fn advance(
        &mut self,
        cut: u64,
        (frame, room): (played::Frame<'_>, &RoomAdmission),
        (left, left_video, left_clock, output): (
            &played::State,
            &played::room_video::RoomVideo,
            played::frame::State,
            &played::Outputs,
        ),
    ) -> Result<(), Outcome> {
        let route = if self.right.passage.doors == Doors::Play && !self.right.arrival.preparing() {
            self.ordinary_turns = self.ordinary_turns.saturating_add(1);
            RoomRoute::Ordinary
        } else {
            RoomRoute::Passage
        };
        let previous_dust = self.right.samus.appearance.dust;
        let before = self.right_video.video.batch.oam;
        let used = self.right_video.video.batch.sprites;
        let before_scroll = self.right_video.video.batch.registers.scroll[0];
        let sinks = if self.front.is_some() {
            (
                played::ShaftPictureSink::Encode,
                played::FrontScrollSink::Discard,
            )
        } else {
            (
                played::ShaftPictureSink::Discard,
                played::FrontScrollSink::Encode,
            )
        };
        let right_output = self
            .right
            .step_with_picture_sinks(
                (&mut self.right_video, &mut self.right_clock),
                frame,
                (room, room.rules()),
                sinks,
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
        if let Some(front) = &mut self.front {
            front.compare(
                cut,
                route,
                (
                    before_scroll,
                    left_video.video.batch.registers.scroll[0],
                    video.video.batch.registers.scroll[0],
                ),
            )?;
            return compare(cut, (left, &self.right), (output, &right_output));
        }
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
    fields!("state", left, right; samus.movement.jump_held, samus.last_draw_jump);
    fields!("state", left, right;
        samus, health, hud, camera, exposure, progress, passage, station, quake,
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
        if cut > 224 {
            let prior = run.clone();
            turn.fields(&mut run)?;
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
                ordinary_turns: 0,
                dust_changes: 0,
                front: None,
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

#[test]
#[ignore = "pinned record cache and player ROM"]
fn carried_passage_jump_history_without_front_scroll_writes() -> Result<(), Outcome> {
    let sources = tests::sources();
    let lock = read_lock(&sources)?;
    let mut rows = super::super::super::open_rows(&sources, &lock, "chain-any-0009-DFD7")?;
    let mut previous = rows.record(0)?;
    let mut controller = seed_controller(&previous)?;
    let content = ordinary::Content {
        movement: crate::replay::movement::Content::load(&sources.rom)?,
        appearance: crate::replay::appearance::Content::load(&sources.rom)?,
    };
    let witnesses = witnesses::indexed()?;
    let mut run = Run::from_record(&previous, &content, &witnesses)?;
    run.paired_gameplay = Some(Witness {
        right: run.state.clone(),
        right_video: run.room_video.clone(),
        right_clock: run.clock,
        ordinary_turns: 0,
        dust_changes: 0,
        front: Some(FrontScrollEvidence {
            enabled: run.room_video.video.batch.registers.scroll[0],
            ..FrontScrollEvidence::default()
        }),
    });
    let mut history_checks = 0_usize;
    for cut in 1..=330 {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        let turn = Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        };
        turn.fields(&mut run)?;
        if cut >= 171 {
            history_checks = history_checks.saturating_add(check_jump(&turn, &run, &content)?);
        }
        if cut == 291 {
            restore_front_pair(&mut run, cut)?;
        }
        controller = controller.read(&current);
        previous = current;
    }
    let front = run
        .paired_gameplay
        .and_then(|pair| pair.front)
        .expect("front-scroll pair");
    tests::diagnostic(format_args!(
        "paired 330 cuts, native jump fields {history_checks}, enabled front-scroll changes ordinary {} passage {}",
        front.ordinary, front.passage,
    ));
    if front.ordinary == 0 || front.passage == 0 || history_checks != 320 {
        return Err(data_failure(
            Some(330),
            "paired front-scroll or history coverage",
        ));
    }
    Ok(())
}

fn restore_front_pair(run: &mut Run<'_>, cut: u64) -> Result<(), Outcome> {
    let failure = || Outcome::CheckpointFailure { cut };
    let mut pair = run.paired_gameplay.take().ok_or_else(failure)?;
    let saved = run
        .played
        .save((&pair.right, &pair.right_video, None, pair.right_clock))
        .map_err(|_| failure())?;
    let (state, room_video, cartridge, clock) =
        run.played.restore(&saved).map_err(|_| failure())?;
    if state != pair.right
        || room_video != pair.right_video
        || cartridge.is_some()
        || clock != pair.right_clock
    {
        return Err(failure());
    }
    let mut resumed = run.restore_room(cut)?;
    pair.right = state;
    pair.right_video = room_video;
    pair.right_clock = clock;
    resumed.paired_gameplay = Some(pair);
    *run = resumed;
    Ok(())
}

fn check_jump(
    turn: &Turn<'_>,
    run: &Run<'_>,
    content: &ordinary::Content,
) -> Result<usize, Outcome> {
    use crate::replay::{compare::compare, played::samus};
    let keep = |field: &crate::replay::compare::Observation| {
        matches!(
            field.field.as_str(),
            "movement.jump-held" | "movement.last-draw-jump"
        )
    };
    let expected: Vec<_> =
        samus::expected(&turn.previous.wram, &turn.current.wram, &content.appearance)?
            .into_iter()
            .filter(keep)
            .collect();
    let actual: Vec<_> = samus::actual(&run.state.samus, &content.appearance)
        .into_iter()
        .filter(keep)
        .collect();
    compare(&expected, &actual)
        .map_err(|fault| crate::replay::played::comparison_failure(turn.cut, fault))?;
    Ok(expected.len())
}
