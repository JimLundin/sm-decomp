use crate::replay::compare::{CompareFault, Observation, ObservationLanes, compare};
use game::state::video::{BgMode, Brightness, Layer, Layers, Mode7, Mode7Select, Registers};
use oracle_record::PpuRegisters;

fn main_screen() -> Layers {
    let mut layers = Layers::default();
    layers.insert(Layer::Bg1);
    layers
}

fn fixture() -> (PpuRegisters, Registers) {
    (
        PpuRegisters {
            inidisp: 15,
            bgmode: 7,
            screens: [1, 0, 0, 0],
            m7sel: 0x80,
            m7: [300, -210, 73, 313, 64, 42],
            ..Default::default()
        },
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
        },
    )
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
    let (record, mut committed) = fixture();
    let ObservationLanes { expected, actual } = observations(&record, &committed);
    assert_eq!(compare(&expected, &actual), Ok(()));
    committed.mode7.matrix[0] ^= 1;
    let ObservationLanes {
        expected: original,
        actual: committed_view,
    } = observations(&record, &committed);
    assert_eq!(
        compare(&original, &committed_view),
        Err(CompareFault::Difference("cinematic.plane.transform".into()))
    );
}

#[test]
fn lit_objects_keep_their_selection_when_the_plane_is_disabled() {
    let (mut record, mut committed) = fixture();
    record.screens[0] = 0x10;
    committed.main_screen = std::iter::once(Layer::Objects).collect();
    committed.mode = BgMode::TILED;
    committed.mode7 = Mode7::default();
    let ObservationLanes { expected, actual } = observations(&record, &committed);
    assert_eq!(compare(&expected, &actual), Ok(()));

    committed.main_screen = main_screen();
    let ObservationLanes {
        expected: changed_expected,
        actual: changed_actual,
    } = observations(&record, &committed);
    assert_eq!(
        compare(&changed_expected, &changed_actual),
        Err(CompareFault::Difference("cinematic.plane.main".into()))
    );
}

#[test]
fn only_the_oracle_can_exclude_the_plane_from_comparison() {
    let (record, mut committed) = fixture();
    committed.mode = BgMode::TILED;
    let ObservationLanes { expected, actual } = observations(&record, &committed);
    assert_eq!(
        compare(&expected, &actual),
        Err(CompareFault::Difference("cinematic.plane.layout".into()))
    );
    committed.mode = BgMode::AFFINE;
    committed.main_screen = Layers::default();
    let ObservationLanes {
        expected: final_expected,
        actual: final_actual,
    } = observations(&record, &committed);
    assert_eq!(
        compare(&final_expected, &final_actual),
        Err(CompareFault::Difference("cinematic.plane.main".into()))
    );
}

#[test]
fn black_by_dimming_and_black_by_blanking_agree() {
    let (mut record, mut live) = fixture();
    record.inidisp = 0x8f;
    live.brightness = Brightness(0);
    live.mode = BgMode::TILED;
    let ObservationLanes { expected, actual } = observations(&record, &live);
    assert_eq!(compare(&expected, &actual), Ok(()));
}

#[test]
fn a_page_wrap_keeps_the_flat_reveal_but_a_wider_tile_moves_it() {
    let (mut record, mut live) = fixture();
    record.bgmode = 1;
    live.mode = BgMode(1);
    live.scroll[0].x = 256;
    live.scroll[0].y = 256;
    let ObservationLanes { expected, actual } = observations(&record, &live);
    assert_eq!(compare(&expected, &actual), Ok(()));
    live.mode.0 |= 0x10;
    let ObservationLanes {
        expected: live_expected,
        actual: live_actual,
    } = observations(&record, &live);
    assert_eq!(
        compare(&live_expected, &live_actual),
        Err(CompareFault::Difference("cinematic.plane.tile-side".into()))
    );
}
