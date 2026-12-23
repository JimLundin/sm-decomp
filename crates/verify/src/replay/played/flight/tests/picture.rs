use crate::replay::departure::ReceivingCut;
use crate::replay::played;
use crate::replay::result::Outcome;
use game::production::{flight_admission, played::flight};
use oracle_record::{FrameRecord, PpuRegisters};

use super::super::{AdmittedFlight, Run, admit, seeded};

const VISIBLE_DRAWS: &str = "cinematic.sprites";

#[test]
#[ignore = "pinned record cache and player ROM"]
fn played_flight_compares_the_picture_on_its_publication_cut() {
    let sources = played::tests::sources();
    let lock = played::read_lock(&sources).unwrap();
    let mut rows = played::open_rows(&sources, &lock, "any-fly-to-ceres").unwrap();
    let witnesses = rows.witnesses().unwrap();
    let timing = witnesses.front_end().unwrap();
    let mut previous = rows.record(0).unwrap();
    let AdmittedFlight {
        mut run,
        mut controller,
    } = admit(
        seeded(&previous).unwrap(),
        &crate::replay::cartridge::load(&sources.rom).unwrap(),
        0,
    )
    .unwrap();
    for cut in 1..=803 {
        let current = rows.joined(cut, &previous).unwrap();
        let (row, local) = rows.place(cut).unwrap();
        let input = flight_admission::Cut {
            work: if played::finished(&previous) {
                Some(flight::WorkStart)
            } else {
                None
            },
            end: played::screens::frame_end(&current, controller),
            load: timing.load(&row, local),
        };
        let observed = ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let trial = |edit: &dyn Fn(&mut FrameRecord)| try_edit(&run, input, observed, edit);
        match cut {
            32 | 41 | 802 | 803 => assert_eq!(trial(&change_dark_registers), Ok(())),
            84 => check_reveal(&trial),
            116 => check_draws(&trial, &current),
            117 => rejects(
                trial(&|record| record.oam = previous.oam.clone()),
                cut,
                VISIBLE_DRAWS,
            ),
            468 => check_station(&trial),
            _ => {}
        }
        let _ = run.step(input, observed, Some(cut - 1)).unwrap();
        controller = controller.read(&current);
        previous = current;
    }
}

fn try_edit(
    live: &Run,
    input: flight_admission::Cut,
    observed: ReceivingCut<'_>,
    edit: &dyn Fn(&mut FrameRecord),
) -> Result<(), Outcome> {
    let prior = observed.cut.strict_sub(1);
    let mut run = Run {
        production: played::restored_production(&live.production, prior)?,
        arrival: live.arrival.clone(),
        outgoing: None,
        report: live.report.clone(),
        label_steps: live.label_steps,
    };
    let mut current = observed.current.clone();
    edit(&mut current);
    let _ = run.step(
        input,
        ReceivingCut {
            current: &current,
            ..observed
        },
        Some(prior),
    )?;
    Ok(())
}

fn rejects(result: Result<(), Outcome>, cut: u64, field: &str) {
    let outcome = result.unwrap_err();
    assert_eq!(
        outcome,
        Outcome::Difference {
            cut,
            field: field.into()
        }
    );
}

fn change_dark_registers(record: &mut FrameRecord) {
    let previous = record.ppu;
    let [_, sub, main_window, sub_window] = previous.screens;
    record.ppu = PpuRegisters {
        inidisp: record.ppu.inidisp ^ 0x0f,
        bgmode: record.ppu.bgmode ^ 3,
        screens: [0, sub, main_window, sub_window],
        m7: [0; 6],
        m7sel: record.ppu.m7sel ^ 0xc3,
        ..previous
    };
    record.oam = Box::default();
}

type Trial<'a> = dyn Fn(&dyn Fn(&mut FrameRecord)) -> Result<(), Outcome> + 'a;

fn check_reveal(trial: &Trial<'_>) {
    assert_eq!(trial(&|record| record.ppu.m7sel ^= 0x20), Ok(()));
    rejects(
        trial(&|record| record.ppu.m7[0] ^= 1),
        84,
        "cinematic.plane.transform",
    );
    rejects(
        trial(&|record| record.ppu.m7[1] ^= 1),
        84,
        "cinematic.plane.transform",
    );
    rejects(
        trial(&|record| record.ppu.m7[4] ^= 1),
        84,
        "cinematic.plane.transform",
    );
    for select in [0x80, 0x01] {
        rejects(
            trial(&|record| record.ppu.m7sel ^= select),
            84,
            "cinematic.plane.orientation-and-edges",
        );
    }
    rejects(
        trial(&|record| record.ppu.inidisp ^= 0x80),
        84,
        "cinematic.plane.light",
    );
    rejects(
        trial(&|record| record.ppu.screens[0] ^= 0x10),
        84,
        "cinematic.plane.main",
    );
    assert!(matches!(
        trial(&|record| record.oam = Box::default()),
        Err(Outcome::DataFailure { cut: Some(84), .. })
    ));
}

fn check_draws(trial: &Trial<'_>, current: &FrameRecord) {
    let oam = crate::replay::landing_site::oam(current).unwrap();
    let bits = |index: usize| (oam.high[index / 4] >> (index % 4).strict_mul(2)) & 3;
    let hidden = oam
        .low
        .iter()
        .enumerate()
        .position(|(index, piece)| bits(index) & 1 != 0 && piece.x < 128)
        .unwrap();
    let offset = |lane: usize, byte| lane.strict_mul(4).strict_add(byte);
    assert_eq!(
        trial(&|record| record.oam[offset(hidden, 3)] ^= 0x40),
        Ok(())
    );

    let shown = oam
        .low
        .iter()
        .enumerate()
        .filter(|&(index, piece)| bits(index) & 1 == 0 && piece.y < 224);
    let (first, second) = shown
        .clone()
        .find_map(|(first, piece)| {
            let size = if bits(first) == 0 { 8 } else { 16 };
            shown
                .clone()
                .find(|&(second, other)| {
                    second > first
                        && bits(first) == bits(second)
                        && other.tile != piece.tile
                        && piece.x.abs_diff(other.x) < size
                        && piece.y.abs_diff(other.y) < size
                })
                .map(|(second, _)| (first, second))
        })
        .unwrap();
    rejects(
        trial(&|record| record.oam[offset(first, 2)] ^= 1),
        116,
        VISIBLE_DRAWS,
    );
    rejects(
        trial(&|record| {
            for byte in 0..4 {
                record.oam.swap(offset(first, byte), offset(second, byte));
            }
        }),
        116,
        VISIBLE_DRAWS,
    );
}

fn check_station(trial: &Trial<'_>) {
    assert_eq!(
        trial(&|record| {
            let previous = record.ppu;
            let [bg1, bg2, bg3, _] = previous.bg_scroll;
            record.ppu = PpuRegisters {
                m7: [0; 6],
                m7sel: record.ppu.m7sel ^ 0xc3,
                bg_scroll: [bg1, bg2, bg3, [123, 123]],
                ..previous
            };
        }),
        Ok(())
    );
    rejects(
        trial(&|record| record.ppu.bg_scroll[0][0] ^= 1),
        468,
        "cinematic.plane.scroll-x",
    );
}
