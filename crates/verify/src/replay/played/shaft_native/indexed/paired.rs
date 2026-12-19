use super::{PictureScope, Selection, check_hall_publication, picture};
use crate::replay::played::room;
use crate::replay::{
    data_failure,
    played::{Run, ordinary, read_lock, rows::Turn, seed_controller, tests, witnesses},
    result::Outcome,
};
use game::production::{Production, RoomCut, SceneFrame, SceneOutputs, played};
use game::state::video::Scroll;
use rooms::doors::Doors;
use session::progress::Progress;

#[derive(Clone)]
pub(in crate::replay::played) struct Witness {
    right: Production,
    ordinary_turns: u64,
    dust_changes: u64,
    sinks: played::PictureSinks,
    front: Option<FrontScrollEvidence>,
}

#[derive(Clone, Copy)]
enum RoomRoute {
    Ordinary,
    Passage,
}

#[derive(Clone, Default)]
struct FrontScrollEvidence {
    scope: PictureScope,
    enabled: Scroll,
    ordinary: u64,
    passage: u64,
    resumed: Option<u64>,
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
        if cut >= 311 && matches!(route, RoomRoute::Ordinary) {
            self.resumed.get_or_insert(cut);
        }
        self.enabled = enabled;
        Ok(())
    }
}

impl Witness {
    fn new(run: &Run<'_>, cut: u64, front: Option<FrontScrollEvidence>) -> Result<Self, Outcome> {
        if run.production.state().cartridge.is_some() {
            return Err(Outcome::CheckpointFailure { cut });
        }
        let right = run.production.clone();
        Ok(Self {
            right,
            ordinary_turns: 0,
            dust_changes: 0,
            sinks: played::PictureSinks {
                display: played::RoomDisplay::Discard,
                shaft: played::ShaftPictureSink::Discard,
                front_scroll: played::FrontScrollSink::Discard,
                ridley_body: played::RidleyBodySink::Discard,
            },
            front,
        })
    }

    pub(in crate::replay::played) fn advance(
        &mut self,
        cut: u64,
        (frame, language): (played::Frame<'_>, types::options::Language),
        (left, left_video, left_clock, progress, output, expected_blackout): (
            &played::State,
            &played::room_video::RoomVideo,
            played::frame::State,
            &Progress,
            &played::Outputs,
            Option<game::production::blackout::ReadyForBlank>,
        ),
    ) -> Result<(), Outcome> {
        let prior = room(&self.right)?;
        let route = if prior.state.passage.doors == Doors::Play && !prior.state.arrival.preparing()
        {
            self.ordinary_turns = self.ordinary_turns.saturating_add(1);
            RoomRoute::Ordinary
        } else {
            RoomRoute::Passage
        };
        let previous_dust = prior.state.samus.appearance.dust;
        let before = prior.video.video.batch.oam;
        let used = prior.video.video.batch.sprites;
        let before_scroll = prior.video.video.batch.registers.scroll[0];
        let prior_palette = prior.video.video.batch.cgram;
        let prior_published_oam = prior.video.video.memory.oam;
        let (right_output, blackout) = self.advance_production(cut, frame, language)?;
        let right = room(&self.right)?;
        if blackout != expected_blackout || right.state.blackout != left.blackout {
            return Err(data_failure(Some(cut), "paired live Blackout fact"));
        }
        assert_eq!(right.clock, left_clock, "frame clock at {cut}");
        if right.state.samus.appearance.dust != previous_dust {
            self.dust_changes = self.dust_changes.saturating_add(1);
        }
        if right.progress != progress {
            return Err(Outcome::Difference {
                cut,
                field: "paired.state.progress".into(),
            });
        }
        let video = right.video;
        if matches!(self.sinks.display, played::RoomDisplay::Discard)
            && (video.video.batch.cgram != prior_palette
                || video.video.memory.oam != prior_published_oam)
        {
            return Err(data_failure(
                Some(cut),
                "discarded room display published picture data",
            ));
        }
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
        }
        if matches!(&self.front, Some(front) if front.scope == PictureScope::ShaftActors)
            && cut >= 239
            && (video.pending_platform().is_some()
                || video.video.batch.oam != before
                || video.video.batch.sprites != used)
        {
            return Err(data_failure(
                Some(cut),
                "discarded shaft picture wrote the batch",
            ));
        }
        if matches!(&self.front, Some(front) if front.scope == PictureScope::ShaftActors)
            && cut == 239
            && (left_video.pending_platform().is_none()
                || left_video.video.batch.oam == video.video.batch.oam)
        {
            return Err(data_failure(
                Some(cut),
                "enabled shaft picture did not write the batch",
            ));
        }
        compare(cut, (left, right.state), (output, &right_output))
    }

    fn advance_production(
        &mut self,
        cut: u64,
        frame: played::Frame<'_>,
        language: types::options::Language,
    ) -> Result<
        (
            played::Outputs,
            Option<game::production::blackout::ReadyForBlank>,
        ),
        Outcome,
    > {
        let failure = || Outcome::CheckpointFailure { cut };
        let output = self
            .right
            .advance(
                SceneFrame::Played(RoomCut {
                    frame,
                    pictures: self.sinks,
                    language: Some(language),
                })
                .into(),
            )
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!(
                    "paired played frame {}",
                    crate::replay::failure_text(&fault)
                ),
            })?;
        let Some(SceneOutputs::Played(output)) = output.scene else {
            return Err(failure());
        };
        Ok((output.room, output.blackout))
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
        samus, health, hud, camera, exposure, passage, station, quake,
        play_time, shaft_sound, arrival, palette,
    );
    fields!("output", output, paired;
        movement, sounds, contact, doors, health, hud, early_map_position,
        station.ceres_doors, station.shaft_actors, station.shaft_sound_offer, blackout_handoff,
        next_mode, quake, opening_hud,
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
        let prior = if cut > 224 {
            Some((
                Box::new(run.view()?.video.clone()),
                run.view()?.state.station.escape_shaft.clone(),
            ))
        } else {
            None
        };
        turn.fields(&mut run)?;
        if let Some((video, shaft)) = prior {
            let selected = Selection::at(&witnesses, &turn)?;
            check_hall_publication((&video, shaft.as_ref()), &run, cut, selected.writer)?;
            let retained = usize::from(witnesses.shaft()?.locked_prefix);
            let (physical, _) = picture((run.view()?.video, &video), &turn, &selected, retained)?;
            checked_pictures = checked_pictures.saturating_add(physical.len());
        }
        if cut == 224 {
            let front = FrontScrollEvidence {
                scope: run.picture_scope,
                enabled: run.view()?.video.video.batch.registers.scroll[0],
                ..FrontScrollEvidence::default()
            };
            run.paired_gameplay = Some(Witness::new(&run, cut, Some(front))?);
        }
        controller = controller.read(&current);
        previous = current;
    }
    let pair = run.paired_gameplay.expect("shaft pair admitted at cut 224");
    let front = pair.front.expect("combined discarded writers");
    if pair.ordinary_turns == 0
        || pair.dust_changes == 0
        || checked_pictures == 0
        || front.ordinary == 0
        || front.passage == 0
    {
        return Err(data_failure(
            Some(434),
            "paired gameplay route or physical picture coverage",
        ));
    }
    tests::diagnostic(format_args!(
        "paired 210 cuts, ordinary {}, dust changes {}, positive picture fields {checked_pictures}, front changes ordinary {} passage {}",
        pair.ordinary_turns, pair.dust_changes, front.ordinary, front.passage,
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
    let front = FrontScrollEvidence {
        enabled: run.view()?.video.video.batch.registers.scroll[0],
        ..FrontScrollEvidence::default()
    };
    run.paired_gameplay = Some(Witness::new(&run, 0, Some(front))?);
    let mut history_checks = 0_usize;
    for cut in 1..=331 {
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
    let resumed = resumed_ordinary(&run)
        .filter(|cut| *cut == 331)
        .ok_or_else(|| data_failure(Some(331), "paired ordinary work after passage"))?;
    let front = run
        .paired_gameplay
        .and_then(|pair| pair.front)
        .expect("front-scroll pair");
    tests::diagnostic(format_args!(
        "paired 331 cuts, native jump fields {history_checks}, resumed ordinary at {resumed}, enabled front-scroll changes ordinary {} passage {}",
        front.ordinary, front.passage,
    ));
    if front.ordinary == 0 || front.passage == 0 || history_checks != 322 {
        return Err(data_failure(
            Some(331),
            "paired front-scroll or history coverage",
        ));
    }
    Ok(())
}

fn resumed_ordinary(run: &Run<'_>) -> Option<u64> {
    run.paired_gameplay.as_ref()?.front.as_ref()?.resumed
}

fn restore_front_pair(run: &mut Run<'_>, cut: u64) -> Result<(), Outcome> {
    let failure = || Outcome::CheckpointFailure { cut };
    let mut pair = run.paired_gameplay.take().ok_or_else(failure)?;
    let saved = pair.right.save().map_err(|_| failure())?;
    let restored = pair.right.restore_from(&saved).map_err(|_| failure())?;
    if restored != pair.right {
        return Err(failure());
    }
    pair.right = restored;
    let mut resumed = run.restore_room(cut)?;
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
    let actual: Vec<_> = samus::actual(&run.view()?.state.samus, &content.appearance)?
        .into_iter()
        .filter(keep)
        .collect();
    compare(&expected, &actual)
        .map_err(|fault| crate::replay::played::comparison_failure(turn.cut, fault))?;
    Ok(expected.len())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn fresh_arrival_keeps_transfer_progress_with_display_discarded() -> Result<(), Outcome> {
    let sources = tests::sources();
    let lock = read_lock(&sources)?;
    let mut rows = super::super::super::open_rows(&sources, &lock, "any-ceres-arrival")?;
    let mut previous = rows.record(0)?;
    let mut controller = seed_controller(&previous)?;
    let content = ordinary::Content {
        movement: crate::replay::movement::Content::load(&sources.rom)?,
        appearance: crate::replay::appearance::Content::load(&sources.rom)?,
    };
    let witnesses = witnesses::indexed()?;
    let mut run = Run::from_record(&previous, &content, &witnesses)?;
    assert!(run.view()?.state.arrival.preparing());
    run.paired_gameplay = Some(Witness::new(&run, 0, None)?);
    let initial = run.view()?.video.video.memory.clone();
    let initial_light = run.view()?.video.video.committed.brightness;
    for cut in 1..=222 {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        }
        .fields(&mut run)?;
        let pair = run.paired_gameplay.as_ref().expect("fresh Arrival pair");
        let right = room(&pair.right)?;
        assert_eq!(
            right.video.standard_objects(),
            run.view()?.video.standard_objects()
        );
        assert!(
            right.video.video.memory == initial,
            "discarded Arrival picture at {cut}"
        );
        if cut < 192 {
            assert_eq!(
                right.video.staged_enemy_tiles(),
                run.view()?.video.staged_enemy_tiles()
            );
            assert_eq!(
                right.video.video.dma()[1],
                run.view()?.video.video.dma()[1],
                "Arrival transfer channel at {cut}"
            );
        }
        controller = controller.read(&current);
        previous = current;
    }
    assert!(!run.view()?.state.arrival.preparing());
    assert!(run.view()?.video.standard_objects().is_some());
    let published_tiles = run.view()?.video.video.memory.vram != initial.vram;
    assert!(published_tiles);
    assert_ne!(run.view()?.video.video.committed.brightness, initial_light);
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn selected_live_blackout_keeps_publication_with_display_discarded() -> Result<(), Outcome> {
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
    for cut in 1..=442 {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        let turn = Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        };
        turn.fields(&mut run).map_err(|error| {
            tests::diagnostic(format_args!(
                "Blackout pair at {cut} ({row} {local}): {error:?}"
            ));
            error
        })?;
        controller = controller.read(&current);
        previous = current;
    }
    run.paired_gameplay = Some(Witness::new(&run, 442, None)?);
    let initial_light = run.view()?.video.video.committed.brightness;
    for cut in 443..=518 {
        let current = rows.record(cut)?;
        let (row, local) = rows.place(cut)?;
        let turn = Turn {
            controller,
            previous: &previous,
            current: &current,
            cut,
            place: (&row, local),
        };
        turn.fields(&mut run).map_err(|error| {
            tests::diagnostic(format_args!(
                "Blackout pair at {cut} ({row} {local}): {error:?}"
            ));
            error
        })?;
        if matches!(local, 200 | 239) {
            restore_front_pair(&mut run, cut)?;
        }
        let pair = run.paired_gameplay.as_ref().expect("live Blackout pair");
        let right = room(&pair.right)?;
        assert_eq!(
            right.video.video.committed.brightness, initial_light,
            "discarded Blackout brightness at {cut}"
        );
        controller = controller.read(&current);
        previous = current;
    }
    let pair = run.paired_gameplay.as_ref().expect("live Blackout pair");
    assert!(run.view()?.state.blackout.is_some());
    assert_eq!(
        room(&pair.right)?.state.blackout,
        run.view()?.state.blackout
    );
    assert_ne!(run.view()?.video.video.committed.brightness, initial_light);
    Ok(())
}
