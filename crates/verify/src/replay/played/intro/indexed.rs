use super::{Controller, Part, Scenes, finished, frame_input};
use crate::replay::compare::Observation;
use crate::replay::index::{Case, Start};
use crate::replay::played::{at, open_rows, read_lock};
use crate::replay::readers::{ActualReader, AdmittedCase, CutTape, ExpectedReader, InputReader};
use crate::replay::{Outcome, Sources, data_failure};
use game::production::{Production, Rules, SceneContent};

use game::{IntroState, ModeState};
use scenes::intro::IntroReport;

pub(crate) fn actual(
    production: &Production,
    report: Option<&IntroReport>,
) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Script(state))) = production.world().mode.as_ref() else {
        return Err(data_failure(None, "intro owned scope"));
    };
    let (mut fields, outputs) = super::actual(Part::Flashback, &state.scene, report)?;
    fields.extend(outputs);
    Ok(fields)
}

pub(crate) fn initial(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Script(state))) = production.world().mode.as_ref() else {
        return Err(data_failure(None, "intro null scope"));
    };
    let mut fields = super::observations(&super::View {
        part: Part::Flashback,
        state: &state.scene.intro,
        colours: &state.scene.colours,
    });
    fields.extend(super::actual(Part::Flashback, &state.scene, None)?.1);
    Ok(fields)
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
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
    let state = reading
        .page_seed(&seed, scenes::intro::state::IntroStage::PageOneWaits)
        .map_err(|outcome| at(start, outcome))?;
    let state = super::playback(state, &seed)?;
    let mut controller = Controller::seeded(&seed.wram)?;
    let mut began = seed.clone();
    let mut previous = seed;
    let first = start.saturating_add(1);
    let schedule: Vec<_> = (first..=case.end.cut_inclusive).collect();
    let mut inputs = CutTape::new(first, Vec::with_capacity(schedule.len()));
    let mut expected = CutTape::new(first, Vec::with_capacity(schedule.len()));
    for &cut in &schedule {
        let current = rows.record(cut).map_err(|outcome| at(cut, outcome))?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "indexed intro rows join"));
        }
        inputs.push(
            frame_input(
                Part::Flashback,
                super::InputCut {
                    controller,
                    began: &began,
                    previous: &previous,
                    current: &current,
                },
            )
            .map_err(|outcome| at(cut, outcome))?,
        );
        expected.push(
            reading
                .expected(&began, &current, &content)
                .map_err(|outcome| at(cut, outcome))?,
        );
        controller = controller.read(&current);
        if finished(&current) {
            began = current.clone();
        }
        previous = current;
    }
    let production = Production::admit_scene(
        ModeState::Intro(IntroState::Script(Box::new(state))),
        SceneContent::Intro(Box::new(content), super::music_request::bank()?),
        Rules {
            intro: super::RULES,
            ..Rules::default()
        },
    )
    .map_err(|_| data_failure(Some(start), "indexed intro production"))?;
    Ok(AdmittedCase {
        production,
        actual: ActualReader::Intro,
        schedule,
        inputs: InputReader::Intro(inputs),
        expected: ExpectedReader::RecordedCuts(expected),
    })
}
