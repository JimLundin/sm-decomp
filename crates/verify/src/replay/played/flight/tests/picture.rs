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
        let crate::replay::played::rows::RowLocation {
            row,
            local_cut: local,
        } = rows.place(cut).unwrap();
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
        check_picture(&run, input, observed);
        let _ = run.step(input, observed, Some(cut - 1)).unwrap();
        controller = controller.read(&current);
        previous = current;
    }
}

fn check_picture(live: &Run, input: flight_admission::Cut, observed: ReceivingCut<'_>) {
    if observed.cut == 116 {
        check_draws(live, input, observed);
    }
    for PictureControl { edit, expected } in picture_controls(observed.cut) {
        let actual = try_edit(live, input, observed, edit);
        expected.check(actual, observed.cut, edit);
    }
}

fn try_edit(
    live: &Run,
    input: flight_admission::Cut,
    observed: ReceivingCut<'_>,
    edit: &PictureEdit,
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
    edit.apply(&mut current, observed.previous);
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

fn rejects(result: Result<(), Outcome>, cut: u64, field: &str, edit: &PictureEdit) {
    match result {
        Ok(()) => panic!("cut {cut} {edit:?} expected a difference in {field}"),
        Err(outcome) => assert_eq!(
            outcome,
            Outcome::Difference {
                cut,
                field: field.into()
            },
            "cut {cut} {edit:?}"
        ),
    }
}

#[derive(Debug)]
enum PictureEdit {
    DarkRegisters,
    M7Select(u8),
    Coefficient(AffineCoefficient),
    ScreenLight,
    MainScreen,
    RemoveOam,
    HiddenAttributes(usize),
    VisibleTile(usize),
    SwapOverlap(OverlappingDraws),
    PreviousOam,
    StationAffine,
    StationScroll,
}

#[derive(Debug)]
enum AffineCoefficient {
    A,
    B,
    CentreX,
}

impl AffineCoefficient {
    fn flipped(
        &self,
        [scale_x, shear_x, shear_y, scale_y, centre_x, centre_y]: [i16; 6],
    ) -> [i16; 6] {
        match self {
            Self::A => [scale_x ^ 1, shear_x, shear_y, scale_y, centre_x, centre_y],
            Self::B => [scale_x, shear_x ^ 1, shear_y, scale_y, centre_x, centre_y],
            Self::CentreX => [scale_x, shear_x, shear_y, scale_y, centre_x ^ 1, centre_y],
        }
    }
}

impl PictureEdit {
    fn apply(&self, record: &mut FrameRecord, previous: &FrameRecord) {
        match self {
            Self::DarkRegisters => change_dark_registers(record),
            Self::M7Select(mask) => record.ppu.m7sel ^= mask,
            Self::Coefficient(coefficient) => record.ppu.m7 = coefficient.flipped(record.ppu.m7),
            Self::ScreenLight => record.ppu.inidisp ^= 0x80,
            Self::MainScreen => {
                let [main, sub, main_window, sub_window] = record.ppu.screens;
                record.ppu.screens = [main ^ 0x10, sub, main_window, sub_window];
            }
            Self::RemoveOam => record.oam = Box::default(),
            Self::HiddenAttributes(hidden) => record.oam[oam_byte(*hidden, 3)] ^= 0x40,
            Self::VisibleTile(front) => record.oam[oam_byte(*front, 2)] ^= 1,
            Self::SwapOverlap(overlap) => overlap.swap(&mut record.oam),
            Self::PreviousOam => record.oam = previous.oam.clone(),
            Self::StationAffine => {
                let registers = record.ppu;
                let [bg1, bg2, bg3, _] = registers.bg_scroll;
                record.ppu = PpuRegisters {
                    m7: [0; 6],
                    m7sel: registers.m7sel ^ 0xc3,
                    bg_scroll: [bg1, bg2, bg3, [123, 123]],
                    ..registers
                };
            }
            Self::StationScroll => {
                let [[x, y], bg2, bg3, bg4] = record.ppu.bg_scroll;
                record.ppu.bg_scroll = [[x ^ 1, y], bg2, bg3, bg4];
            }
        }
    }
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

enum ExpectedPicture {
    Accepted,
    Difference(VisibleField),
    MissingPicture,
}

enum VisibleField {
    Transform,
    Orientation,
    Light,
    Main,
    Draws,
    ScrollX,
}

impl VisibleField {
    fn label(&self) -> &str {
        match self {
            Self::Transform => "cinematic.plane.transform",
            Self::Orientation => "cinematic.plane.orientation-and-edges",
            Self::Light => "cinematic.plane.light",
            Self::Main => "cinematic.plane.main",
            Self::Draws => VISIBLE_DRAWS,
            Self::ScrollX => "cinematic.plane.scroll-x",
        }
    }
}

impl ExpectedPicture {
    fn check(&self, result: Result<(), Outcome>, cut: u64, edit: &PictureEdit) {
        match self {
            Self::Accepted => assert_eq!(result, Ok(()), "cut {cut} {edit:?}"),
            Self::Difference(field) => rejects(result, cut, field.label(), edit),
            Self::MissingPicture => assert!(
                matches!(&result, Err(Outcome::DataFailure { cut: Some(84), .. })),
                "cut {cut} {edit:?} expected missing picture, got {result:?}"
            ),
        }
    }
}

struct PictureControl {
    edit: PictureEdit,
    expected: ExpectedPicture,
}

impl PictureControl {
    const fn accepted(edit: PictureEdit) -> Self {
        Self {
            edit,
            expected: ExpectedPicture::Accepted,
        }
    }

    const fn rejects(edit: PictureEdit, field: VisibleField) -> Self {
        Self {
            edit,
            expected: ExpectedPicture::Difference(field),
        }
    }
}

fn picture_controls(cut: u64) -> &'static [PictureControl] {
    use PictureEdit::{
        Coefficient, DarkRegisters, M7Select, MainScreen, PreviousOam, RemoveOam, ScreenLight,
        StationAffine, StationScroll,
    };

    const REVEAL: &[PictureControl] = &[
        PictureControl::accepted(M7Select(0x20)),
        PictureControl::rejects(Coefficient(AffineCoefficient::A), VisibleField::Transform),
        PictureControl::rejects(Coefficient(AffineCoefficient::B), VisibleField::Transform),
        PictureControl::rejects(
            Coefficient(AffineCoefficient::CentreX),
            VisibleField::Transform,
        ),
        PictureControl::rejects(M7Select(0x80), VisibleField::Orientation),
        PictureControl::rejects(M7Select(0x01), VisibleField::Orientation),
        PictureControl::rejects(ScreenLight, VisibleField::Light),
        PictureControl::rejects(MainScreen, VisibleField::Main),
        PictureControl {
            edit: RemoveOam,
            expected: ExpectedPicture::MissingPicture,
        },
    ];
    const DARK: &[PictureControl] = &[PictureControl::accepted(DarkRegisters)];
    const CARRY: &[PictureControl] = &[PictureControl::rejects(PreviousOam, VisibleField::Draws)];
    const STATION: &[PictureControl] = &[
        PictureControl::accepted(StationAffine),
        PictureControl::rejects(StationScroll, VisibleField::ScrollX),
    ];
    match cut {
        32 | 41 | 802 | 803 => DARK,
        84 => REVEAL,
        117 => CARRY,
        468 => STATION,
        _ => &[],
    }
}

#[derive(Debug)]
struct OverlappingDraws {
    front: usize,
    back: usize,
}

impl OverlappingDraws {
    fn swap(&self, oam: &mut [u8]) {
        for byte in 0..4 {
            oam.swap(oam_byte(self.front, byte), oam_byte(self.back, byte));
        }
    }
}

fn oam_byte(lane: usize, byte: usize) -> usize {
    lane.strict_mul(4).strict_add(byte)
}

fn check_draws(live: &Run, input: flight_admission::Cut, observed: ReceivingCut<'_>) {
    const FIRST_INVISIBLE_Y: u8 = 224;
    let oam = crate::replay::landing_site::oam(observed.current).unwrap();
    let bits = |index: usize| (oam.high[index / 4] >> (index % 4).strict_mul(2)) & 3;
    let hidden = oam
        .low
        .iter()
        .enumerate()
        .position(|(index, piece)| bits(index) & 1 != 0 && piece.x < 128)
        .unwrap();
    let hidden_edit = PictureEdit::HiddenAttributes(hidden);
    assert_eq!(
        try_edit(live, input, observed, &hidden_edit),
        Ok(()),
        "cut {} {hidden_edit:?}",
        observed.cut
    );

    let overlap = oam
        .low
        .iter()
        .enumerate()
        .find_map(|(front, piece)| {
            let draw = bits(front);
            if draw & 1 != 0 || piece.y >= FIRST_INVISIBLE_Y {
                return None;
            }
            let size = if draw == 0 { 8 } else { 16 };
            oam.low
                .iter()
                .enumerate()
                .skip(front.strict_add(1))
                .find(|&(back, other)| {
                    draw == bits(back)
                        && other.y < FIRST_INVISIBLE_Y
                        && other.tile != piece.tile
                        && piece.x.abs_diff(other.x) < size
                        && piece.y.abs_diff(other.y) < size
                })
                .map(|(back, _)| OverlappingDraws { front, back })
        })
        .unwrap();
    let tile_edit = PictureEdit::VisibleTile(overlap.front);
    rejects(
        try_edit(live, input, observed, &tile_edit),
        116,
        VISIBLE_DRAWS,
        &tile_edit,
    );
    let swap_edit = PictureEdit::SwapOverlap(overlap);
    rejects(
        try_edit(live, input, observed, &swap_edit),
        116,
        VISIBLE_DRAWS,
        &swap_edit,
    );
}
