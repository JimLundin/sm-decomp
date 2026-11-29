//! Ordinary Ceres through the stopped backdrop, then its flyby and room consumers.

use super::{
    Run, Stop, ceres_doors, compare, comparison_failure, finished, frame, played, quake, ridley,
    rows::Rows, seed_controller,
};
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use oracle_record::FrameRecord;

impl Run<'_> {
    pub(super) fn flyby_scope(
        &mut self,
        rows: &mut Rows<'_>,
        mut previous: FrameRecord,
        first: u64,
        end: u64,
        mut record: impl FnMut(u64, Vec<Observation>, &[Observation]) -> Result<(), Outcome>,
    ) -> Result<(), Outcome> {
        let start = previous.index;
        let ready = first
            .checked_sub(1)
            .filter(|&cut| cut >= start)
            .ok_or_else(|| data_failure(Some(start), "flyby origin"))?;
        if start < ready {
            let controller = seed_controller(&previous)?;
            let (held, stop) =
                self.through(rows, previous, controller, start.saturating_add(1)..=ready)?;
            match stop {
                Stop::End if held == ready.saturating_sub(start) => {}
                Stop::At(outcome) => return Err(outcome),
                Stop::End => return Err(data_failure(Some(start), "stopped flyby origin")),
            }
            previous = rows.record(ready)?;
        }
        let mut held = self.drawing.origin(&self.state)?;
        held.extend(ceres_doors::actual(&self.state.station));
        held.extend(ridley::actual(&self.state.station));
        held.extend(frame::actual(self.state.frame));
        hold_flyby_outputs(&self.state, &mut held);
        let controller = super::Controller::seeded(&previous.wram)?;
        rows.replay(previous, controller, first..=end, (), |(), turn, _| {
            if !finished(turn.previous) || !finished(turn.current) {
                return Err(data_failure(Some(turn.cut), "complete flyby turn"));
            }
            let (expected, actual) =
                self.flyby_scoped_turn(turn.previous, turn.current, turn.cut)?;
            record(turn.cut, expected, &held)?;
            held = actual;
            hold_flyby_outputs(&self.state, &mut held);
            Ok(())
        })
    }

    fn flyby_scoped_turn(
        &mut self,
        previous: &FrameRecord,
        current: &FrameRecord,
        cut: u64,
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let passing = played::passage::Passing {
            work_begun: true,
            work_done: true,
            publishes: true,
            actor_fetch: super::platform::actor_fetch(current),
            enemy_tiles: played::passage::EnemyTileTransfer::Waiting,
            shaft_background: played::room_tiles::ShaftBackground::Pending,
            shaft_raster: played::passage::ShaftRaster::Pending,
            room_hdma: played::passage::RoomHdma::Hold,
            audio: played::passage::PassageAudio {
                shaft_reply: None,
                sounds_sent: true,
                music_ready: true,
            },
            random: None,
            start: played::arrival::Readiness::NotYet,
        };
        let effects = self
            .state
            .step_flyby(&passing, &self.played, &self.rules)
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played flyby frame {fault:?}"),
            })?;
        let mut expected = ridley::flyby::expected(previous, current)?;
        expected.extend(ridley::expected(&current.wram)?);
        expected.extend(ceres_doors::expected(&current.wram)?);
        expected.extend(quake::expected(previous, current, true)?);
        expected.extend(frame::expected(&current.wram)?);

        let mut actual = self.drawing.actual(&self.state, effects.picture)?;
        actual.extend(ridley::actual(&self.state.station));
        actual.extend(ceres_doors::actual(&self.state.station));
        actual.extend(quake::actual(&self.state, Some(effects.quake)));
        actual.extend(frame::actual(self.state.frame));
        compare(&expected, &actual).map_err(|fault| comparison_failure(cut, fault))?;
        Ok((expected, actual))
    }
}

// The displayed picture and registers stay on the bus. A turn which did not run
// emits no sound, push or quake update.
fn hold_flyby_outputs(room: &played::State, fields: &mut Vec<Observation>) {
    fields.retain(|field| {
        !matches!(
            field.field.as_str(),
            "ridley.flyby.sound" | "ridley.flyby.push"
        ) && !field.field.starts_with("quake.")
    });
    fields.extend([
        Observation::quantity("ridley.flyby.sound", 0),
        Observation::quantity("ridley.flyby.push", 0),
    ]);
    fields.extend(quake::actual(room, None));
}

#[cfg(test)]
mod tests;
