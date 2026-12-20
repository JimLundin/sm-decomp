use crate::replay::played::rows::Playback;

use super::*;
use crate::replay::{appearance, movement, ordinary};
use actors::bosses::ridley::getaway::progress::GetawayState;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flyby_restores_both_native_paths_through_the_warning_handoff() {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        let mut rows = super::super::open_rows(&sources, &lock, row).unwrap();
        let seed = rows.record(1156).unwrap();
        let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
        let mut history = HeldFlyby::default();
        run.flyby_scope(
            &mut rows,
            super::SeededCuts {
                seed,
                cuts: 1158..=1270,
            },
            |_, fields, held| {
                history.check(&fields, held);
                Ok(())
            },
        )
        .unwrap();
        assert!(history.turns_changed > 0);
        let settled = run.view().unwrap().state.clone();
        let settled_drawing = run.drawing.retained().unwrap();
        assert_eq!(
            settled.station.actors.last_ridley().unwrap().phase,
            actors::bosses::ridley::phase::RidleyPhase::Getaway(GetawayState::WarningReady)
        );
        for cut in [1157, 1170, 1261, 1262, 1269, 1270] {
            let record = rows.record(cut).unwrap();
            let seed = rows.record(1156).unwrap();
            let mut resumed = Run::from_record(&seed, &content, &witnesses).unwrap();
            resumed
                .flyby_scope(
                    &mut rows,
                    super::SeededCuts {
                        seed,
                        cuts: 1158..=cut,
                    },
                    |_, _, _| Ok(()),
                )
                .unwrap();
            resumed.restore_flyby(&record).unwrap();
            resumed
                .flyby_scope(
                    &mut rows,
                    super::SeededCuts {
                        seed: record,
                        cuts: cut + 1..=1270,
                    },
                    |_, _, _| Ok(()),
                )
                .unwrap();
            assert!(
                *resumed.view().unwrap().state == settled,
                "{row} restored flyby state at {cut}"
            );
            assert!(
                resumed.drawing.retained().unwrap() == settled_drawing,
                "{row} restored flyby drawing at {cut}"
            );
        }

        let seed = rows.record(1156).unwrap();
        let mut live = Run::from_record(&seed, &content, &witnesses).unwrap();
        let controller = seed_controller(&seed).unwrap();
        assert_eq!(
            live.through(&mut rows, Playback::new(seed, controller, 1157..=1270))
                .unwrap(),
            (114, Stop::End),
            "{row} live flyby"
        );
        let passed = rows.record(1270).unwrap();
        let mut restored = live.clone();
        restored.restore_flyby(&passed).unwrap();
        let controller = seed_controller(&passed).unwrap();
        for candidate in [&mut live, &mut restored] {
            assert_eq!(
                candidate
                    .through(
                        &mut rows,
                        Playback::new(passed.clone(), controller, 1271..=1271)
                    )
                    .unwrap(),
                (1, Stop::End),
                "{row} first warning turn"
            );
        }
        assert!(
            restored.view().unwrap().state == live.view().unwrap().state,
            "{row} restored warning state"
        );
        assert!(
            restored.warning_picture == live.warning_picture,
            "{row} restored warning picture"
        );
    }
}

#[derive(Default)]
struct HeldFlyby {
    previous: Option<(Observation, Observation)>,
    turns_changed: usize,
}

impl HeldFlyby {
    fn check(&mut self, fields: &[Observation], held: &[Observation]) {
        let find = |name| {
            fields
                .iter()
                .find(|item| item.field == name)
                .unwrap()
                .clone()
        };
        let turn = find("ridley.flyby.turn");
        if let Some((previous_tile, previous_turn)) = &self.previous {
            assert!(held.contains(previous_tile));
            assert!(held.contains(previous_turn));
            self.turns_changed = self
                .turns_changed
                .saturating_add(usize::from(*previous_turn != turn));
        }
        assert!(held.contains(&Observation::quantity("ridley.flyby.sound", 0)));
        assert!(held.contains(&Observation::quantity("ridley.flyby.push", 0)));
        self.previous = Some((find("ridley.flyby.tiles.0"), turn));
    }
}

impl Run<'_> {
    fn restore_flyby(&mut self, record: &FrameRecord) -> Result<(), Outcome> {
        use super::super::station;
        let wram = &record.wram;
        let station = station::seed(
            wram,
            ceres_doors::seed(wram, &self.played.door_program)?,
            self.view()?.state.station.stage,
            &self.played,
        )?;
        let time = frame::seed(wram)?;
        let shake = quake::seed(wram)?;
        self.edit_room(|(state, _, _, clock, _)| {
            state.station = station;
            *clock = time;
            state.quake = shake;
        });
        self.drawing = ridley::flyby::Drawing::new(self.drawing.art.clone(), record);
        Ok(())
    }
}
