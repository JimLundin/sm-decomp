use super::{Controller, FrameEnd, Part, Scenes, finished, frame_input};
use crate::replay::compare::Observation;
use crate::replay::index::{Case, Start};
use crate::replay::played::{at, open_rows, read_lock};
use crate::replay::readers::{
    ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader,
};
use crate::replay::{Outcome, Sources, data_failure, production_failure};
use game::production::{Production, ProductionOutputs, Rules, SceneContent, SceneFrame};

use game::{IntroState, ModeState};
use scenes::intro::IntroReport;

pub(crate) struct Inputs {
    first: u64,
    frames: Vec<FrameEnd>,
}

impl Inputs {
    pub(crate) fn advance(
        &self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        let frame = lookup(&self.frames, self.first, cut)?;
        production
            .advance(SceneFrame::Intro(frame).into())
            .map_err(|fault| production_failure(cut, fault))
    }
}

pub(crate) struct Expected {
    first: u64,
    cuts: Vec<ExpectedCut>,
}

impl Expected {
    pub(crate) fn read(&self, cut: u64) -> Result<ExpectedCut, Outcome> {
        lookup(&self.cuts, self.first, cut).cloned()
    }
}

fn lookup<T>(values: &[T], first: u64, cut: u64) -> Result<&T, Outcome> {
    cut.checked_sub(first)
        .and_then(|offset| usize::try_from(offset).ok())
        .and_then(|offset| values.get(offset))
        .ok_or_else(|| data_failure(Some(cut), "indexed intro cut"))
}

pub(crate) fn actual(
    production: &Production,
    report: Option<&IntroReport>,
) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Script(state))) =
        production.world().and_then(|world| world.mode.as_ref())
    else {
        return Err(data_failure(None, "intro owned scope"));
    };
    let (mut fields, outputs) = super::actual(Part::Flashback, state, report);
    fields.extend(outputs);
    Ok(fields)
}

pub(crate) fn initial(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Script(state))) =
        production.world().and_then(|world| world.mode.as_ref())
    else {
        return Err(data_failure(None, "intro null scope"));
    };
    let mut fields = super::observations(&super::View {
        part: Part::Flashback,
        state: &state.intro,
        colours: &state.colours,
    });
    fields.extend(super::actual(Part::Flashback, state, None).1);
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
    let mut controller = Controller::seeded(&seed.wram)?;
    let mut began = seed.clone();
    let mut previous = seed;
    let first = start.saturating_add(1);
    let schedule: Vec<_> = (first..=case.end.cut_inclusive).collect();
    let mut inputs = Inputs {
        first,
        frames: Vec::with_capacity(schedule.len()),
    };
    let mut expected = Expected {
        first,
        cuts: Vec::with_capacity(schedule.len()),
    };
    for &cut in &schedule {
        let current = rows.record(cut).map_err(|outcome| at(cut, outcome))?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "indexed intro rows join"));
        }
        inputs.frames.push(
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
        expected.cuts.push(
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
        SceneContent::Intro(Box::new(content)),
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
        expected: ExpectedReader::Intro(expected),
    })
}
