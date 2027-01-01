use super::{Outcome, Production, RoomCut, Run, SceneFrame, Turn, data_failure, played};
use crate::replay::played::hud;
use game::production::{Bus, ProductionFault, RoomAdmission};

pub(super) fn fresh(run: &Run) -> RoomAdmission {
    RoomAdmission::new(run.played.content().clone(), run.played.rules().clone()).unwrap()
}

pub(super) fn transfer(sender: Production, receiver: &RoomAdmission) -> Production {
    let saved = sender.save().unwrap();
    drop(sender);
    let restored = receiver.admit(receiver.restore(&saved).unwrap()).unwrap();
    assert!(restored.save().unwrap() == saved, "fresh room checkpoint");
    restored
}

#[derive(Clone)]
pub(super) struct Input {
    controls: played::Inputs,
    hud: played::HudFrame,
    passing: played::passage::Passing,
    language: types::options::Language,
}

impl Input {
    pub(super) fn read(run: &mut Run, turn: &Turn) -> Result<Self, Outcome> {
        let passing = run.room_work(turn)?;
        let doors = &run.view()?.state.passage.doors;
        let seed = run
            .room
            .as_ref()
            .ok_or_else(|| data_failure(Some(turn.cut), "receiver room seed"))?;
        Ok(Self {
            controls: run.room_inputs(turn, doors)?,
            hud: hud::frame(&seed.hud, turn.controller),
            passing,
            language: run.language,
        })
    }

    pub(super) fn timing(&self, timing: played::passage::Timing) -> Self {
        Self {
            passing: played::passage::Passing {
                timing,
                admitted: self.passing.admitted.clone(),
            },
            ..self.clone()
        }
    }

    pub(super) const fn observed(&self) -> played::passage::Timing {
        self.passing.timing
    }

    pub(super) fn advance(
        &self,
        production: &mut Production,
        pictures: played::PictureSinks,
    ) -> Result<Bus, ProductionFault> {
        production.advance(
            SceneFrame::Played(RoomCut {
                frame: played::Frame {
                    inputs: &self.controls,
                    passing: &self.passing,
                    hud: self.hud,
                },
                pictures,
                language: Some(self.language),
            })
            .into(),
        )
    }
}
