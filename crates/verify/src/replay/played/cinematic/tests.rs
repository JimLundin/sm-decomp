use crate::replay::compare::{CompareFault, Observation, ObservationLanes, compare};
use game::state::video::{
    BgMode, Brightness, Layer, Layers, Mode7, Mode7Select, Registers, Scroll,
};
use oracle_record::PpuRegisters;

fn main_screen() -> Layers {
    std::iter::once(Layer::Bg1).collect()
}

fn recorded_affine() -> PpuRegisters {
    PpuRegisters {
        inidisp: 15,
        bgmode: 7,
        screens: [1, 0, 0, 0],
        m7sel: 0x80,
        m7: [300, -210, 73, 313, 64, 42],
        ..Default::default()
    }
}

fn committed_affine() -> Registers {
    Registers {
        mode: BgMode::AFFINE,
        brightness: Brightness(15),
        main_screen: main_screen(),
        mode7: Mode7 {
            select: Mode7Select(0x80),
            matrix: [300, -210, 73, 313],
            centre: [64, 42],
        },
        ..Default::default()
    }
}

fn observations(
    record: &PpuRegisters,
    committed: &Registers,
) -> ObservationLanes<Vec<Observation>> {
    let mut lanes = ObservationLanes {
        expected: Vec::new(),
        actual: Vec::new(),
    };
    super::plane(&mut lanes, &crate::ppu::registers(record), committed).unwrap();
    lanes
}

#[test]
fn the_first_visible_affine_step_reaches_the_screen() {
    let record = recorded_affine();
    let committed = committed_affine();
    let ObservationLanes { expected, actual } = observations(&record, &committed);
    assert_eq!(compare(&expected, &actual), Ok(()));
    let mode7 = committed.mode7;
    let [a, b, c, d] = mode7.matrix;
    let shifted = Registers {
        mode7: Mode7 {
            matrix: [a ^ 1, b, c, d],
            ..mode7
        },
        ..committed
    };
    let ObservationLanes {
        expected: original,
        actual: committed_view,
    } = observations(&record, &shifted);
    assert_eq!(
        compare(&original, &committed_view),
        Err(CompareFault::Difference("cinematic.plane.transform".into()))
    );
}

#[test]
fn lit_objects_keep_their_selection_when_the_plane_is_disabled() {
    let record = PpuRegisters {
        screens: [0x10, 0, 0, 0],
        ..recorded_affine()
    };
    let committed = Registers {
        main_screen: std::iter::once(Layer::Objects).collect(),
        mode: BgMode::TILED,
        mode7: Mode7::default(),
        ..committed_affine()
    };
    let ObservationLanes { expected, actual } = observations(&record, &committed);
    assert_eq!(compare(&expected, &actual), Ok(()));

    let with_background = Registers {
        main_screen: main_screen(),
        ..committed
    };
    let ObservationLanes {
        expected: changed_expected,
        actual: changed_actual,
    } = observations(&record, &with_background);
    assert_eq!(
        compare(&changed_expected, &changed_actual),
        Err(CompareFault::Difference("cinematic.plane.main".into()))
    );
}

#[test]
fn only_the_oracle_can_exclude_the_plane_from_comparison() {
    let record = recorded_affine();
    let committed = Registers {
        mode: BgMode::TILED,
        ..committed_affine()
    };
    let ObservationLanes { expected, actual } = observations(&record, &committed);
    assert_eq!(
        compare(&expected, &actual),
        Err(CompareFault::Difference("cinematic.plane.layout".into()))
    );
    let without_background = Registers {
        mode: BgMode::AFFINE,
        main_screen: Layers::default(),
        ..committed
    };
    let ObservationLanes {
        expected: final_expected,
        actual: final_actual,
    } = observations(&record, &without_background);
    assert_eq!(
        compare(&final_expected, &final_actual),
        Err(CompareFault::Difference("cinematic.plane.main".into()))
    );
}

#[test]
fn black_by_dimming_and_black_by_blanking_agree() {
    let record = PpuRegisters {
        inidisp: 0x8f,
        ..recorded_affine()
    };
    let live = Registers {
        brightness: Brightness(0),
        mode: BgMode::TILED,
        ..committed_affine()
    };
    let ObservationLanes { expected, actual } = observations(&record, &live);
    assert_eq!(compare(&expected, &actual), Ok(()));
}

#[test]
fn a_page_wrap_keeps_the_flat_reveal_but_a_wider_tile_moves_it() {
    let record = PpuRegisters {
        bgmode: 1,
        ..recorded_affine()
    };
    let affine = committed_affine();
    let [_, bg2, bg3, bg4] = affine.scroll;
    let live = Registers {
        mode: BgMode(1),
        scroll: [Scroll { x: 256, y: 256 }, bg2, bg3, bg4],
        ..affine
    };
    let ObservationLanes { expected, actual } = observations(&record, &live);
    assert_eq!(compare(&expected, &actual), Ok(()));
    let BgMode(mode) = live.mode;
    let wide_tiles = Registers {
        mode: BgMode(mode | 0x10),
        ..live
    };
    let ObservationLanes {
        expected: live_expected,
        actual: live_actual,
    } = observations(&record, &wide_tiles);
    assert_eq!(
        compare(&live_expected, &live_actual),
        Err(CompareFault::Difference("cinematic.plane.tile-side".into()))
    );
}
