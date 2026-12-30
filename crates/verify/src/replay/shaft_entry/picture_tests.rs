use super::{
    AffineView, Aperture, BgMode, FrameRecord, HUD_LINES, Layer, Mode7, Mode7Select, Outcome,
    PictureModes, PictureView, Registers, ScreenLines, ViewSplit, affine_publication, view_fields,
};
use crate::replay::compare::{CompareFault, compare};
use game::state::video::Brightness;
use oracle_record::{
    cache::Cache,
    lock::{Frame, Lock, RowId},
};
use std::path::PathBuf;

fn controls_aperture() -> Aperture {
    Aperture::read(&Registers {
        brightness: Brightness(15),
        main_screen: [Layer::Bg1, Layer::Bg2, Layer::Objects]
            .into_iter()
            .collect(),
        sub_screen: std::iter::once(Layer::Bg3).collect(),
        ..Registers::default()
    })
}

fn unsplit_view(modes: PictureModes) -> PictureView {
    PictureView {
        modes,
        split: ViewSplit::Unsplit,
        affine: AffineView::Off,
    }
}

#[test]
fn dormant_room_mode_and_transform_leave_the_unsplit_picture_alone() -> Result<(), Outcome> {
    let aperture = controls_aperture();
    let modes = PictureModes {
        hud: BgMode::TILED,
        room: BgMode::TILED,
    };
    let picture = unsplit_view(modes);
    let BgMode(hud) = modes.hud;
    let expected = view_fields(picture, Mode7::default(), &aperture)?;
    let dormant = view_fields(
        unsplit_view(PictureModes {
            hud: BgMode(hud ^ 0x88),
            room: BgMode::AFFINE,
        }),
        Mode7 {
            matrix: [123, -64, 64, 123],
            centre: [10, 12],
            select: Mode7Select(0xff),
        },
        &aperture,
    )?;
    assert_eq!(compare(&expected, &dormant), Ok(()));
    let visible = view_fields(
        unsplit_view(PictureModes {
            hud: BgMode(hud ^ 0x20),
            ..modes
        }),
        Mode7::default(),
        &aperture,
    )?;
    assert_eq!(
        compare(&expected, &visible),
        Err(CompareFault::Difference(
            "shaft-entry.picture-layout".into()
        ))
    );
    Ok(())
}

#[test]
fn a_changed_hud_band_reports_the_split() -> Result<(), Outcome> {
    let aperture = controls_aperture();
    let modes = PictureModes {
        hud: BgMode::TILED,
        room: BgMode::AFFINE,
    };
    let project = |split| {
        view_fields(
            PictureView {
                modes,
                split: ViewSplit::HudAbove(split),
                affine: AffineView::On,
            },
            Mode7::default(),
            &aperture,
        )
    };
    let expected = project(HUD_LINES)?;
    let ScreenLines(hud_lines) = HUD_LINES;
    let early = project(ScreenLines(hud_lines.strict_sub(1)))?;
    assert_eq!(
        compare(&expected, &early),
        Err(CompareFault::Difference("shaft-entry.split".into()))
    );
    Ok(())
}

fn native(row: &str, cut: u64) -> FrameRecord {
    let path = |name| PathBuf::from(std::env::var_os(name).unwrap());
    let lock = Lock::parse(&std::fs::read_to_string(path("SM_LOCK")).unwrap()).unwrap();
    let selected_row = lock.row(&RowId(row.into())).unwrap();
    Cache::open(&path("SM_CACHE"), selected_row)
        .unwrap()
        .record(Frame(cut))
        .unwrap()
}

#[test]
#[ignore = "pinned record cache"]
fn the_affine_reader_uses_the_lower_split_and_physical_publication() -> Result<(), Outcome> {
    let hall = "chain-any-0010-DF8D";
    let before = native(hall, 221);
    let entry = native(hall, 222);
    let shaft = native("chain-any-0011-DF45", 96);
    assert_ne!(
        crate::replay::BackgroundMode::read(BgMode(entry.ppu.bgmode)).code(),
        BgMode::AFFINE.0
    );
    assert_ne!(
        crate::replay::BackgroundMode::read(BgMode(shaft.ppu.bgmode)).code(),
        BgMode::AFFINE.0
    );

    for record in [&before, &entry, &shaft] {
        check_stale_matrix(record)?;
    }

    let repeated = with_affine_centre(crate::ppu::registers(&entry.ppu), [4, 6]);
    let crate::replay::compare::ObservationLanes {
        expected,
        actual: repeated_picture,
    } = affine_publication(&entry, &repeated)?;
    assert_eq!(
        expected, repeated_picture,
        "a wrapped identity ignores its pivot"
    );

    check_shaft_pivot(&shaft)
}

fn check_stale_matrix(record: &FrameRecord) -> Result<(), Outcome> {
    let live = crate::ppu::registers(&record.ppu);
    let crate::replay::compare::ObservationLanes { expected, actual } =
        affine_publication(record, &live)?;
    assert_eq!(expected, actual, "reference at {}", record.index);
    let live_mode7 = live.mode7;
    let stale = Registers {
        mode7: Mode7 {
            matrix: [0; 4],
            ..live_mode7
        },
        ..live
    };
    let crate::replay::compare::ObservationLanes {
        expected: expected_picture,
        actual: stale_picture,
    } = affine_publication(record, &stale)?;
    assert_eq!(expected_picture == stale_picture, record.index == 221);
    Ok(())
}

fn check_shaft_pivot(shaft: &FrameRecord) -> Result<(), Outcome> {
    let shaft_registers = crate::ppu::registers(&shaft.ppu);
    let first_sample = with_affine_centre(
        shaft_registers,
        shaft_registers.mode7.centre.map(|axis| axis ^ 0x6000),
    );
    let crate::replay::compare::ObservationLanes {
        expected: expected_shaft,
        actual,
    } = affine_publication(shaft, &first_sample)?;
    assert_eq!(expected_shaft, actual, "unused physical pivot bits");
    let live = with_affine_centre(
        first_sample,
        first_sample.mode7.centre.map(|axis| axis ^ 0x0020),
    );
    let crate::replay::compare::ObservationLanes {
        expected: expected_live,
        actual: actual_live,
    } = affine_publication(shaft, &live)?;
    assert!(expected_live != actual_live, "an active tilted pivot");
    Ok(())
}

fn with_affine_centre(registers: Registers, centre: [i16; 2]) -> Registers {
    let base = registers.mode7;
    let mode7 = Mode7 { centre, ..base };
    Registers { mode7, ..registers }
}
