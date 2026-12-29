use super::{
    Run, Stop, ceres_doors, compare, comparison_failure, finished, frame, played, quake, ridley,
    rows::{Playback, Rows, SeededCuts, Turn},
    seed_controller,
};
use crate::replay::played::ReplayStop;
use crate::replay::{
    compare::{Observation, ObservationLanes},
    data_failure,
    result::Outcome,
};
use game::production::{SceneFrame, SceneOutputs};
use oracle_record::FrameRecord;
use rooms::doors::{PassagePublication, PassageSounds, PassageWork};
use session::modes::WorkStart;

#[derive(PartialEq, Eq)]
struct FlybyCut {
    expected: Vec<Observation>,
    actual: Vec<Observation>,
}

impl Run<'_> {
    pub(crate) fn flyby_scope(
        &mut self,
        rows: &mut Rows<'_>,
        SeededCuts {
            seed: previous,
            cuts,
        }: SeededCuts,
        mut record: impl FnMut(u64, Vec<Observation>, &[Observation]) -> Result<(), Outcome>,
    ) -> Result<(), Outcome> {
        let &first = cuts.start();
        let start = previous.index;
        let ready = first
            .checked_sub(1)
            .filter(|&cut| cut >= start)
            .ok_or_else(|| data_failure(Some(start), "flyby origin"))?;
        let prepared = self.prepare_flyby_origin(rows, previous, ready)?;
        let mut held = self.flyby_held(&prepared)?;
        let controller = super::Controller::seeded(&prepared.wram)?;
        rows.replay(
            Playback::new(prepared, controller, cuts),
            (),
            |(), turn, _| {
                let restored = self.restore_room(turn.cut)?;
                let compared = self.flyby_scoped_turn(turn)?;
                self.compare_flyby_checkpoint(restored, turn, &compared)?;
                let FlybyCut { expected, actual } = compared;
                record(turn.cut, expected, &held)?;
                held = actual;
                hold_flyby_outputs(self.view()?.state, &mut held)?;
                Ok(())
            },
        )
    }

    fn flyby_held(&self, prepared: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
        let view = self.view()?;
        let mut held = ridley::flyby::origin(view.state, &view.video.video, prepared)?;
        held.extend(ceres_doors::actual(
            &self.view()?.state.station,
            &self.played.content().door_program,
        )?);
        held.extend(ridley::actual(
            &self.view()?.state.station,
            &self.played.content().ridley,
        )?);
        held.extend(frame::actual(self.view()?.clock));
        hold_flyby_outputs(self.view()?.state, &mut held)?;
        Ok(held)
    }

    fn flyby_expected(
        &self,
        previous: &FrameRecord,
        current: &FrameRecord,
    ) -> Result<Vec<Observation>, Outcome> {
        let mut expected = ridley::expected(&current.wram, &self.played.content().ridley)?;
        expected.extend(ceres_doors::expected(&current.wram)?);
        expected.extend(quake::expected(
            previous,
            current,
            quake::FrontLayer::Flyby,
        )?);
        expected.extend(frame::expected(&current.wram)?);
        Ok(expected)
    }

    fn flyby_actual(
        &self,
        live: &super::Room<'_>,
        quake: effects::quake::Effects,
    ) -> Result<Vec<Observation>, Outcome> {
        let mut actual = ridley::actual(&live.state.station, &self.played.content().ridley)?;
        actual.extend(ceres_doors::actual(
            &live.state.station,
            &self.played.content().door_program,
        )?);
        actual.extend(quake::actual(live.state, Some(quake))?);
        actual.extend(frame::actual(live.clock));
        Ok(actual)
    }

    fn compare_flyby_checkpoint(
        &self,
        mut restored: Self,
        turn: Turn<'_>,
        direct: &FlybyCut,
    ) -> Result<(), Outcome> {
        let replayed = restored
            .flyby_scoped_turn(turn)
            .map_err(|_| Outcome::CheckpointFailure { cut: turn.cut })?;
        if &replayed != direct || !Turn::is_same_room(&restored, self) {
            Err(Outcome::CheckpointFailure { cut: turn.cut })
        } else {
            Ok(())
        }
    }

    fn prepare_flyby_origin(
        &mut self,
        rows: &mut Rows<'_>,
        previous: FrameRecord,
        ready: u64,
    ) -> Result<FrameRecord, Outcome> {
        if previous.index >= ready {
            Ok(previous)
        } else {
            self.play_to_origin(rows, previous, ready)
        }
    }

    fn play_to_origin(
        &mut self,
        rows: &mut Rows<'_>,
        previous: FrameRecord,
        ready: u64,
    ) -> Result<FrameRecord, Outcome> {
        let start = previous.index;
        let controller = seed_controller(&previous)?;
        let ReplayStop { held, stop } = self.through(
            rows,
            Playback::new(previous, controller, start.saturating_add(1)..=ready),
        )?;
        match stop {
            Stop::End => origin_record(rows, held, start, ready),
            Stop::At(outcome) => Err(outcome),
        }
    }

    fn flyby_scoped_turn(
        &mut self,
        Turn {
            previous,
            current,
            cut,
            ..
        }: Turn<'_>,
    ) -> Result<FlybyCut, Outcome> {
        if !finished(previous) || !finished(current) {
            Err(data_failure(Some(cut), "complete flyby turn"))
        } else {
            Ok(())
        }?;
        let passing = flyby_passing();
        let output = self
            .production
            .advance(SceneFrame::RidleyFlyby(&passing).into())
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played flyby frame {}", crate::replay::failure_text(&fault)),
            })?;
        let Some(SceneOutputs::RidleyFlyby(effects)) = output.scene else {
            return Err(Outcome::CheckpointFailure { cut });
        };
        let live = super::room(&self.production)?;
        let ObservationLanes {
            mut expected,
            mut actual,
        } = ridley::flyby::observations(
            (previous, current),
            (live.state, &live.video.video, Some(effects.picture)),
        )?;
        expected.extend(self.flyby_expected(previous, current)?);
        actual.extend(self.flyby_actual(&live, effects.quake)?);
        compare(&expected, &actual).map_err(|fault| comparison_failure(cut, fault))?;
        Ok(FlybyCut { expected, actual })
    }
}

const fn flyby_passing() -> played::passage::Passing {
    played::passage::Passing {
        timing: played::passage::Timing {
            work_begun: WorkStart::Began,
            work_done: PassageWork::Ready,
            publishes: PassagePublication::Publishes,
            shaft_slide_latch: PassagePublication::Publishes,
        },
        admitted: played::passage::Admitted {
            blocks: tilemap::Run::Runs,
            contents: rooms::doors::ContentsProgress::BeforeSet,
            enemy_tiles: played::passage::EnemyTileTransfer::Waiting,
            shaft_background: played::ShaftBackground::Pending,
            audio: played::passage::PassageAudio {
                service: played::passage::RoomSoundService::All(sound::EffectService::Withheld),
                sounds_sent: PassageSounds::Sent,
                music: crate::replay::music_request::READY_IN_SILENCE,
            },
            start: played::arrival::Readiness::NotYet,
        },
    }
}

fn origin_record(
    rows: &mut Rows<'_>,
    held: u64,
    start: u64,
    ready: u64,
) -> Result<FrameRecord, Outcome> {
    if held == ready.saturating_sub(start) {
        rows.record(ready)
    } else {
        Err(data_failure(Some(start), "stopped flyby origin"))
    }
}

fn is_held_output(field: &Observation) -> bool {
    matches!(
        field.field.as_str(),
        "ridley.flyby.sound" | "ridley.flyby.push"
    ) || field.field.starts_with("quake.")
}

fn hold_flyby_outputs(room: &played::State, fields: &mut Vec<Observation>) -> Result<(), Outcome> {
    fields.retain(|field| !is_held_output(field));
    fields.extend([
        ridley::flyby::SoundOffer::Quiet.observation()?,
        ridley::flyby::PushOffer::Unchanged.observation()?,
    ]);
    fields.extend(quake::actual(room, None)?);
    Ok(())
}

#[cfg(test)]
mod tests;
