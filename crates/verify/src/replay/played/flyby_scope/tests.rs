use crate::replay::played::ReplayStop;
use crate::replay::played::rows::Playback;

use super::{Observation, Outcome, Run, frame, ridley, seed_controller};
use crate::replay::ordinary;
use actors::bosses::ridley::getaway::progress::GetawayState;

#[test]
#[ignore = "pinned record cache and player ROM"]
fn flyby_restores_both_native_paths_through_the_warning_handoff() {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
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
            |_, fields, held| history.check(&fields, held),
        )
        .unwrap();
        assert_ne!(history.turns_changed, 0);
        let settled_room = run.view().unwrap();
        let settled = settled_room.state.clone();
        let settled_drawing = ridley::flyby::published(&settled_room.video.video).unwrap();
        assert_eq!(
            settled.station.actors.last_ridley().unwrap().phase,
            actors::bosses::ridley::phase::RidleyPhase::Getaway(GetawayState::WarningReady)
        );
        for cut in [1157, 1170, 1261, 1262, 1269, 1270] {
            let record = rows.record(cut).unwrap();
            let origin = rows.record(1156).unwrap();
            let mut resumed = Run::from_record(&origin, &content, &witnesses).unwrap();
            resumed
                .flyby_scope(
                    &mut rows,
                    super::SeededCuts {
                        seed: origin,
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
            assert_eq!(
                *resumed.view().unwrap().state,
                settled,
                "{row} restored flyby state at {cut}"
            );
            assert_eq!(
                ridley::flyby::published(&resumed.view().unwrap().video.video).unwrap(),
                settled_drawing,
                "{row} restored flyby drawing at {cut}"
            );
        }

        let checkpoint = rows.record(1156).unwrap();
        let mut live = Run::from_record(&checkpoint, &content, &witnesses).unwrap();
        let controller = seed_controller(&checkpoint).unwrap();
        assert_eq!(
            live.through(
                &mut rows,
                Playback::new(checkpoint, controller, 1157..=1270)
            )
            .unwrap(),
            ReplayStop::expected_end(114),
            "{row} live flyby"
        );
        let passed = rows.record(1270).unwrap();
        let mut restored = live.restore_room(1270).unwrap();
        let resumed_controller = seed_controller(&passed).unwrap();
        for candidate in [&mut live, &mut restored] {
            assert_eq!(
                candidate
                    .through(
                        &mut rows,
                        Playback::new(passed.clone(), resumed_controller, 1271..=1271)
                    )
                    .unwrap(),
                ReplayStop::expected_end(1),
                "{row} first warning turn"
            );
        }
        assert_eq!(
            restored.view().unwrap().state,
            live.view().unwrap().state,
            "{row} restored warning state"
        );
        assert_eq!(
            restored.warning_picture, live.warning_picture,
            "{row} restored warning picture"
        );
    }
}

struct FlybyPicture {
    tile: Observation,
    turn: Observation,
}

#[derive(Default)]
struct HeldFlyby {
    previous: Option<FlybyPicture>,
    turns_changed: usize,
}

impl HeldFlyby {
    fn check(&mut self, fields: &[Observation], held: &[Observation]) -> Result<(), Outcome> {
        let find = |name| {
            fields
                .iter()
                .find(|item| item.field == name)
                .unwrap()
                .clone()
        };
        let turn = find("ridley.flyby.turn");
        if let Some(previous) = &self.previous {
            assert_ne!(held.iter().position(|field| field == &previous.tile), None);
            assert_ne!(held.iter().position(|field| field == &previous.turn), None);
            self.turns_changed = self
                .turns_changed
                .saturating_add(usize::from(previous.turn != turn));
        }
        let quiet = ridley::flyby::SoundOffer::Quiet.observation()?;
        assert_ne!(held.iter().position(|field| field == &quiet), None);
        let unchanged = ridley::flyby::PushOffer::Unchanged.observation()?;
        assert_ne!(held.iter().position(|field| field == &unchanged), None);
        self.previous = Some(FlybyPicture {
            tile: find("ridley.flyby.tiles.0"),
            turn,
        });
        Ok(())
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn all_flyby_looks_publish_the_cartridge_tiles_into_the_live_room() {
    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let content = ordinary::Content::load(&sources.rom).unwrap();
    let patches = cartridge_patches(content.rom.lorom());
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "samus-ceres-push").unwrap();
    let seed = rows.record(1156).unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let expected_origin = run.prepare_flyby_origin(&mut rows, seed, 1157).unwrap();
    let initial = &expected_origin.vram;
    let mut shown_baby = 0;
    let mut shown_wings = 0;
    rows.replay(
        Playback::new(
            expected_origin.clone(),
            seed_controller(&expected_origin).unwrap(),
            1158..=1270,
        ),
        (),
        |(), turn, _| {
            let _ = run.flyby_scoped_turn(turn)?;
            if turn.cut == 1270 {
                return Ok(());
            }
            let finished = frame::seed(&turn.previous.wram)?.finished_frames;
            let native_beat = |address: usize| {
                let bytes = turn
                    .current
                    .wram
                    .get(address..)
                    .and_then(|tail| tail.first_chunk::<2>())
                    .copied()
                    .unwrap();
                usize::from(u16::from_le_bytes(bytes))
            };
            let baby_look = [0, 1, 2, 1].get(native_beat(0x802c)).copied().unwrap();
            let wing_look = native_beat(0x802e);
            let live = run.view()?.video.video.memory.vram.as_slice();
            if finished.is_multiple_of(4) {
                shown_baby |= 1 << baby_look;
                compare_patches(
                    patches.baby.get(baby_look).unwrap(),
                    live,
                    initial,
                    turn.cut,
                );
            }
            if finished.is_multiple_of(8) {
                shown_wings |= 1 << wing_look;
                compare_patches(
                    patches.wings.get(wing_look).unwrap(),
                    live,
                    initial,
                    turn.cut,
                );
            }
            Ok(())
        },
    )
    .unwrap();
    assert_eq!([shown_baby, shown_wings], [0b111, 0b11]);
}

fn compare_patches(patches: &[TilePatch], live: &[u16], initial: &[u16], cut: u64) {
    for patch in patches {
        let start = patch.start;
        let span = start..start.checked_add(patch.tiles.len()).unwrap();
        let current_words = live
            .get(span.clone())
            .expect("live flyby patch outside VRAM");
        let initial_words = initial.get(span).expect("initial flyby patch outside VRAM");
        let words = current_words.iter().zip(initial_words).zip(&patch.tiles);
        let mismatch = words
            .enumerate()
            .find(|&(_, ((&word, &entry), &tile))| word != ((entry & 0xff00) | u16::from(tile)))
            .map(|(offset, ((&word, _), &tile))| {
                format!(
                    "flyby patch {} mismatch at word {}, cut {cut}",
                    patch_lane(word, tile),
                    start.strict_add(offset)
                )
            });
        assert_eq!(mismatch, None);
    }
}

fn patch_lane(word: u16, tile: u8) -> &'static str {
    let [low, _] = word.to_le_bytes();
    if low == tile {
        "retained high byte"
    } else {
        "tile byte"
    }
}

struct TilePatch {
    start: usize,
    tiles: Vec<u8>,
}

struct Patches {
    baby: Vec<Vec<TilePatch>>,
    wings: Vec<Vec<TilePatch>>,
}

fn cartridge_patches(rom: import::rom::Lorom<'_>) -> Patches {
    use import::rom::RomAddress;

    let looks = |table: u16, count: u16, patches: u16| {
        (0..count)
            .map(|look| {
                let pointer = RomAddress::new(0xa6, table.wrapping_add(look.wrapping_mul(2)));
                let address = u16::from_le_bytes(rom.read(pointer, 2).unwrap().try_into().unwrap());
                (0..patches)
                    .map(|patch| cartridge_patch(rom, address.wrapping_add(patch.wrapping_mul(9))))
                    .collect()
            })
            .collect()
    };
    Patches {
        baby: looks(0xacda, 3, 2),
        wings: looks(0xad45, 2, 6),
    }
}

fn cartridge_patch(rom: import::rom::Lorom<'_>, address: u16) -> TilePatch {
    use import::rom::RomAddress;
    let row = rom.read(RomAddress::new(0xa6, address), 9).unwrap();
    let [kind, low, high, bank, len_lo, len_hi, cell_lo, cell_hi, end]: [u8; 9] =
        row.try_into().unwrap();
    assert_eq!((kind, end), (0x80, 0));
    let source = RomAddress::new(bank, u16::from_le_bytes([low, high]));
    let bytes = usize::from(u16::from_le_bytes([len_lo, len_hi]));
    let cell = usize::from(u16::from_le_bytes([cell_lo, cell_hi]));
    TilePatch {
        start: cell,
        tiles: rom.read(source, bytes).unwrap().to_vec(),
    }
}
