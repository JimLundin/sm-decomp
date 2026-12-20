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
        let settled_drawing = ridley::flyby::published(&run.view().unwrap().video.video).unwrap();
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
            resumed = resumed.restore_room(cut).unwrap();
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
                ridley::flyby::published(&resumed.view().unwrap().video.video).unwrap()
                    == settled_drawing,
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
        let mut restored = live.restore_room(1270).unwrap();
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

#[test]
#[ignore = "pinned record cache and player ROM"]
fn all_flyby_looks_publish_the_cartridge_tiles_into_the_live_room() {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let content = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let (baby, wings) = cartridge_patches(content.movement.rom.lorom());
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "samus-ceres-push").unwrap();
    let seed = rows.record(1156).unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let expected_origin = run.prepare_flyby_origin(&mut rows, seed, 1157).unwrap();
    let initial = &expected_origin.vram;
    let mut shown_looks = [0; 2];
    rows.replay(
        Playback::new(
            expected_origin.clone(),
            seed_controller(&expected_origin).unwrap(),
            1158..=1270,
        ),
        (),
        |(), turn, _| {
            run.flyby_scoped_turn(turn)?;
            if turn.cut == 1270 {
                return Ok(());
            }
            let finished = frame::seed(&turn.previous.wram)?.finished_frames;
            let native_beat = |address: usize| {
                let bytes = turn.current.wram[address..address + 2].try_into().unwrap();
                usize::from(u16::from_le_bytes(bytes))
            };
            let looks = [[0, 1, 2, 1][native_beat(0x802c)], native_beat(0x802e)];
            let live = &run.view()?.video.video.memory.vram;
            for (((period, patches), look), seen) in [4, 8]
                .into_iter()
                .zip([&baby, &wings])
                .zip(looks)
                .zip(&mut shown_looks)
            {
                if finished.is_multiple_of(period) {
                    *seen |= 1 << look;
                    for &(start, tiles) in &patches[look] {
                        let span = start..start + tiles.len();
                        assert!(
                            live[span.clone()]
                                .iter()
                                .zip(&initial[span])
                                .zip(tiles)
                                .all(|((&word, &entry), &tile)| word
                                    == ((entry & 0xff00) | u16::from(tile))),
                            "cartridge tile patch and retained upper lane at cut {}",
                            turn.cut
                        );
                    }
                }
            }
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(shown_looks, [0b111, 0b11]);
}

type Patches<'a> = Vec<Vec<(usize, &'a [u8])>>;

fn cartridge_patches(rom: import::rom::Lorom<'_>) -> (Patches<'_>, Patches<'_>) {
    use import::rom::RomAddress;

    let looks = |table: u16, looks: u16, patches: u16| {
        let native_word = |offset| {
            u16::from_le_bytes(
                rom.read(RomAddress::new(0xa6, offset), 2)
                    .unwrap()
                    .try_into()
                    .unwrap(),
            )
        };
        (0..looks)
            .map(|look| {
                let address = native_word(table.wrapping_add(look.wrapping_mul(2)));
                (0..patches)
                    .map(|patch| {
                        let row = rom
                            .read(
                                RomAddress::new(0xa6, address.wrapping_add(patch.wrapping_mul(9))),
                                9,
                            )
                            .unwrap();
                        let [kind, low, high, bank, len_lo, len_hi, cell_lo, cell_hi, end]: [u8;
                            9] = row.try_into().unwrap();
                        assert_eq!((kind, end), (0x80, 0));
                        let source = RomAddress::new(bank, u16::from_le_bytes([low, high]));
                        let bytes = usize::from(u16::from_le_bytes([len_lo, len_hi]));
                        let cell = usize::from(u16::from_le_bytes([cell_lo, cell_hi]));
                        (cell, rom.read(source, bytes).unwrap())
                    })
                    .collect()
            })
            .collect()
    };
    (looks(0xacda, 3, 2), looks(0xad45, 2, 6))
}
