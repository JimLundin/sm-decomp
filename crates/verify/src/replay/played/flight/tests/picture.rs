use crate::replay::departure::ReceivingCut;
use crate::replay::played;
use crate::replay::played::room_video::picture::controls::{ObjectPixel, object_ink};
use crate::replay::result::Outcome;
use crate::replay::sprites::{SpritePicture, oam_bytes};
use game::production::played::front_end::OpeningRules;
use game::production::{Production, flight_admission};
use game::state::video::Video;
use oracle_record::{FrameRecord, PpuRegisters};
use std::collections::BTreeMap;

use super::super::{AdmittedFlight, Run, admit, seeded};

const PICTURE_CUTS: [u64; 16] = [
    32, 84, 115, 116, 117, 120, 146, 147, 467, 468, 469, 484, 628, 644, 772, 801,
];
const SETUP_CUTS: core::ops::RangeInclusive<u64> = 0..=31;
const VISIBLE_DRAWS: &str = "cinematic.sprites";

#[test]
#[ignore = "pinned record cache and player ROM"]
fn played_flight_compares_the_picture_on_its_publication_cut() {
    check_after_intro().unwrap();
    check_standalone();
}

fn check_standalone() {
    let sources = played::tests::sources();
    let lock = played::read_lock(&sources).unwrap();
    let mut rows = played::open_rows(&sources, &lock, "any-fly-to-ceres").unwrap();
    let witnesses = rows.witnesses().unwrap();
    let timing = witnesses.front_end().unwrap();
    let previous = rows.record(0).unwrap();
    let AdmittedFlight {
        mut run,
        controller,
    } = admit(
        seeded(&previous).unwrap(),
        &crate::replay::cartridge::load(&sources.rom).unwrap(),
        0,
    )
    .unwrap();
    let first = played::restored_production(&run.production, 0).unwrap();
    check_flight_video(&previous, first.video().unwrap(), 0);
    let mut cursor = played::RoomTurnCursor::new(previous, controller);
    for cut in 1..=803 {
        let current = rows.joined(cut, &cursor.previous).unwrap();
        let crate::replay::played::rows::RowLocation {
            row,
            local_cut: local,
        } = rows.place(cut).unwrap();
        let input = flight_admission::Cut {
            work: work_start(&cursor.previous),
            end: played::screens::frame_end(&current, cursor.controller),
            load: timing.load(&row, local),
        };
        let observed = ReceivingCut {
            previous: &cursor.previous,
            current: &current,
            cut,
        };
        advance_picture(&mut run, input, observed);
        cursor.finish(current);
    }
}

fn check_after_intro() -> Result<(), Outcome> {
    const POWER: &str = "any-power-on";
    let fixture = played::tests::RoomFixture::load()?;
    let sources = played::tests::sources();
    let lock = played::read_lock(&sources)?;
    let mut movie = played::open_rows(&sources, &lock, POWER)?;
    let mut flight = played::open_rows(&sources, &lock, "any-fly-to-ceres")?;
    let opening = movie.record(0)?.video_frame;
    let start = u64::from(flight.record(0)?.video_frame.strict_sub(opening));
    for local in SETUP_CUTS.chain(PICTURE_CUTS) {
        let cut = start.strict_add(local);
        let _ = movie.samples.entry(cut).or_insert(None);
    }
    let end = start.strict_add(*PICTURE_CUTS.last().unwrap());
    let result = played::power_on::play(&mut movie, &sources.rom, POWER, 0..=end)?;
    assert_eq!(result.stop, played::Stop::End);
    assert_eq!(result.held, end);
    let fresh = Production::start(
        content_cache::CARTRIDGE,
        &fixture.content.assets,
        OpeningRules::REFERENCE,
    )
    .unwrap();
    for local in SETUP_CUTS.chain(PICTURE_CUTS) {
        let saved = &movie.handoff(start.strict_add(local)).saved;
        let restored = fresh.restore_from(saved).unwrap();
        check_flight_video(&flight.record(local)?, restored.video().unwrap(), local);
    }
    Ok(())
}

fn advance_picture(run: &mut Run, input: flight_admission::Cut, observed: ReceivingCut<'_>) {
    check_picture(run, input, observed);
    let cut = observed.cut;
    let _ = run.step(input, observed, Some(cut.strict_sub(1))).unwrap();
    if SETUP_CUTS.contains(&cut) || PICTURE_CUTS.contains(&cut) {
        let restored = played::restored_production(&run.production, cut).unwrap();
        check_flight_video(observed.current, restored.video().unwrap(), cut);
    }
}

fn check_flight_video(record: &FrameRecord, video: &Video, cut: u64) {
    let native = crate::ppu::registers(&record.ppu);
    for view in [video.batch.registers, video.committed, video.published] {
        assert_eq!(
            view.forced_blank, native.forced_blank,
            "Flight blank at cut {cut}"
        );
        assert_eq!(
            view.brightness, native.brightness,
            "Flight level at cut {cut}"
        );
    }
    if SETUP_CUTS.contains(&cut) {
        return;
    }
    let picture = SpritePicture::published(&record.oam, &native).unwrap();
    let expected = object_ink(&picture, &record.vram, &record.cgram).unwrap();
    let actual = object_pixels(video);
    assert_ne!(expected.len(), 0, "Flight object layer at cut {cut}");
    let first = expected
        .keys()
        .chain(actual.keys())
        .find(|point| expected.get(*point) != actual.get(*point));
    assert_eq!(first, None, "Flight object pixels at cut {cut}");
    if played::cinematic::is_lit(&native) {
        played::cinematic::compare_shown(record, video, &native, cut).unwrap();
    }
    assert_eq!(
        video.committed.colour_math, native.colour_math,
        "Flight colour blend at cut {cut}"
    );
}

fn object_pixels(video: &Video) -> BTreeMap<[u8; 2], ObjectPixel> {
    let entries = oam_bytes(&video.memory.oam);
    let picture = SpritePicture::published(&entries, &video.committed).unwrap();
    let colours = video.memory.cgram.map(game::state::video::CgramWord::bits);
    object_ink(&picture, video.memory.vram.as_slice(), &colours).unwrap()
}

const fn work_start(previous: &FrameRecord) -> session::modes::WorkStart {
    if played::is_finished(previous) {
        session::modes::WorkStart::Began
    } else {
        session::modes::WorkStart::Continues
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
    let current = edit.edited(observed.current, observed.previous);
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
    assert_ne!(
        result,
        Ok(()),
        "cut {cut} {edit:?} expected a difference in {field}"
    );
    assert_eq!(
        result.err(),
        Some(Outcome::Difference {
            cut,
            field: field.into()
        }),
        "cut {cut} {edit:?}"
    );
}

#[derive(Debug)]
enum PictureEdit {
    DarkRegisters,
    HiddenLevel,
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
    fn registers(&self, ppu: PpuRegisters) -> PpuRegisters {
        PpuRegisters {
            m7: self.flipped(ppu.m7),
            ..ppu
        }
    }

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
    fn edited(&self, record: &FrameRecord, previous: &FrameRecord) -> FrameRecord {
        match self {
            Self::DarkRegisters => dark_registers(record),
            Self::HiddenLevel => with_ppu(
                record,
                PpuRegisters {
                    inidisp: record.ppu.inidisp ^ 1,
                    ..record.ppu
                },
            ),
            &Self::M7Select(mask) => with_ppu(record, m7_selected(record.ppu, mask)),
            Self::Coefficient(coefficient) => with_ppu(record, coefficient.registers(record.ppu)),
            Self::ScreenLight => with_ppu(record, light_flipped(record.ppu)),
            Self::MainScreen => with_ppu(record, main_screen_flipped(record.ppu)),
            Self::RemoveOam => with_oam(record, Vec::new()),
            &Self::HiddenAttributes(hidden) => {
                with_oam(record, flipped(&record.oam, oam_byte(hidden, 3), 0x40))
            }
            &Self::VisibleTile(front) => {
                with_oam(record, flipped(&record.oam, oam_byte(front, 2), 1))
            }
            Self::SwapOverlap(overlap) => with_oam(record, overlap.swapped(&record.oam)),
            Self::PreviousOam => with_oam(record, previous.oam.clone()),
            Self::StationAffine => with_ppu(record, station_affine(record.ppu)),
            Self::StationScroll => with_ppu(record, station_scroll(record.ppu)),
        }
    }
}

const fn m7_selected(ppu: PpuRegisters, mask: u8) -> PpuRegisters {
    PpuRegisters {
        m7sel: ppu.m7sel ^ mask,
        ..ppu
    }
}

const fn light_flipped(ppu: PpuRegisters) -> PpuRegisters {
    PpuRegisters {
        inidisp: ppu.inidisp ^ 0x80,
        ..ppu
    }
}

fn main_screen_flipped(ppu: PpuRegisters) -> PpuRegisters {
    let [main, sub, main_window, sub_window] = ppu.screens;
    PpuRegisters {
        screens: [main ^ 0x10, sub, main_window, sub_window],
        ..ppu
    }
}

fn station_affine(ppu: PpuRegisters) -> PpuRegisters {
    let [bg1, bg2, bg3, _] = ppu.bg_scroll;
    PpuRegisters {
        m7: [0; 6],
        m7sel: ppu.m7sel ^ 0xc3,
        bg_scroll: [bg1, bg2, bg3, [123, 123]],
        ..ppu
    }
}

fn station_scroll(ppu: PpuRegisters) -> PpuRegisters {
    let [[x, y], bg2, bg3, bg4] = ppu.bg_scroll;
    PpuRegisters {
        bg_scroll: [[x ^ 1, y], bg2, bg3, bg4],
        ..ppu
    }
}

fn with_ppu(record: &FrameRecord, ppu: PpuRegisters) -> FrameRecord {
    FrameRecord {
        ppu,
        ..record.clone()
    }
}

fn with_oam(record: &FrameRecord, oam: Vec<u8>) -> FrameRecord {
    FrameRecord {
        oam,
        ..record.clone()
    }
}

fn flipped(oam: &[u8], at: usize, mask: u8) -> Vec<u8> {
    oam.iter()
        .enumerate()
        .map(|(index, &byte)| if index == at { byte ^ mask } else { byte })
        .collect()
}

fn dark_registers(record: &FrameRecord) -> FrameRecord {
    let previous = record.ppu;
    let [_, sub, main_window, sub_window] = previous.screens;
    FrameRecord {
        ppu: PpuRegisters {
            inidisp: previous.inidisp ^ 0x0f,
            bgmode: previous.bgmode ^ 3,
            screens: [0, sub, main_window, sub_window],
            m7: [0; 6],
            m7sel: previous.m7sel ^ 0xc3,
            ..previous
        },
        oam: Vec::new(),
        ..record.clone()
    }
}

enum ExpectedPicture {
    Accepted,
    Difference(VisibleField),
    MissingPicture,
}

enum VisibleField {
    ForcedBlank,
    Level,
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
            Self::ForcedBlank => "flight.forced-blank",
            Self::Level => "flight.display-level",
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
            Self::MissingPicture => assert_eq!(
                result,
                Err(Outcome::DataFailure {
                    cut: Some(84),
                    source: "object picture entries".into(),
                }),
                "cut {cut} {edit:?} expected missing picture"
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

const SETUP: &[PictureControl] = &[
    PictureControl::rejects(PictureEdit::ScreenLight, VisibleField::ForcedBlank),
    PictureControl::rejects(PictureEdit::HiddenLevel, VisibleField::Level),
];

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
        1 | 31 => SETUP,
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
    fn swapped(&self, oam: &[u8]) -> Vec<u8> {
        (0..oam.len())
            .map(|index| oam_byte(self.partner(index / 4), index % 4))
            .map(|source| oam.get(source).copied().expect("both draws lie inside OAM"))
            .collect()
    }

    fn partner(&self, lane: usize) -> usize {
        match [self.front, self.back]
            .into_iter()
            .position(|draw| draw == lane)
        {
            Some(0) => self.back,
            Some(_) => self.front,
            None => lane,
        }
    }
}

fn oam_byte(lane: usize, byte: usize) -> usize {
    lane.strict_mul(4).strict_add(byte)
}

const FIRST_INVISIBLE_Y: u8 = 224;

fn draw_bits(oam: &game::state::video::Oam, index: usize) -> u8 {
    (oam.high.get(index / 4).copied().unwrap() >> (index % 4).strict_mul(2)) & 3
}

fn overlapping_draw(
    oam: &game::state::video::Oam,
    front: usize,
    piece: game::state::video::OamEntry,
) -> Option<OverlappingDraws> {
    let draw = draw_bits(oam, front);
    let size = if draw == 0 { 8 } else { 16 };
    if draw & 1 != 0 || piece.y >= FIRST_INVISIBLE_Y {
        None
    } else {
        oam.low
            .iter()
            .enumerate()
            .skip(front.strict_add(1))
            .find(|&(back, other)| {
                draw == draw_bits(oam, back)
                    && other.y < FIRST_INVISIBLE_Y
                    && other.tile != piece.tile
                    && piece.x.abs_diff(other.x) < size
                    && piece.y.abs_diff(other.y) < size
            })
            .map(|(back, _)| OverlappingDraws { front, back })
    }
}

fn check_draws(live: &Run, input: flight_admission::Cut, observed: ReceivingCut<'_>) {
    let oam = crate::replay::landing_site::oam(observed.current).unwrap();
    let hidden = oam
        .low
        .iter()
        .enumerate()
        .position(|(index, piece)| draw_bits(&oam, index) & 1 != 0 && piece.x < 128)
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
        .copied()
        .enumerate()
        .find_map(|(front, piece)| overlapping_draw(&oam, front, piece))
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
