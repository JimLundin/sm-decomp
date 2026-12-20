mod expected;
mod inputs;

use super::intro_sources::{self, Join};
use super::{Sources, compare::Observation, data_failure, index::Case, readers, result::Outcome};
use game::production::{
    Production, Rules, SceneContent,
    played::flashback::{EncounterState, Publication, RoomBackgroundY, publish_flash},
};
use game::{IntroState, ModeState};
#[cfg(test)]
use import::rom::Rom;
use oracle_record::FrameRecord;
use render::{Colour, PALETTE_SLOTS, Palette, ROW_COLOURS};
use scenes::intro::state::FightVisibility;

pub(crate) use inputs::Inputs;

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<readers::AdmittedCase, Outcome> {
    let Some(Join::Flashback { handoff, segments }) = &case.intro_join else {
        return Err(data_failure(None, "flashback sources"));
    };
    let first = case
        .first_cut()
        .ok_or_else(|| data_failure(None, "flashback first comparison"))?;
    let cuts = first..=case.end.cut_inclusive;
    let lock = super::read_lock(sources)?;
    let (rows, press) = handoff.before(
        intro_sources::SegmentStart {
            row: &case.row,
            cut: first,
        },
        sources,
        &lock,
    )?;
    let image = super::cartridge::open(&sources.rom)?;
    let rom = image.lorom();
    let art = super::cartridge::from_rom(&image)?.scenes.flashback;
    let mut stimuli = Inputs::new(&press, first)?;
    let native = expected::Expectations::new(rom)?;
    let mut expected = Vec::new();
    let mut last_turn = None;
    intro_sources::visit(
        intro_sources::RecordedRun { rows, seed: press },
        segments,
        cuts.clone(),
        |cut, prior, current| {
            let phase = if cut == first {
                inputs::CutPhase::Setup
            } else {
                inputs::CutPhase::Ongoing
            };
            let timing = inputs::timing(prior, current, cut, phase)?;
            let previous = last_turn.as_ref().unwrap_or(prior);
            stimuli.read(inputs::ActorTurn { previous, current }, timing, cut)?;
            expected.push(native.read_record(prior, current, cut)?);
            if timing.takes_turn() {
                last_turn = Some(current.clone());
            }
            Ok(())
        },
    )?;

    let production = Production::admit_scene(
        ModeState::Intro(IntroState::Flashback(Box::new(
            EncounterState::before_encounter(RoomBackgroundY(0)),
        ))),
        SceneContent::Flashback(Box::new(art)),
        Rules::default(),
    )
    .map_err(|_| data_failure(None, "flashback production admission"))?;

    Ok(readers::AdmittedCase {
        production,
        inputs: readers::InputReader::Flashback(stimuli),
        expected: readers::ExpectedReader::RecordedCuts(readers::CutTape::new(first, expected)),
        actual: readers::ActualReader::Flashback,
        schedule: cuts.collect(),
    })
}

pub(crate) fn actual(
    production: &Production,
    output: &Publication,
    cut: Option<u64>,
) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Flashback(state))) = production.world().mode.as_ref()
    else {
        return Err(data_failure(cut, "flashback owned scope"));
    };
    let mut observations = expected::state(state);
    observations.extend(expected::effects(output.effects));
    let colours = if let Some(colours) = output.effects.and_then(|effects| effects.palette) {
        let mut palette = Palette([Colour::BLACK; PALETTE_SLOTS]);
        publish_flash(&mut palette, colours);
        let [.., row] = palette.0.as_chunks::<ROW_COLOURS>().0 else {
            return Err(data_failure(cut, "flashback published palette row"));
        };
        Some(row.map(u16::from))
    } else {
        None
    };
    observations.extend(expected::palette(colours));
    let drawn = output.draw.as_ref().map(expected::draw).transpose();
    observations.push(expected::oam(drawn.map_err(super::sprite_refusal(cut))?));
    observations.push(expected::background(output.background_y.map(|y| y.0)));
    Ok(observations)
}

fn word(record: &FrameRecord, address: usize) -> u16 {
    let Some(bytes) = record
        .wram
        .get(address..)
        .and_then(<[u8]>::first_chunk::<2>)
    else {
        return 0;
    };
    u16::from_le_bytes(*bytes)
}

pub(crate) fn played_state(
    record: &FrameRecord,
    visibility: FightVisibility,
    encounter: Option<&scenes::flashback::EncounterState>,
) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
    let started = visibility == FightVisibility::InFront && word(record, 0x1b1d) != 0;
    let field = "intro-encounter.started";
    let mut expected = Vec::from([Observation::quantity(field, i64::from(started))]);
    let mut actual = Vec::from([Observation::quantity(field, i64::from(encounter.is_some()))]);
    if started {
        let observed = expected::decode(record, expected::pending_start(record))
            .ok_or_else(|| data_failure(None, "played intro encounter"))?;
        expected.extend(expected::state(&observed));
    }
    if let Some(encounter) = encounter {
        actual.extend(expected::state(encounter));
    }
    Ok((expected, actual))
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn an_observed_actor_turn_survives_a_held_input_clock() {
    let sources = super::played::tests::sources();
    let lock = super::read_lock(&sources).unwrap();
    let index = super::index::Index::parse(include_str!("../../../../scenarios/replay/index.toml"))
        .unwrap();
    let case = index
        .cases
        .iter()
        .find(|case| case.id.0 == "flashback/zebes-encounter")
        .unwrap();
    let (mut rows, pending) = intro_sources::origin(case, &sources, &lock).unwrap();
    let first_turn = pending.index.checked_add(1).unwrap();
    let mut current = rows.record(first_turn).unwrap();
    let clock = inputs::CINEMATIC_FRAME..inputs::CINEMATIC_FRAME + 2;
    current.wram[clock.clone()].copy_from_slice(&pending.wram[clock]);
    assert!(
        !inputs::timing(&pending, &current, first_turn, inputs::CutPhase::Ongoing)
            .unwrap()
            .takes_turn()
    );
    let rom = Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let native = expected::Expectations::new(rom.lorom()).unwrap();
    let receipt = native.read_record(&pending, &current, first_turn).unwrap();
    assert!(
        receipt
            .fields
            .contains(&Observation::quantity("flashback.turn", 1))
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flashback_checkpoint_is_bound_to_its_imported_shows() {
    use game::production::AdmissionFault;
    use scenes::flashback::{Brain, BrainPhase, FlashBeats, PriorHits};
    use types::program::{At, Cursor, Frames, Step, StepIndex, clip};

    let sources = super::played::tests::sources();
    let rom = super::cartridge::open(&sources.rom).unwrap();
    let mut art = super::cartridge::from_rom(&rom).unwrap().scenes.flashback;
    let admit = |cursor, art: &data::assets::flashback::Scene| {
        let mut state = EncounterState::before_encounter(RoomBackgroundY(0));
        state.brain = Some(Brain {
            phase: BrainPhase::Endures {
                hits: PriorHits::NONE,
            },
            flash: FlashBeats::NONE,
            breath: cursor,
        });
        Production::admit_scene(
            ModeState::Intro(IntroState::Flashback(Box::new(state))),
            SceneContent::Flashback(Box::new(art.clone())),
            Rules::default(),
        )
    };
    let shown = Cursor {
        at: At::On(StepIndex(0)),
        ..clip::START
    };
    let current = admit(shown, &art).unwrap();
    let saved = current.save().unwrap();
    assert_eq!(current.restore_from(&saved).unwrap(), current);
    let control = StepIndex(art.programs.brain.0.len() - 1);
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
        assert_eq!(admit(invalid, &art), Err(AdmissionFault::WrongScope));
    }
    let Step::Show { hold, .. } = &mut art.programs.brain.0[0] else {
        panic!("missing opening breath")
    };
    *hold = Frames::new(hold.get() + 1).unwrap();
    let changed = admit(shown, &art).unwrap();
    assert_eq!(
        changed.restore_from(&saved),
        Err(AdmissionFault::ContentChanged)
    );
}
