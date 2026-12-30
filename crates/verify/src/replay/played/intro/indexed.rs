use super::{Controller, Part, Scenes, frame_input, is_finished, music_request};
use crate::replay::compare::Observation;
use crate::replay::index::{Borrowed, Case, Start};
use crate::replay::played::{at, open_rows, read_lock};
use crate::replay::readers::{ActualReader, AdmittedCase, CutTape, ExpectedReader, InputReader};
use crate::replay::{Outcome, Sources, data_failure};
use flow::modes::OpeningMusicState;
use game::production::{Production, Rules, SceneContent};

use game::{IntroState, ModeState};
use scenes::intro::IntroReport;

pub(super) fn music(state: &sound::MusicRequestState) -> Result<Observation, Outcome> {
    Observation::encoded("music.state", state)
}

pub(super) fn with_music(
    expected: crate::replay::readers::ExpectedCut,
    current: &oracle_record::FrameRecord,
) -> Result<crate::replay::readers::ExpectedCut, Outcome> {
    let field = Observation::encoded("music.state", &music_request::recorded(current)?)?;
    let fields = expected
        .fields
        .into_iter()
        .chain(std::iter::once(field.clone()))
        .collect();
    let semantics: Vec<Observation> = expected
        .semantics
        .into_iter()
        .chain(std::iter::once(field))
        .collect();
    Ok(crate::replay::readers::ExpectedCut {
        fields,
        semantic_count: semantics.len(),
        semantics,
        ..expected
    })
}

pub(crate) fn actual(
    production: &Production,
    report: Option<&IntroReport>,
) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Script(state))) = production.world().mode.as_ref() else {
        return Err(data_failure(None, "intro owned scope"));
    };
    let super::IntroObservations {
        semantics: mut fields,
        outputs,
    } = super::actual(Part::Flashback, &state.scene, report)?;
    fields.extend(outputs);
    fields.push(music(state.opening.music())?);
    Ok(fields)
}

pub(crate) fn initial(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Script(state))) = production.world().mode.as_ref() else {
        return Err(data_failure(None, "intro null scope"));
    };
    let mut fields = super::observations(&super::View {
        part: Part::Flashback,
        state: state.scene.intro.clone(),
        colours: state.scene.colours.clone(),
    })?;
    fields.extend(super::actual(Part::Flashback, &state.scene, None)?.outputs);
    fields.push(music(state.opening.music())?);
    Ok(fields)
}

struct IntroWalk {
    controller: Controller,
    began: oracle_record::FrameRecord,
    previous: oracle_record::FrameRecord,
}

impl IntroWalk {
    fn input(
        &self,
        current: &oracle_record::FrameRecord,
    ) -> Result<game::production::played::intro::ScriptTurn, Outcome> {
        frame_input(
            Part::Flashback,
            super::InputCut {
                controller: self.controller,
                began: &self.began,
                previous: &self.previous,
                current,
            },
        )
    }

    fn advance(&mut self, current: oracle_record::FrameRecord) {
        self.controller = self.controller.read(&current);
        if is_finished(&current) {
            self.began = current.clone();
        }
        self.previous = current;
    }
}

fn seeded_playback(
    reading: &mut super::Reading,
    seed: &oracle_record::FrameRecord,
    start: u64,
) -> Result<game::production::played::intro::Playback<OpeningMusicState>, Outcome> {
    let state = reading
        .page_seed(seed, scenes::intro::state::IntroStage::PageOneWaits)
        .map_err(|outcome| at(start, outcome))?;
    super::playback(state, seed)
}

fn joined(
    previous: &oracle_record::FrameRecord,
    current: &oracle_record::FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    if current.video_frame == previous.video_frame.wrapping_add(1) {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "indexed intro rows join"))
    }
}

fn admit_production(
    playback_state: game::production::played::intro::Playback<OpeningMusicState>,
    content: super::IntroContent,
    start: u64,
) -> Result<Production, Outcome> {
    Production::admit_scene(
        ModeState::Intro(IntroState::Script(Box::new(playback_state))),
        SceneContent::Intro(Box::new(content), Box::new(super::music_request::bank()?)),
        Rules {
            intro: super::RULES,
            ..Rules::default()
        },
    )
    .map_err(|_| data_failure(Some(start), "indexed intro production"))
}

pub(crate) fn admit(case: &Case<Borrowed>, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Start::CacheCut { frame: start } = case.start else {
        return Err(data_failure(None, "indexed intro seed"));
    };
    let lock = read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, &case.row)?;
    let seed = rows.record(start)?;
    let Scenes {
        content,
        mut reading,
    } = Scenes::import(&sources.rom, Part::Flashback)?;
    let playback_state = seeded_playback(&mut reading, &seed, start)?;
    let mut walk = IntroWalk {
        controller: Controller::seeded(&seed.wram)?,
        began: seed.clone(),
        previous: seed,
    };
    let first = start.saturating_add(1);
    let schedule: Vec<u64> = (first..=case.end.cut_inclusive).collect();
    let mut inputs = CutTape::new(first, Vec::with_capacity(schedule.len()));
    let mut expected = CutTape::new(first, Vec::with_capacity(schedule.len()));
    for &cut in &schedule {
        let current = rows.record(cut).map_err(|outcome| at(cut, outcome))?;
        joined(&walk.previous, &current, cut)?;
        inputs.push(walk.input(&current).map_err(|outcome| at(cut, outcome))?);
        let observed = reading
            .expected(&walk.began, &current, &content)
            .and_then(|read| with_music(read, &current))
            .map_err(|outcome| at(cut, outcome))?;
        expected.push(observed);
        walk.advance(current);
    }
    Ok(AdmittedCase {
        production: admit_production(playback_state, content, start)?,
        actual: ActualReader::Intro,
        schedule,
        inputs: InputReader::Intro(inputs),
        expected: ExpectedReader::RecordedCuts(expected),
    })
}
