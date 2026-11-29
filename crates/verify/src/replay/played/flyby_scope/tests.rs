use super::*;
use crate::replay::{appearance, connected, movement};
use types::ceres_getaway::GetawayState;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flyby_restores_both_native_paths_through_the_warning_handoff() {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let content = connected::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        let mut rows = super::super::open_rows(&sources, &lock, row).unwrap();
        let seed = rows.record(1156).unwrap();
        let mut run = Run::admit(&seed, &content, &sources.rom).unwrap();
        let mut previous_tile = None;
        let mut previous_turn = None;
        let mut turns_changed = 0;
        run.flyby_scope(&mut rows, seed, 1158, 1270, |_, fields, held| {
            let find = |name| {
                fields
                    .iter()
                    .find(|item| item.field == name)
                    .unwrap()
                    .clone()
            };
            if let (Some(tile), Some(turn)) = (&previous_tile, &previous_turn) {
                assert!(held.contains(tile));
                assert!(held.contains(turn));
                turns_changed += usize::from(*turn != find("ridley.flyby.turn"));
            }
            assert!(held.contains(&Observation::quantity("ridley.flyby.sound", 0)));
            assert!(held.contains(&Observation::quantity("ridley.flyby.push", 0)));
            previous_tile = Some(find("ridley.flyby.tiles.0"));
            previous_turn = Some(find("ridley.flyby.turn"));
            Ok(())
        })
        .unwrap();
        assert!(turns_changed > 0);
        let settled = run.state.clone();
        let settled_drawing = run.drawing.retained().unwrap();
        assert_eq!(
            settled.station.ridley.unwrap().phase,
            boss_ceres_ridley::RidleyPhase::Getaway(GetawayState::WarningReady)
        );
        for cut in [1157, 1170, 1261, 1262, 1269, 1270] {
            let record = rows.record(cut).unwrap();
            let seed = rows.record(1156).unwrap();
            let mut resumed = Run::admit(&seed, &content, &sources.rom).unwrap();
            resumed
                .flyby_scope(&mut rows, seed, 1158, cut, |_, _, _| Ok(()))
                .unwrap();
            resumed.restore_flyby(&record).unwrap();
            resumed
                .flyby_scope(&mut rows, record, cut + 1, 1270, |_, _, _| Ok(()))
                .unwrap();
            assert!(
                resumed.state == settled,
                "{row} restored flyby state at {cut}"
            );
            assert!(
                resumed.drawing.retained().unwrap() == settled_drawing,
                "{row} restored flyby drawing at {cut}"
            );
        }

        // Carry Samus and the rest of the room in ordinary play before crossing
        // the handoff. The scoped flyby deliberately holds Samus in place.
        let seed = rows.record(1156).unwrap();
        let mut live = Run::admit(&seed, &content, &sources.rom).unwrap();
        let controller = seed_controller(&seed).unwrap();
        assert_eq!(
            live.through(&mut rows, seed, controller, 1157..=1270)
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
                    .through(&mut rows, passed.clone(), controller, 1271..=1271)
                    .unwrap(),
                (1, Stop::End),
                "{row} first warning turn"
            );
        }
        assert!(restored.state == live.state, "{row} restored warning state");
        assert!(
            restored.warning_picture == live.warning_picture,
            "{row} restored warning picture"
        );
    }
}

impl Run<'_> {
    fn restore_flyby(&mut self, record: &FrameRecord) -> Result<(), Outcome> {
        use super::super::station;
        let wram = &record.wram;
        self.state.station =
            station::seed(wram, ceres_doors::seed(wram)?, self.state.station.stage)?;
        self.state.frame = frame::seed(wram)?;
        self.state.quake = canonical::model::Model(quake::seed(wram)?);
        self.drawing = ridley::flyby::Drawing::new(self.drawing.art.clone(), record);
        Ok(())
    }
}
