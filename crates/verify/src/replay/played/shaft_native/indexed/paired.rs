#![cfg(test)]

use super::{PictureScope, Selection, check_hall_publication, picture};
use crate::replay::played::room;
use crate::replay::played::rows::RowLocation;
use crate::replay::{
    data_failure,
    played::{Run, rows::Turn, seed_controller, tests},
    result::Outcome,
};
use game::production::{Production, RoomCut, RoomOutput, SceneFrame, SceneOutputs, played};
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

const FIRST_SHAFT_PUBLICATION: u64 = 239;

const fn first_scroll(video: &game::state::video::Video) -> Scroll {
    let [scroll, ..] = video.batch.registers.scroll;
    scroll
}

struct PriorPicture {
    oam: game::state::video::Oam,
    sprites: render::budget::SlotsUsed,
    scroll: Scroll,
    palette: [game::state::video::CgramWord; game::state::video::CGRAM_COLOURS],
    published_oam: game::state::video::Oam,
}

impl PriorPicture {
    fn of(video: &game::state::video::Video) -> Self {
        Self {
            oam: video.batch.oam,
            sprites: video.batch.sprites,
            scroll: first_scroll(video),
            palette: video.batch.cgram,
            published_oam: video.memory.oam,
        }
    }

    fn check_display(
        &self,
        cut: u64,
        sinks: played::PictureSinks,
        video: &played::room_video::RoomVideo,
    ) -> Result<(), Outcome> {
        if matches!(sinks.display, played::RoomDisplay::Discard)
            && (video.video.batch.cgram != self.palette
                || video.video.memory.oam != self.published_oam)
        {
            Err(data_failure(
                Some(cut),
                "discarded room display published picture data",
            ))
        } else {
            Ok(())
        }
    }

    fn check_shaft(
        &self,
        cut: u64,
        shaft: &ShaftPublication,
        video: &played::room_video::RoomVideo,
    ) -> Result<(), Outcome> {
        if matches!(shaft, ShaftPublication::First | ShaftPublication::Later)
            && (video.pending_platform().is_some()
                || video.video.batch.oam != self.oam
                || video.video.batch.sprites != self.sprites)
        {
            Err(data_failure(
                Some(cut),
                "discarded shaft picture wrote the batch",
            ))
        } else {
            Ok(())
        }
    }
}

enum ShaftPublication {
    Before,
    First,
    Later,
}

impl ShaftPublication {
    fn at(evidence: Option<&FrontScrollEvidence>, cut: u64) -> Self {
        match evidence {
            Some(front) if front.scope == PictureScope::ShaftActors => {
                match cut.cmp(&FIRST_SHAFT_PUBLICATION) {
                    std::cmp::Ordering::Less => Self::Before,
                    std::cmp::Ordering::Equal => Self::First,
                    std::cmp::Ordering::Greater => Self::Later,
                }
            }
            _ => Self::Before,
        }
    }
}

#[derive(Clone, Copy)]
struct FrontScrollComparison {
    seed: Scroll,
    enabled: Scroll,
    discarded: Scroll,
}

#[derive(Clone)]
struct FrontScrollEvidence {
    scope: PictureScope,
    enabled: Scroll,
    ordinary: u64,
    passage: u64,
    resumed: Option<u64>,
}

impl FrontScrollEvidence {
    fn start(scope: PictureScope, enabled: Scroll) -> Self {
        Self {
            scope,
            enabled,
            ordinary: 0,
            passage: 0,
            resumed: None,
        }
    }

    fn compare(
        &mut self,
        cut: u64,
        route: RoomRoute,
        comparison: FrontScrollComparison,
    ) -> Result<(), Outcome> {
        if comparison.seed == comparison.discarded {
            self.record(cut, route, comparison);
            Ok(())
        } else {
            Err(data_failure(Some(cut), "discarded front scroll changed"))
        }
    }

    fn record(&mut self, cut: u64, route: RoomRoute, comparison: FrontScrollComparison) {
        let FrontScrollComparison {
            enabled, discarded, ..
        } = comparison;
        if enabled != self.enabled && enabled != discarded {
            match route {
                RoomRoute::Ordinary => self.ordinary = self.ordinary.saturating_add(1),
                RoomRoute::Passage => self.passage = self.passage.saturating_add(1),
            }
        }
        if cut >= 311 && matches!(route, RoomRoute::Ordinary) {
            let _ = self.resumed.get_or_insert(cut);
        }
        self.enabled = enabled;
    }
}

impl Witness {
    fn new(run: &Run, cut: u64, front: Option<FrontScrollEvidence>) -> Result<Self, Outcome> {
        match run.production.state().cartridge {
            Some(_) => Err(Outcome::CheckpointFailure { cut }),
            None => Ok(Self {
                right: run.production.clone(),
                ordinary_turns: 0,
                dust_changes: 0,
                sinks: played::PictureSinks {
                    display: played::RoomDisplay::Discard,
                    shaft: played::ShaftPictureSink::Discard,
                    front_scroll: played::FrontScrollSink::Discard,
                    ridley_body: played::RidleyBodySink::Discard,
                },
                front,
            }),
        }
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
        let route =
            if prior.state.passage.doors == Doors::Play && !prior.state.arrival.is_preparing() {
                self.ordinary_turns = self.ordinary_turns.saturating_add(1);
                RoomRoute::Ordinary
            } else {
                RoomRoute::Passage
            };
        let previous_dust = prior.state.samus.appearance.dust;
        let before = PriorPicture::of(&prior.video.video);
        let RoomOutput {
            room: right_output,
            blackout,
        } = self.advance_production(cut, frame, language)?;
        let right = room(&self.right)?;
        (if blackout == expected_blackout && right.state.blackout == left.blackout {
            Ok(())
        } else {
            Err(data_failure(Some(cut), "paired live Blackout fact"))
        })?;
        assert_eq!(right.clock, left_clock, "frame clock at {cut}");
        if right.state.samus.appearance.dust != previous_dust {
            self.dust_changes = self.dust_changes.saturating_add(1);
        }
        (if right.progress == progress {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "paired.state.progress".into(),
            })
        })?;
        let video = right.video;
        before.check_display(cut, self.sinks, video)?;
        if let Some(front) = &mut self.front {
            front.compare(
                cut,
                route,
                FrontScrollComparison {
                    seed: before.scroll,
                    enabled: first_scroll(&left_video.video),
                    discarded: first_scroll(&video.video),
                },
            )?;
        }
        let shaft = ShaftPublication::at(self.front.as_ref(), cut);
        before.check_shaft(cut, &shaft, video)?;
        if matches!(shaft, ShaftPublication::First)
            && (left_video.pending_platform().is_none()
                || left_video.video.batch.oam == video.video.batch.oam)
        {
            Err(data_failure(
                Some(cut),
                "enabled shaft picture did not write the batch",
            ))
        } else {
            compare(
                cut,
                Sides {
                    left,
                    right: right.state,
                },
                Sides {
                    left: output,
                    right: &right_output,
                },
            )
        }
    }

    fn advance_production(
        &mut self,
        cut: u64,
        frame: played::Frame<'_>,
        language: types::options::Language,
    ) -> Result<RoomOutput, Outcome> {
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
        match output.scene {
            Some(SceneOutputs::Played(played)) => Ok(*played),
            _ => Err(checkpoint_failure(cut)),
        }
    }
}

struct Sides<T> {
    left: T,
    right: T,
}

fn compare(
    cut: u64,
    Sides { left, right }: Sides<&played::State>,
    Sides {
        left: output,
        right: paired,
    }: Sides<&played::Outputs>,
) -> Result<(), Outcome> {
    match state_difference(left, right).or_else(|| output_difference(output, paired)) {
        Some(field) => Err(Outcome::Difference { cut, field }),
        None => Ok(()),
    }
}

fn differing<T: PartialEq>(name: &str, expected: &T, actual: &T) -> Option<String> {
    if expected == actual {
        None
    } else {
        Some(name.to_owned())
    }
}

fn state_difference(left: &played::State, right: &played::State) -> Option<String> {
    [
        differing(
            "paired.state.station.actors",
            &left.station.actors,
            &right.station.actors,
        ),
        differing(
            "paired.state.station.escape_shaft",
            &left.station.escape_shaft,
            &right.station.escape_shaft,
        ),
        differing(
            "paired.state.samus.movement.jump_held",
            &left.samus.movement.jump_held,
            &right.samus.movement.jump_held,
        ),
        differing(
            "paired.state.samus.last_draw_jump",
            &left.samus.last_draw_jump,
            &right.samus.last_draw_jump,
        ),
        differing("paired.state.samus", &left.samus, &right.samus),
        differing("paired.state.health", &left.health, &right.health),
        differing("paired.state.hud", &left.hud, &right.hud),
        differing("paired.state.camera", &left.camera, &right.camera),
        differing("paired.state.exposure", &left.exposure, &right.exposure),
        differing("paired.state.passage", &left.passage, &right.passage),
        differing("paired.state.station", &left.station, &right.station),
        differing("paired.state.quake", &left.quake, &right.quake),
        differing("paired.state.play_time", &left.play_time, &right.play_time),
        differing("paired.state.sender", &left.sender, &right.sender),
        differing("paired.state.arrival", &left.arrival, &right.arrival),
        differing("paired.state.palette", &left.palette, &right.palette),
    ]
    .into_iter()
    .flatten()
    .next()
}

fn output_difference(output: &played::Outputs, paired: &played::Outputs) -> Option<String> {
    turn_output_difference(output, paired).or_else(|| station_output_difference(output, paired))
}

fn turn_output_difference(output: &played::Outputs, paired: &played::Outputs) -> Option<String> {
    [
        differing("paired.output.movement", &output.movement, &paired.movement),
        differing(
            "paired.output.sound_offers",
            &output.sound_offers,
            &paired.sound_offers,
        ),
        differing(
            "paired.output.effect_writes",
            &output.effect_writes,
            &paired.effect_writes,
        ),
        differing("paired.output.contact", &output.contact, &paired.contact),
        differing("paired.output.doors", &output.doors, &paired.doors),
        differing("paired.output.health", &output.health, &paired.health),
        differing("paired.output.hud", &output.hud, &paired.hud),
        differing(
            "paired.output.early_map_position",
            &output.early_map_position,
            &paired.early_map_position,
        ),
    ]
    .into_iter()
    .flatten()
    .next()
}

fn station_output_difference(output: &played::Outputs, paired: &played::Outputs) -> Option<String> {
    [
        differing(
            "paired.output.station.ceres_doors",
            &output.station.ceres_doors,
            &paired.station.ceres_doors,
        ),
        differing(
            "paired.output.station.shaft_actors",
            &output.station.shaft_actors,
            &paired.station.shaft_actors,
        ),
        differing("paired.output.effects", &output.effects, &paired.effects),
        differing(
            "paired.output.blackout_handoff",
            &output.blackout_handoff,
            &paired.blackout_handoff,
        ),
        differing(
            "paired.output.next_mode",
            &output.next_mode,
            &paired.next_mode,
        ),
        differing("paired.output.quake", &output.quake, &paired.quake),
        differing(
            "paired.output.opening_hud",
            &output.opening_hud,
            &paired.opening_hud,
        ),
    ]
    .into_iter()
    .flatten()
    .next()
}

struct HallSeed {
    video: Box<played::room_video::RoomVideo>,
    station: played::station::State,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn carried_shaft_gameplay_pairs_the_admitted_turns() -> Result<(), Outcome> {
    let fixture = tests::RoomFixture::load()?;
    let (mut run, mut rows, previous) = fixture.start(super::super::HALL, 0)?;
    let controller = seed_controller(&previous)?;
    run.picture_scope = PictureScope::ShaftActors;
    let mut checked_pictures = 0_usize;
    let mut cursor = super::super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=434 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = Turn {
            controller: cursor.controller,
            previous: &cursor.previous,
            current: &current,
            cut,
            place: place.borrowed(),
        };
        let prior = if cut > 224 {
            Some(HallSeed {
                video: Box::new(run.view()?.video.clone()),
                station: run.view()?.state.station.clone(),
            })
        } else {
            None
        };
        let _ = turn.fields(&mut run)?;
        if let Some(held) = prior {
            checked_pictures = checked_pictures.saturating_add(hall_picture(&run, &turn, held)?);
        }
        if cut == 224 {
            let front = FrontScrollEvidence::start(
                run.picture_scope,
                run.view()?.video.video.batch.registers.scroll[0],
            );
            run.paired_gameplay = Some(Witness::new(&run, cut, Some(front))?);
        }
        cursor.finish(current);
    }
    report_shaft_pair(run, checked_pictures)
}

fn hall_picture(run: &Run, turn: &Turn<'_>, held: HallSeed) -> Result<usize, Outcome> {
    let HallSeed { video, station } = held;
    let selected = Selection::at(&run.witnesses, turn)?;
    check_hall_publication(
        super::HeldHall {
            video: &video,
            station: &station,
        },
        run,
        turn,
        selected.writer,
    )?;
    let retained = usize::from(run.witnesses.shaft()?.locked_prefix);
    let super::PictureRead {
        native: physical, ..
    } = picture(
        super::PictureVideos {
            produced: run.view()?.video,
            held: &video,
        },
        turn,
        &selected,
        retained,
    )?;
    Ok(physical.len())
}

fn report_shaft_pair(run: Run, checked_pictures: usize) -> Result<(), Outcome> {
    let pair = run.paired_gameplay.expect("shaft pair admitted at cut 224");
    let front = pair.front.expect("combined discarded writers");
    (if pair.ordinary_turns != 0
        && pair.dust_changes != 0
        && checked_pictures != 0
        && front.ordinary != 0
        && front.passage != 0
    {
        Ok(())
    } else {
        Err(data_failure(
            Some(434),
            "paired gameplay route or physical picture coverage",
        ))
    })?;
    tests::diagnostic(&format!(
        "paired 210 cuts, ordinary {}, dust changes {}, positive picture fields {checked_pictures}, front changes ordinary {} passage {}",
        pair.ordinary_turns, pair.dust_changes, front.ordinary, front.passage,
    ));
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn carried_passage_jump_history_without_front_scroll_writes() -> Result<(), Outcome> {
    let fixture = tests::RoomFixture::load()?;
    let (mut run, mut rows, previous) = fixture.start("chain-any-0009-DFD7", 0)?;
    let controller = seed_controller(&previous)?;
    let front = FrontScrollEvidence::start(
        PictureScope::Room,
        run.view()?.video.video.batch.registers.scroll[0],
    );
    run.paired_gameplay = Some(Witness::new(&run, 0, Some(front))?);
    let mut history_checks = 0_usize;
    let mut cursor = super::super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=331 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = Turn {
            controller: cursor.controller,
            previous: &cursor.previous,
            current: &current,
            cut,
            place: place.borrowed(),
        };
        let _ = turn.fields(&mut run)?;
        if cut >= 171 {
            history_checks = history_checks.saturating_add(check_jump(&turn, &run)?);
        }
        if cut == 291 {
            restore_front_pair(&mut run, cut)?;
        }
        cursor.finish(current);
    }
    report_jump_coverage(run, history_checks)
}

fn report_jump_coverage(run: Run, history_checks: usize) -> Result<(), Outcome> {
    let resumed = resumed_ordinary(&run)
        .filter(|&cut| cut == 331)
        .ok_or_else(|| data_failure(Some(331), "paired ordinary work after passage"))?;
    let foreground = run
        .paired_gameplay
        .and_then(|pair| pair.front)
        .expect("front-scroll pair");
    tests::diagnostic(&format!(
        "paired 331 cuts, native jump fields {history_checks}, resumed ordinary at {resumed}, enabled front-scroll changes ordinary {} passage {}",
        foreground.ordinary, foreground.passage,
    ));
    if foreground.ordinary == 0 || foreground.passage == 0 || history_checks != 322 {
        Err(data_failure(
            Some(331),
            "paired front-scroll or history coverage",
        ))
    } else {
        Ok(())
    }
}

fn resumed_ordinary(run: &Run) -> Option<u64> {
    run.paired_gameplay.as_ref()?.front.as_ref()?.resumed
}

const fn checkpoint_failure(cut: u64) -> Outcome {
    Outcome::CheckpointFailure { cut }
}

fn restore_front_pair(run: &mut Run, cut: u64) -> Result<(), Outcome> {
    let mut pair = run
        .paired_gameplay
        .take()
        .ok_or_else(|| checkpoint_failure(cut))?;
    let saved = pair.right.save().map_err(|_| checkpoint_failure(cut))?;
    let restored = pair
        .right
        .restore_from(&saved)
        .map_err(|_| checkpoint_failure(cut))?;
    (if restored == pair.right {
        Ok(())
    } else {
        Err(checkpoint_failure(cut))
    })?;
    pair.right = restored;
    let resumed = run.restore_room(cut)?;
    *run = Run {
        paired_gameplay: Some(pair),
        ..resumed
    };
    Ok(())
}

fn check_jump(turn: &Turn<'_>, run: &Run) -> Result<usize, Outcome> {
    use crate::replay::{compare::compare, played::samus};
    let keep = |field: &crate::replay::compare::Observation| {
        matches!(
            field.field.as_str(),
            "movement.jump-held" | "movement.last-draw-jump"
        )
    };
    let expected = Vec::from_iter(
        samus::expected(
            &turn.previous.wram,
            &turn.current.wram,
            &run.content.appearance,
        )?
        .into_iter()
        .filter(keep),
    );
    let actual = Vec::from_iter(
        samus::actual(&run.view()?.state.samus, &run.content.appearance)?
            .into_iter()
            .filter(keep),
    );
    compare(&expected, &actual)
        .map_err(|fault| crate::replay::played::comparison_failure(turn.cut, fault))?;
    Ok(expected.len())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn fresh_arrival_keeps_transfer_progress_with_display_discarded() -> Result<(), Outcome> {
    let fixture = tests::RoomFixture::load()?;
    let (mut run, mut rows, previous) = fixture.start("any-ceres-arrival", 0)?;
    let controller = seed_controller(&previous)?;
    assert_eq!(
        run.view()?.state.arrival.arrival.room_preparation(),
        types::RoomPreparation::Preparing
    );
    run.paired_gameplay = Some(Witness::new(&run, 0, None)?);
    let initial = run.view()?.video.video.memory.clone();
    let initial_light = run.view()?.video.video.committed.brightness;
    let mut cursor = super::super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=222 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let _ = Turn {
            controller: cursor.controller,
            previous: &cursor.previous,
            current: &current,
            cut,
            place: place.borrowed(),
        }
        .fields(&mut run)?;
        check_discarded_arrival(&run, &initial, cut)?;
        cursor.finish(current);
    }
    assert_ne!(
        run.view()?.state.arrival.arrival.room_preparation(),
        types::RoomPreparation::Preparing
    );
    assert_ne!(run.view()?.video.standard_objects(), None);
    assert!(run.view()?.video.video.memory.vram.ne(&initial.vram));
    assert_ne!(run.view()?.video.video.committed.brightness, initial_light);
    Ok(())
}

fn check_discarded_arrival(
    run: &Run,
    initial: &game::state::video::VideoMemory,
    cut: u64,
) -> Result<(), Outcome> {
    let pair = run.paired_gameplay.as_ref().expect("fresh Arrival pair");
    let right = room(&pair.right)?;
    assert_eq!(
        right.video.standard_objects(),
        run.view()?.video.standard_objects()
    );
    assert!(
        right.video.video.memory == *initial,
        "discarded Arrival picture at {cut}"
    );
    if cut < 192 {
        assert_eq!(
            right.video.staged_enemy_tiles(),
            run.view()?.video.staged_enemy_tiles()
        );
    }
    Ok(())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn selected_live_blackout_keeps_publication_with_display_discarded() -> Result<(), Outcome> {
    let fixture = tests::RoomFixture::load()?;
    let (mut run, mut rows, previous) = fixture.start(super::super::HALL, 0)?;
    let controller = seed_controller(&previous)?;
    let mut cursor = super::super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=442 {
        let _ = paired_turn(&mut run, &mut rows, &mut cursor, cut)?;
    }
    run.paired_gameplay = Some(Witness::new(&run, 442, None)?);
    let initial_light = run.view()?.video.video.committed.brightness;
    for cut in 443..=518 {
        let local = paired_turn(&mut run, &mut rows, &mut cursor, cut)?;
        if matches!(local, 200 | 239) {
            restore_front_pair(&mut run, cut)?;
        }
        let pair = run.paired_gameplay.as_ref().expect("live Blackout pair");
        let right = room(&pair.right)?;
        assert_eq!(
            right.video.video.committed.brightness, initial_light,
            "discarded Blackout brightness at {cut}"
        );
    }
    let pair = run.paired_gameplay.as_ref().expect("live Blackout pair");
    assert_ne!(run.view()?.state.blackout, None);
    assert_eq!(
        room(&pair.right)?.state.blackout,
        run.view()?.state.blackout
    );
    assert_ne!(run.view()?.video.video.committed.brightness, initial_light);
    Ok(())
}

fn paired_turn(
    run: &mut Run,
    rows: &mut crate::replay::played::rows::Rows,
    cursor: &mut super::super::super::RoomTurnCursor,
    cut: u64,
) -> Result<u64, Outcome> {
    let current = rows.record(cut)?;
    let place = rows.place(cut)?;
    let turn = Turn {
        controller: cursor.controller,
        previous: &cursor.previous,
        current: &current,
        cut,
        place: place.borrowed(),
    };
    let _ = turn
        .fields(run)
        .inspect_err(|error| report_pair(cut, place.borrowed(), error))?;
    cursor.finish(current);
    Ok(place.local_cut)
}

fn report_pair(cut: u64, place: RowLocation<&str>, error: &Outcome) {
    tests::diagnostic(&format!(
        "Blackout pair at {cut} ({} {}): {error:?}",
        place.row, place.local_cut
    ));
}
