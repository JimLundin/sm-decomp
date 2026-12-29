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
    let content = std::rc::Rc::new(ordinary::Content::load(&sources.rom).unwrap());
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    for row in ["chain-any-0006-E0B5", "samus-ceres-push"] {
        let mut rows = super::super::open_rows(&sources, &lock, row).unwrap();
        let run = flown_flyby(&mut rows, &content, &witnesses);
        let settled = Settled::of(&run);
        assert_eq!(
            settled.state.station.actors.last_ridley().unwrap().phase,
            actors::bosses::ridley::phase::RidleyPhase::Getaway(GetawayState::WarningReady)
        );
        for cut in [1157, 1170, 1261, 1262, 1269, 1270] {
            let resumed = resumed_at(&mut rows, &content, &witnesses, cut);
            assert_eq!(
                *resumed.view().unwrap().state,
                settled.state,
                "{row} restored flyby state at {cut}"
            );
            assert_eq!(
                ridley::flyby::published(&resumed.view().unwrap().video.video).unwrap(),
                settled.drawing,
                "{row} restored flyby drawing at {cut}"
            );
        }
        check_warning_handoff(&mut rows, &run, row);
    }
}

fn flown_flyby(
    rows: &mut super::Rows,
    content: &std::rc::Rc<ordinary::Content>,
    witnesses: &crate::replay::played::witnesses::Witnesses,
) -> Run {
    let seed = rows.record(1156).unwrap();
    let mut run = Run::from_record(&seed, content, witnesses).unwrap();
    let mut history = HeldFlyby::default();
    run.flyby_scope(
        rows,
        super::SeededCuts {
            seed,
            cuts: 1158..=1270,
        },
        |_, fields, held| history.check(&fields, &held),
    )
    .unwrap();
    assert_ne!(history.turns_changed, 0);
    run
}

fn resumed_at(
    rows: &mut super::Rows,
    content: &std::rc::Rc<ordinary::Content>,
    witnesses: &crate::replay::played::witnesses::Witnesses,
    cut: u64,
) -> Run {
    let record = rows.record(cut).unwrap();
    let origin = rows.record(1156).unwrap();
    Run::from_record(&origin, content, witnesses)
        .unwrap()
        .resumed_flyby(
            rows,
            super::SeededCuts {
                seed: origin,
                cuts: 1158..=cut,
            },
            record,
        )
}

struct Settled {
    state: game::production::played::State,
    drawing: ridley::flyby::FlybyDrawing,
}

impl Settled {
    fn of(run: &Run) -> Self {
        let room = run.view().unwrap();
        Self {
            state: room.state.clone(),
            drawing: ridley::flyby::published(&room.video.video).unwrap(),
        }
    }
}

impl Run {
    fn resumed_flyby(
        mut self,
        rows: &mut super::Rows,
        prefix: super::SeededCuts,
        record: oracle_record::FrameRecord,
    ) -> Self {
        let &cut = prefix.cuts.end();
        self.flyby_scope(rows, prefix, |_, _, _| Ok(())).unwrap();
        let mut resumed = self.restore_room(cut).unwrap();
        resumed
            .flyby_scope(
                rows,
                super::SeededCuts {
                    seed: record,
                    cuts: cut.strict_add(1)..=1270,
                },
                |_, _, _| Ok(()),
            )
            .unwrap();
        resumed
    }
}

fn check_warning_handoff(rows: &mut super::Rows, settled: &Run, row: &str) {
    let checkpoint = rows.record(1156).unwrap();
    let mut live = Run::from_record(&checkpoint, &settled.content, &settled.witnesses).unwrap();
    let controller = seed_controller(&checkpoint).unwrap();
    assert_eq!(
        live.through(rows, Playback::new(checkpoint, controller, 1157..=1270))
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
                    rows,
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
    let content = std::rc::Rc::new(ordinary::Content::load(&sources.rom).unwrap());
    let witnesses = crate::replay::played::witnesses::indexed().unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, "samus-ceres-push").unwrap();
    let seed = rows.record(1156).unwrap();
    let mut run = Run::from_record(&seed, &content, &witnesses).unwrap();
    let expected_origin = run.prepare_flyby_origin(&mut rows, seed, 1157).unwrap();
    let baseline = Baseline {
        patches: cartridge_patches(content.rom.lorom()),
        initial: expected_origin.vram.clone(),
    };
    let unseen = ShownLooks { baby: 0, wings: 0 };
    let shown = rows
        .replay(Playback::new(
            expected_origin.clone(),
            seed_controller(&expected_origin).unwrap(),
            1158..=1270,
        ))
        .try_fold(unseen, |shown, cut| {
            shown.after(&mut run, cut?.turn(), &baseline)
        })
        .unwrap();
    assert_eq!(
        shown,
        ShownLooks {
            baby: 0b111,
            wings: 0b11
        }
    );
}

struct Baseline {
    patches: Patches,
    initial: Vec<u16>,
}

#[derive(Debug, PartialEq, Eq)]
struct ShownLooks {
    baby: u8,
    wings: u8,
}

impl ShownLooks {
    fn after(
        self,
        run: &mut Run,
        turn: super::Turn<'_>,
        baseline: &Baseline,
    ) -> Result<Self, Outcome> {
        let _ = run.flyby_scoped_turn(turn)?;
        if turn.cut == 1270 {
            Ok(self)
        } else {
            self.compared(run, turn, baseline)
        }
    }

    fn compared(
        self,
        run: &Run,
        turn: super::Turn<'_>,
        baseline: &Baseline,
    ) -> Result<Self, Outcome> {
        let finished = frame::seed(&turn.previous.wram)?.finished_frames;
        let baby_look = [0, 1, 2, 1]
            .get(native_beat(&turn, 0x802c))
            .copied()
            .unwrap();
        let wing_look = native_beat(&turn, 0x802e);
        let live = run.view()?.video.video.memory.vram.as_slice();
        let check = |patches: &[TilePatch]| {
            compare_patches(patches, live, &baseline.initial, turn.cut);
        };
        let baby = if finished.is_multiple_of(4) {
            check(baseline.patches.baby.get(baby_look).unwrap());
            self.baby | 1 << baby_look
        } else {
            self.baby
        };
        let wings = if finished.is_multiple_of(8) {
            check(baseline.patches.wings.get(wing_look).unwrap());
            self.wings | 1 << wing_look
        } else {
            self.wings
        };
        Ok(Self { baby, wings })
    }
}

fn native_beat(turn: &super::Turn<'_>, address: usize) -> usize {
    let bytes = turn
        .current
        .wram
        .get(address..)
        .and_then(|tail| tail.first_chunk::<2>())
        .copied()
        .unwrap();
    usize::from(u16::from_le_bytes(bytes))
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

fn patch_lane(word: u16, tile: u8) -> String {
    let [low, _] = word.to_le_bytes();
    if low == tile {
        "retained high byte"
    } else {
        "tile byte"
    }
    .to_owned()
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
            .map(|look| look_patches(rom, RomAddress::new(0xa6, table), look, patches))
            .collect()
    };
    Patches {
        baby: looks(0xacda, 3, 2),
        wings: looks(0xad45, 2, 6),
    }
}

fn look_patches(
    rom: import::rom::Lorom<'_>,
    table: import::rom::RomAddress,
    look: u16,
    patches: u16,
) -> Vec<TilePatch> {
    let pointer =
        import::rom::RomAddress::new(table.bank, table.offset.wrapping_add(look.wrapping_mul(2)));
    let address = u16::from_le_bytes(rom.read(pointer, 2).unwrap().try_into().unwrap());
    (0..patches)
        .map(|patch| cartridge_patch(rom, address.wrapping_add(patch.wrapping_mul(9))))
        .collect()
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
