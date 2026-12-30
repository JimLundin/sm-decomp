mod colours;
pub(super) mod expected;
mod inputs;

use super::intro_sources::{self, Join};
use super::{
    Sources,
    compare::Observation,
    data_failure,
    index::{Borrowed, Case},
    readers::{self, AdmittedCase},
    result::Outcome,
};
use game::production::{
    Production, Rules, SceneContent,
    played::flashback::{EncounterState, FlashRow, Publication, RoomBackgroundY, publish_flash},
};
use game::{IntroState, ModeState};
#[cfg(test)]
use import::rom::Rom;
use oracle_record::FrameRecord;
use render::Palette;
use scenes::intro::state::FightVisibility;

pub(crate) use inputs::Inputs;

pub(crate) fn admit(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Some(Join::Flashback { handoff, segments }) = &case.intro_join else {
        return Err(data_failure(None, "flashback sources"));
    };
    let first = case
        .first_cut()
        .ok_or_else(|| data_failure(None, "flashback first comparison"))?;
    let cuts = first..=case.end.cut_inclusive;
    let lock = super::read_lock(sources)?;
    let start = intro_sources::SegmentStart {
        row: case.row.clone(),
        cut: first,
    };
    let records = handoff.before(&start, sources, &lock)?;
    let image = super::cartridge::open(&sources.rom)?;
    let rom = image.lorom();
    let art = super::cartridge::from_rom(&image)?.scenes.flashback;
    let mut stimuli = Inputs::new(&records.seed, first)?;
    let native = expected::Expectations::new(rom)?;
    let expected = intro_sources::visit(records, segments, cuts.clone(), |cut, prior, current| {
        let timing = inputs::timing(prior, current, cut, cut_phase(cut, first))?;
        let record = native.read_record(prior, current, cut)?;
        let reading = inputs::CutReading {
            cut,
            timing,
            reached: record.reached,
        };
        stimuli.read(prior, current, reading)?;
        Ok(record.observations)
    })?;
    Ok(AdmittedCase {
        production: flashback_production(art)?,
        inputs: readers::InputReader::Flashback(stimuli),
        expected: readers::ExpectedReader::RecordedCuts(readers::CutTape::new(first, expected)),
        actual: readers::ActualReader::Flashback,
        schedule: cuts.collect(),
    })
}

const fn cut_phase(cut: u64, first: u64) -> inputs::CutPhase {
    if cut == first {
        inputs::CutPhase::Setup
    } else {
        inputs::CutPhase::Ongoing
    }
}

fn flashback_production(art: data::assets::flashback::Scene) -> Result<Production, Outcome> {
    Production::admit_scene(
        ModeState::Intro(IntroState::Flashback(Box::new(
            EncounterState::before_encounter(RoomBackgroundY(0)),
        ))),
        SceneContent::Flashback(Box::new(art)),
        Rules::default(),
    )
    .map_err(|_| data_failure(None, "flashback production admission"))
}

#[derive(Clone, Copy)]
pub(crate) struct Projection<'inputs> {
    pub(crate) inputs: &'inputs Inputs,
    pub(crate) cut: u64,
}

pub(crate) fn actual(
    production: &Production,
    output: &Publication,
    projection: Option<Projection<'_>>,
) -> Result<Vec<Observation>, Outcome> {
    let cut = projection.map(|projected| projected.cut);
    let Some(ModeState::Intro(IntroState::Flashback(state))) = production.world().mode.as_ref()
    else {
        return Err(data_failure(cut, "flashback owned scope"));
    };
    let semantics = expected::state(state)?;
    let effects = expected::effects(output.effects)?;
    let colours = flash_colours(output, projection)?;
    let drawn = output
        .draw
        .as_ref()
        .map(expected::draw)
        .transpose()
        .map_err(|refusal| super::sprite_refusal(cut, refusal))?;
    let oam = expected::oam(drawn.as_deref())?;
    let background = expected::background(output.background_y.map(|RoomBackgroundY(y)| y))?;
    Ok(semantics
        .into_iter()
        .chain(effects)
        .chain(colours)
        .chain([oam, background])
        .collect())
}

fn flash_colours(
    output: &Publication,
    projection: Option<Projection<'_>>,
) -> Result<Option<Observation>, Outcome> {
    match (
        output.effects.and_then(|effects| effects.palette),
        projection,
    ) {
        (Some(flash), Some(Projection { inputs, cut })) => Ok(inputs
            .reached_colours(cut)?
            .map(|reached| reached.produced(&flashed(flash), colours::FIELD))),
        (None, _) | (Some(_), None) => Ok(None),
    }
}

fn flashed(flash: FlashRow) -> Palette {
    let mut palette = Palette::BLACK;
    publish_flash(&mut palette, flash);
    palette
}

pub(super) fn composite_colours(
    record: &FrameRecord,
    palette: &Palette,
    field: &str,
) -> Result<crate::replay::compare::ObservationLanes<Observation>, Outcome> {
    let reached = colours::Reached::read(record)?;
    Ok(crate::replay::compare::ObservationLanes {
        expected: reached.recorded(record, field)?,
        actual: reached.produced(palette, field),
    })
}

fn word(record: &FrameRecord, address: usize) -> u16 {
    match record.wram.get(address..address.saturating_add(2)) {
        Some(&[low, high]) => u16::from_le_bytes([low, high]),
        Some(_) | None => 0,
    }
}

#[derive(serde::Serialize)]
enum EncounterPresence {
    Offstage,
    Onstage,
}

pub(crate) fn played_state(
    record: &FrameRecord,
    visibility: FightVisibility,
    encounter: Option<&scenes::flashback::EncounterState>,
) -> Result<crate::replay::compare::ObservationLanes<Vec<Observation>>, Outcome> {
    let recorded = if visibility == FightVisibility::InFront && word(record, 0x1b1d) != 0 {
        EncounterPresence::Onstage
    } else {
        EncounterPresence::Offstage
    };
    let played = match encounter {
        Some(_) => EncounterPresence::Onstage,
        None => EncounterPresence::Offstage,
    };
    let field = "intro-encounter.started";
    let recorded_start = Observation::encoded(field, &recorded)?;
    let played_start = Observation::encoded(field, &played)?;
    let recorded_state = match recorded {
        EncounterPresence::Onstage => recorded_encounter(record)?,
        EncounterPresence::Offstage => Vec::new(),
    };
    let played_state = match encounter {
        Some(current) => expected::state(current)?,
        None => Vec::new(),
    };
    Ok(crate::replay::compare::ObservationLanes {
        expected: std::iter::once(recorded_start)
            .chain(recorded_state)
            .collect(),
        actual: std::iter::once(played_start).chain(played_state).collect(),
    })
}

fn recorded_encounter(record: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    let observed = expected::decode(record, expected::pending_start(record))
        .ok_or_else(|| data_failure(None, "played intro encounter"))?;
    expected::state(&observed)
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn an_observed_actor_turn_survives_a_held_input_clock() -> Result<(), Outcome> {
    let sources = super::played::tests::sources();
    let lock = super::read_lock(&sources).unwrap();
    let index = super::index::Index::parse(crate::replay::REPLAY_INDEX_TEXT).unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.as_str() == "flashback/zebes-encounter")
        .unwrap();
    let intro_sources::RecordedRun {
        mut rows,
        seed: pending,
    } = intro_sources::origin(case, &sources, &lock).unwrap();
    let first_turn = pending.index.checked_add(1).unwrap();
    let mut current = rows.record(first_turn).unwrap();
    let clock = inputs::CINEMATIC_FRAME..inputs::CINEMATIC_FRAME + 2;
    current
        .wram
        .get_mut(clock.clone())
        .expect("current cinematic clock")
        .copy_from_slice(pending.wram.get(clock).expect("pending cinematic clock"));
    let timing = inputs::timing(&pending, &current, first_turn, inputs::CutPhase::Ongoing);
    assert_ne!(timing.unwrap().permission(), inputs::Permission::Actor);
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let native = expected::Expectations::new(rom.lorom()).unwrap();
    let receipt = native
        .read_record(&pending, &current, first_turn)
        .unwrap()
        .observations;
    let turn = Observation::encoded("flashback.turn", &actors::clock::Participation::Ran)?;
    assert_ne!(
        receipt.fields.iter().position(|field| field == &turn),
        None,
        "the receipt must contain the turn"
    );
    Ok(())
}

#[cfg(test)]
const fn first_hold(
    steps: &mut [types::program::Step<types::program::clip::Clip<scenes::flashback::ClipImage>>],
) -> Option<&mut types::program::Frames> {
    use types::program::Step;
    match steps.first_mut() {
        Some(Step::Show { hold, .. }) => Some(hold),
        Some(
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End,
        )
        | None => None,
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flashback_checkpoint_is_bound_to_its_imported_shows() {
    use game::production::AdmissionFault;
    use types::program::{At, Cursor, Frames, StepIndex, clip};

    let sources = super::played::tests::sources();
    let rom = super::cartridge::open(&sources.rom).unwrap();
    let mut art = super::cartridge::from_rom(&rom).unwrap().scenes.flashback;
    let shown = Cursor {
        at: At::On(StepIndex(0)),
        ..clip::START
    };
    let current = admit_breath(shown, &art).unwrap();
    let saved = current.save().unwrap();
    assert_eq!(current.restore_from(&saved).unwrap(), current);
    let control = StepIndex(art.scene.brain.steps().len() - 1);
    for invalid in [
        clip::START,
        Cursor {
            at: At::On(control),
            ..shown
        },
        Cursor {
            hold: Frames::of::<65535>(),
            ..shown
        },
    ] {
        assert_eq!(admit_breath(invalid, &art), Err(AdmissionFault::WrongScope));
    }
    let hold = first_hold(art.scene.brain.steps_mut()).expect("missing opening breath");
    *hold = Frames::new(hold.get() + 1).unwrap();
    let changed = admit_breath(shown, &art).unwrap();
    assert_eq!(
        changed.restore_from(&saved),
        Err(AdmissionFault::ContentChanged)
    );
}

#[cfg(test)]
fn admit_breath(
    breath: types::program::Cursor,
    art: &data::assets::flashback::Scene,
) -> Result<Production, game::production::AdmissionFault> {
    use scenes::flashback::{Brain, BrainPhase, FlashBeats, PriorHits};
    let state = EncounterState {
        brain: Some(Brain {
            phase: BrainPhase::Endures {
                hits: PriorHits::NONE,
            },
            flash: FlashBeats::NONE,
            breath,
        }),
        ..EncounterState::before_encounter(RoomBackgroundY(0))
    };
    Production::admit_scene(
        ModeState::Intro(IntroState::Flashback(Box::new(state))),
        SceneContent::Flashback(Box::new(art.clone())),
        Rules::default(),
    )
}
