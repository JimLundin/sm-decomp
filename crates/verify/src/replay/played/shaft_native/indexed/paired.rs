#![cfg(test)]

mod blackout;
mod palette;
mod receiver;
mod slide;
use super::{PictureScope, Selection, check_hall_publication, picture};
use crate::replay::played::room;
use crate::replay::played::rows::RowLocation;
use crate::replay::{
    data_failure,
    played::{Run, rows::Turn, seed_controller, tests},
    result::Outcome,
};
use game::production::blackout::Blank;
use game::production::{Production, RoomCut, RoomOutput, SceneFrame, SceneOutputs, played};
use game::state::video::Scroll;
use rooms::doors::Doors;

#[derive(Clone)]
pub(in crate::replay::played) struct Witness {
    right: Production,
    ordinary_turns: u64,
    dust_changes: u64,
    sinks: played::PictureSinks,
    front: Option<FrontScrollEvidence>,
    language: types::options::Language,
}

pub(in crate::replay::played) struct PairedTurn {
    cut: u64,
    route: RoomRoute,
    previous_dust: Option<player::appearance::Dust>,
    before: PriorPicture,
    output: RoomOutput,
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
    published_colours: [game::state::video::CgramWord; game::state::video::CGRAM_COLOURS],
}

impl PriorPicture {
    fn of(video: &game::state::video::Video) -> Self {
        Self {
            oam: video.batch.oam,
            sprites: video.batch.sprites.used,
            scroll: first_scroll(video),
            palette: video.batch.cgram,
            published_oam: video.memory.oam,
            published_colours: video.memory.cgram,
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
                || video.video.memory.cgram != self.published_colours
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
                || video.video.batch.sprites.used != self.sprites)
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

#[derive(Clone, Copy)]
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
                language: run.language,
            }),
        }
    }

    pub(in crate::replay::played) fn turn(
        &mut self,
        cut: u64,
        frame: played::Frame<'_>,
    ) -> Result<PairedTurn, Outcome> {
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
        let output = self.advance_production(cut, frame, self.language)?;
        Ok(PairedTurn {
            cut,
            route,
            previous_dust,
            before,
            output,
        })
    }

    pub(in crate::replay::played) fn check(
        &mut self,
        turn: &PairedTurn,
        live: &crate::replay::played::Room<'_>,
        result: &RoomOutput,
    ) -> Result<(), Outcome> {
        let cut = turn.cut;
        let before = &turn.before;
        let right = room(&self.right)?;
        let rooms = Sides {
            left: live,
            right: &right,
        };
        let blackouts = Sides {
            left: result.blackout,
            right: turn.output.blackout,
        };
        check_shared_facts(cut, rooms, blackouts)?;
        if right.state.samus.appearance.dust != turn.previous_dust {
            self.dust_changes = self.dust_changes.saturating_add(1);
        }
        check_progress(cut, rooms)?;
        let video = right.video;
        before.check_display(cut, self.sinks, video)?;
        let scrolls = FrontScrollComparison {
            seed: before.scroll,
            enabled: first_scroll(&live.video.video),
            discarded: first_scroll(&video.video),
        };
        compare_front(self.front.as_mut(), cut, turn.route, scrolls)?;
        let shaft = ShaftPublication::at(self.front.as_ref(), cut);
        before.check_shaft(cut, &shaft, video)?;
        check_enabled_write(cut, &shaft, rooms)?;
        let outputs = Sides {
            left: &result.room,
            right: &turn.output.room,
        };
        compare(cut, rooms, outputs)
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

fn compare_front(
    evidence: Option<&mut FrontScrollEvidence>,
    cut: u64,
    route: RoomRoute,
    scrolls: FrontScrollComparison,
) -> Result<(), Outcome> {
    let Some(front) = evidence else {
        return Ok(());
    };
    front.compare(cut, route, scrolls)
}

fn check_shared_facts(
    cut: u64,
    rooms: Sides<&crate::replay::played::Room<'_>>,
    blackouts: Sides<Option<Blank>>,
) -> Result<(), Outcome> {
    (if blackouts.right == blackouts.left && rooms.right.state.blackout == rooms.left.state.blackout
    {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "paired live Blackout fact"))
    })?;
    assert_eq!(rooms.right.clock, rooms.left.clock, "frame clock at {cut}");
    if rooms.right.video.picture == rooms.left.video.picture
        && rooms.right.video.published_palette == rooms.left.video.published_palette
    {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "paired background picture"))
    }
}

fn check_progress(cut: u64, rooms: Sides<&crate::replay::played::Room<'_>>) -> Result<(), Outcome> {
    if rooms.right.progress == rooms.left.progress {
        Ok(())
    } else {
        Err(Outcome::Difference {
            cut,
            field: "paired.state.progress".into(),
        })
    }
}

fn check_enabled_write(
    cut: u64,
    shaft: &ShaftPublication,
    rooms: Sides<&crate::replay::played::Room<'_>>,
) -> Result<(), Outcome> {
    if matches!(shaft, ShaftPublication::First)
        && (rooms.left.video.pending_platform().is_none()
            || rooms.left.video.video.batch.oam == rooms.right.video.video.batch.oam)
    {
        Err(data_failure(
            Some(cut),
            "enabled shaft picture did not write the batch",
        ))
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Sides<T> {
    left: T,
    right: T,
}

fn compare(
    cut: u64,
    rooms: Sides<&crate::replay::played::Room<'_>>,
    Sides {
        left: output,
        right: paired,
    }: Sides<&played::Outputs>,
) -> Result<(), Outcome> {
    let left = rooms.left.state;
    let right = rooms.right.state;
    let first = [
        station_difference(left, right),
        state_difference(left, right),
        output_difference(output, paired),
        carried_output_difference(output, paired),
    ]
    .into_iter()
    .flatten()
    .next();
    match first {
        Some(field) => Err(Outcome::Difference { cut, field }),
        None => Ok(()),
    }
}

fn station_difference(left: &played::State, right: &played::State) -> Option<String> {
    [
        differs(
            "paired.state.station.actors",
            &left.station.actors,
            &right.station.actors,
        ),
        differs(
            "paired.state.station.escape_shaft",
            &left.station.escape_shaft,
            &right.station.escape_shaft,
        ),
        differs(
            "paired.state.samus.movement.jump_held",
            &left.samus.movement.jump_held,
            &right.samus.movement.jump_held,
        ),
        differs(
            "paired.state.samus.drawn_controls.held",
            &left.samus.drawn_controls.sample.held,
            &right.samus.drawn_controls.sample.held,
        ),
        differs(
            "paired.state.samus.drawn_controls.pressed",
            &left.samus.drawn_controls.sample.pressed,
            &right.samus.drawn_controls.sample.pressed,
        ),
        differs(
            "paired.state.samus.last_draw_jump",
            &left.samus.last_draw_jump,
            &right.samus.last_draw_jump,
        ),
    ]
    .into_iter()
    .flatten()
    .next()
}

fn state_difference(left: &played::State, right: &played::State) -> Option<String> {
    [
        differs("paired.state.samus", &left.samus, &right.samus),
        differs("paired.state.health", &left.health, &right.health),
        differs("paired.state.hud", &left.hud, &right.hud),
        differs("paired.state.camera", &left.camera, &right.camera),
        differs("paired.state.exposure", &left.exposure, &right.exposure),
        differs("paired.state.passage", &left.passage, &right.passage),
        differs("paired.state.station", &left.station, &right.station),
        differs("paired.state.quake", &left.quake, &right.quake),
        differs("paired.state.play_time", &left.play_time, &right.play_time),
        differs("paired.state.sender", &left.sender, &right.sender),
        differs("paired.state.arrival", &left.arrival, &right.arrival),
        differs("paired.state.palette", &left.palette, &right.palette),
    ]
    .into_iter()
    .flatten()
    .next()
}

fn output_difference(output: &played::Outputs, paired: &played::Outputs) -> Option<String> {
    [
        differs("paired.output.movement", &output.movement, &paired.movement),
        differs(
            "paired.output.sound_offers",
            &output.sound_offers,
            &paired.sound_offers,
        ),
        differs(
            "paired.output.effect_writes",
            &output.effect_writes,
            &paired.effect_writes,
        ),
        differs("paired.output.contact", &output.contact, &paired.contact),
        differs("paired.output.doors", &output.doors, &paired.doors),
        differs("paired.output.health", &output.health, &paired.health),
        differs("paired.output.hud", &output.hud, &paired.hud),
        differs(
            "paired.output.early_map_position",
            &output.early_map_position,
            &paired.early_map_position,
        ),
    ]
    .into_iter()
    .flatten()
    .next()
}

fn carried_output_difference(output: &played::Outputs, paired: &played::Outputs) -> Option<String> {
    [
        differs(
            "paired.output.station.ceres_doors",
            &output.station.ceres_doors,
            &paired.station.ceres_doors,
        ),
        differs(
            "paired.output.station.shaft_actors",
            &output.station.shaft_actors,
            &paired.station.shaft_actors,
        ),
        differs("paired.output.effects", &output.effects, &paired.effects),
        differs(
            "paired.output.blackout_handoff",
            &output.blackout_handoff,
            &paired.blackout_handoff,
        ),
        differs(
            "paired.output.next_mode",
            &output.next_mode,
            &paired.next_mode,
        ),
        differs("paired.output.quake", &output.quake, &paired.quake),
        differs(
            "paired.output.opening_hud",
            &output.opening_hud,
            &paired.opening_hud,
        ),
    ]
    .into_iter()
    .flatten()
    .next()
}

fn differs<T: PartialEq>(field: &str, left: &T, right: &T) -> Option<String> {
    if left == right {
        None
    } else {
        Some(field.to_owned())
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn carried_shaft_gameplay_pairs_the_admitted_turns() -> Result<(), Outcome> {
    let fixture = tests::RoomFixture::load()?;
    slide::check_switches(&fixture)?;
    let (mut run, mut rows, previous) = fixture.start(super::super::HALL, 0)?;
    let controller = seed_controller(&previous)?;
    run.scope_pictures(PictureScope::ShaftActors);
    let mut checked_pictures = 0_usize;
    let mut cursor = super::super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=434 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = cursor.turn(current, cut, place);
        let prior = if cut > 224 {
            Some(super::HeldHall {
                video: Box::new(run.view()?.video.clone()),
                station: run.view()?.state.station.clone(),
            })
        } else {
            None
        };
        let _ = turn.fields(&mut run)?;
        if let Some(held) = prior {
            checked_pictures = checked_pictures.saturating_add(hall_picture(&run, &turn, &held)?);
        }
        if cut == 224 {
            let front = FrontScrollEvidence::start(
                run.picture_scope,
                run.view()?.video.video.batch.registers.scroll[0],
            );
            run.pair_gameplay(Witness::new(&run, cut, Some(front))?);
        }
        cursor.finish(turn.current);
    }
    report_shaft_pair(run, checked_pictures)
}

fn hall_picture(run: &Run, turn: &Turn, held: &super::HeldHall) -> Result<usize, Outcome> {
    let selected = Selection::at(run.witnesses, turn)?;
    check_hall_publication(held, run, turn, selected.writer)?;
    let retained = usize::from(run.witnesses.shaft()?.locked_prefix);
    let super::PictureRead {
        native: physical, ..
    } = picture(
        &super::PictureVideos {
            produced: game::state::video::Video::clone(&run.view()?.video.video),
            held: game::state::video::Video::clone(&held.video.video),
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
    run.pair_gameplay(Witness::new(&run, 0, Some(front))?);
    let mut history_checks = 0_usize;
    let mut cursor = super::super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=331 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = cursor.turn(current, cut, place);
        if cut == 223 {
            check_resumed_front(&turn, &run)?;
            let _ = palette::resume(&run, &turn)?;
        }
        let output = turn.advance(&mut run)?;
        assert_eq!(output.outputs.doors.aligned_start.is_some(), cut == 222);
        if cut == 222 {
            check_departure(&turn, &run)?;
        }
        if cut >= 171 {
            history_checks = history_checks.saturating_add(check_jump(&turn, &run)?);
        }
        if cut == 291 {
            run.restore_front_pair(cut)?;
        }
        cursor.finish(turn.current);
    }
    report_jump_coverage(run, history_checks)?;
    palette::held_changes(&fixture)
}

fn check_departure(turn: &Turn, run: &Run) -> Result<(), Outcome> {
    let expected = crate::replay::played::seed::front_alignment(&turn.current)?;
    tests::diagnostic(&format!("front alignment at departure {}", turn.cut));
    if run.view()?.video.picture.alignment == expected {
        Ok(())
    } else {
        Err(data_failure(Some(turn.cut), "departure front alignment"))
    }
}

fn check_resumed_front(turn: &Turn, run: &Run) -> Result<(), Outcome> {
    let pair = run.paired_gameplay.as_ref().expect("front-scroll pair");
    let mut resumed = run.restore_room(222)?;
    resumed.replace_production(crate::replay::played::restored_production(
        &pair.right,
        222,
    )?);
    let doors = resumed.view()?.state.passage.doors.clone();
    let passing = resumed.room_work(turn)?;
    let _ = resumed.room_output(turn, &doors, &passing)?;
    let picture = resumed.view()?.video;
    let expected = crate::replay::played::seed::front_scroll(&turn.current)?;
    let prepared = picture.picture.prepared_front;
    if first_scroll(&picture.video) == expected
        && prepared.x.0 == expected.x
        && prepared.y.0 == expected.y
    {
        Ok(())
    } else {
        Err(data_failure(Some(turn.cut), "resumed front scroll"))
    }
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
    if foreground.ordinary == 0 || foreground.passage == 0 || history_checks != 644 {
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

impl Run<'_> {
    fn restore_front_pair(&mut self, cut: u64) -> Result<(), Outcome> {
        let pair = self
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
        let resumed = self.restore_room(cut)?;
        *self = Run {
            paired_gameplay: Some(Witness {
                right: restored,
                ..pair
            }),
            ..resumed
        };
        Ok(())
    }
}

fn check_jump(turn: &Turn, run: &Run) -> Result<usize, Outcome> {
    use crate::replay::{compare::compare, played::samus};
    let keep = |field: &crate::replay::compare::Observation| {
        matches!(
            field.field.as_str(),
            "movement.jump-held"
                | "movement.last-draw-jump"
                | "movement.drawn-controls.held"
                | "movement.drawn-controls.pressed"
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
    run.pair_gameplay(Witness::new(&run, 0, None)?);
    let initial = run.view()?.video.video.memory.clone();
    let initial_light = run.view()?.video.video.committed.brightness;
    let mut cursor = super::super::super::RoomTurnCursor::new(previous, controller);
    for cut in 1..=222 {
        let current = rows.record(cut)?;
        let place = rows.place(cut)?;
        let turn = cursor.turn(current, cut, place);
        let _ = turn.fields(&mut run)?;
        check_discarded_arrival(&run, &initial, cut)?;
        cursor.finish(turn.current);
    }
    assert_ne!(
        run.view()?.state.arrival.arrival.room_preparation(),
        types::RoomPreparation::Preparing
    );
    assert_ne!(run.view()?.video.standard_objects(), None);
    assert!(
        run.view()?.video.video.memory.vram != initial.vram,
        "the arrival uploads tiles"
    );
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
    let enabled = run.production.picture();
    assert!(enabled == pair.right.picture(), "arrival picture at {cut}");
    if cut == 222 {
        assert_eq!(enabled.err(), None);
    }
    assert_eq!(
        right.video.standard_objects(),
        run.view()?.video.standard_objects()
    );
    assert!(
        &right.video.video.memory == initial,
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
    let entry = cursor.turn(rows.record(443)?, 443, rows.place(443)?);
    blackout::check_held_entry(&mut run.restore_room(442)?, &entry)?;
    run.pair_gameplay(Witness::new(&run, 442, None)?);
    let initial_light = run.view()?.video.video.committed.brightness;
    for cut in 443..=518 {
        let local = paired_turn(&mut run, &mut rows, &mut cursor, cut)?;
        if matches!(local, 200 | 239) {
            run.restore_front_pair(cut)?;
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
    let turn = cursor.turn(current, cut, place);
    blackout::advance(run, &turn)
        .inspect_err(|error| report_pair(cut, turn.place.borrowed(), error))?;
    let local = turn.place.local_cut;
    cursor.finish(turn.current);
    Ok(local)
}

fn report_pair(cut: u64, place: RowLocation<&str>, error: &Outcome) {
    tests::diagnostic(&format!(
        "Blackout pair at {cut} ({} {}): {error:?}",
        place.row, place.local_cut
    ));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn resumed_shaft_background_matches_every_recorded_cut() -> Result<(), Outcome> {
    const FIRST: u64 = 4757;
    let fixture = tests::RoomFixture::load()?;
    let (mut run, mut rows, previous) = fixture.start("any-ceres-arrival", 0)?;
    let mut cursor = crate::replay::played::RoomTurnCursor::seeded(previous)?;
    for cut in 1..=FIRST.strict_add(239) {
        let turn = cursor.turn(rows.record(cut)?, cut, rows.place(cut)?);
        if cut == FIRST {
            run.pair_gameplay(Witness::new(&run, cut.strict_sub(1), None)?);
        }
        let resumed = restore_discarded_shaft(&run, &turn)?;
        let _ = turn.fields(&mut run)?;
        if let Some(enabled) = resumed {
            check_resumed_shaft(&run, &enabled, &turn)?;
        }
        cursor.finish(turn.current);
    }
    Ok(())
}

fn check_resumed_shaft(live: &Run, resumed: &Run, turn: &Turn) -> Result<(), Outcome> {
    use crate::replay::played::room_video::picture::controls;
    let right = resumed.view()?;
    if right.state != live.view()?.state {
        return Err(checkpoint_failure(turn.cut));
    }
    controls::check_shaft_scroll(turn, &right.video.video)?;
    controls::check_shaft_objects(turn, &right.video.video)
}

fn restore_discarded_shaft<'a>(run: &Run<'a>, turn: &Turn) -> Result<Option<Run<'a>>, Outcome> {
    let Some(pair) = &run.paired_gameplay else {
        return Ok(None);
    };
    let prior = turn.cut.strict_sub(1);
    let mut resumed = run.restore_room(prior)?;
    resumed.replace_production(crate::replay::played::restored_production(
        &pair.right,
        prior,
    )?);
    let doors = resumed.view()?.state.passage.doors.clone();
    let passing = resumed.room_work(turn)?;
    let _ = resumed.room_output(turn, &doors, &passing)?;
    Ok(Some(resumed))
}
