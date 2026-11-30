use crate::replay::compare::{CompareFault, Observation, compare};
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
) -> (Vec<Observation>, Vec<Observation>) {
    let (mut expected, mut actual) = (Vec::new(), Vec::new());
    super::observe(&mut expected, &mut actual, record, committed);
    (expected, actual)
}

#[test]
fn affine_registers_are_compared_when_the_oracle_displays_the_plane() {
    let (record, mut committed) = fixture();
    let (expected, actual) = observations(&record, &committed);
    assert_eq!(compare(&expected, &actual), Ok(()));
    // A low-byte fault in the encoder changes just the committed A coefficient.
    committed.mode7.matrix[0] ^= 1;
    let (expected, actual) = observations(&record, &committed);
    assert_eq!(
        compare(&expected, &actual),
        Err(CompareFault::Difference("flight.displayed-plane.a".into()))
    );
}

#[test]
fn only_the_oracle_can_exclude_the_plane_from_comparison() {
    let (record, mut committed) = fixture();
    assert!(committed.main_screen.contains(Layer::Bg1));
    committed.mode = BgMode::TILED;
    let (expected, actual) = observations(&record, &committed);
    assert_eq!(
        compare(&expected, &actual),
        Err(CompareFault::Difference(
            "flight.displayed-plane.mode".into()
        ))
    );
    for record in [
        PpuRegisters {
            bgmode: 1,
            ..record
        },
        PpuRegisters {
            inidisp: 0x8f,
            ..record
        },
        PpuRegisters {
            inidisp: 0,
            ..record
        },
        PpuRegisters {
            screens: [0; 4],
            ..record
        },
    ] {
        let (expected, actual) = observations(&record, &committed);
        assert_eq!(expected.len(), 6);
        assert_eq!(actual.len(), expected.len());
        assert!(
            expected
                .iter()
                .all(|field| field.field != "flight.displayed-plane.a")
        );
    }
}
