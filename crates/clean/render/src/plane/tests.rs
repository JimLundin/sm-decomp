use core::{f64::consts::TAU, num};

use serde::Deserialize;
use serde::de::value::{Error, U16Deserializer};

use super::{PlaneAngle, PlaneMatrix, PlanePose, PlaneTransform, PlaneZoom, transform};
use types::{PIXEL, Pair, Parts};

#[test]
fn angles_wrap_and_ratios_truncate_towards_zero() {
    assert_eq!(PlaneAngle::SQUARE.turned(-1), PlaneAngle(255));
    assert_eq!(PlaneAngle(255).turned(1), PlaneAngle::SQUARE);
    assert_eq!(PlaneAngle(127).turned(-128), PlaneAngle(255));
    assert_eq!(
        [0, 64, 128, 192].map(|step| PlaneAngle(step).sine()),
        [0, 256, 0, -256]
    );
    for step in u8::MIN..=u8::MAX {
        let angle = PlaneAngle(step);
        let radians = TAU * f64::from(step) / 256.0;
        assert_eq!(f64::from(angle.sine()), (256.0 * radians.sin()).trunc());
        assert_eq!(f64::from(angle.cosine()), (256.0 * radians.cos()).trunc());
    }
}

#[test]
fn plane_zoom_stays_in_range() {
    let highest = PlaneZoom::new(32_767).unwrap();
    assert_eq!(PlaneZoom::new(32_768), None);
    assert_eq!(PlaneZoom::new(u16::MAX), None);
    assert_eq!(PlaneZoom::held(32_768), highest);
    assert_eq!(PlaneZoom::held(u16::MAX), highest);
    assert_eq!(highest.shifted(1), highest);
    assert_eq!(highest.shifted(i16::MAX), highest);
    assert_eq!(highest.shifted(i16::MIN), PlaneZoom::NONE);
    assert_eq!(PlaneZoom::NONE.shifted(-1), PlaneZoom::NONE);
    assert_eq!(PlaneZoom::NONE.shifted(1).get(), 1);
    assert_eq!(PlaneZoom::AT_SIZE.shifted(-16).get(), 240);
    assert_eq!(PlaneZoom::AT_SIZE.shifted(16).get(), 272);
    assert_eq!(
        PlaneZoom::NONE.cmp(&PlaneZoom::AT_SIZE),
        core::cmp::Ordering::Less
    );
    assert_eq!(PlaneZoom::AT_SIZE.cmp(&highest), core::cmp::Ordering::Less);

    for number in [0, 256, 32_767] {
        let restored = PlaneZoom::deserialize(U16Deserializer::<Error>::new(number));
        assert_eq!(restored.unwrap().get(), number);
    }
    assert_eq!(
        PlaneZoom::deserialize(U16Deserializer::<Error>::new(32_768)).ok(),
        None
    );
}

struct TransformCase {
    angle: u8,
    zoom: u16,
    pixels: Pair<i16>,
    fractions: Pair<u16>,
    expected_matrix: [i16; 4],
    expected_scroll: Pair<i16>,
}

const TRANSFORM_CASES: [TransformCase; 12] = [
    TransformCase {
        angle: 0,
        zoom: 256,
        pixels: Pair { x: 0, y: 0 },
        fractions: Pair { x: 0, y: 0 },
        expected_matrix: [256, 0, 0, 256],
        expected_scroll: Pair { x: 0, y: 0 },
    },
    TransformCase {
        angle: 32,
        zoom: 256,
        pixels: Pair { x: 128, y: -104 },
        fractions: Pair { x: 0, y: 0 },
        expected_matrix: [181, 181, -181, 181],
        expected_scroll: Pair { x: 128, y: -104 },
    },
    TransformCase {
        angle: 32,
        zoom: 16,
        pixels: Pair { x: 62, y: -112 },
        fractions: Pair { x: 0, y: 0 },
        expected_matrix: [11, 11, -11, 11],
        expected_scroll: Pair { x: 62, y: -112 },
    },
    TransformCase {
        angle: 32,
        zoom: 20,
        pixels: Pair { x: 61, y: -112 },
        fractions: Pair { x: 32_768, y: 8192 },
        expected_matrix: [14, 14, -14, 14],
        expected_scroll: Pair { x: 61, y: -112 },
    },
    TransformCase {
        angle: 31,
        zoom: 1168,
        pixels: Pair { x: -81, y: -77 },
        fractions: Pair { x: 0, y: 49_152 },
        expected_matrix: [844, 803, -803, 844],
        expected_scroll: Pair { x: -81, y: -77 },
    },
    TransformCase {
        angle: 255,
        zoom: 272,
        pixels: Pair { x: -1, y: 0 },
        fractions: Pair { x: 32_768, y: 8192 },
        expected_matrix: [270, -7, 7, 270],
        expected_scroll: Pair { x: -1, y: 0 },
    },
    TransformCase {
        angle: 224,
        zoom: 2704,
        pixels: Pair { x: -129, y: -65 },
        fractions: Pair {
            x: 40_960,
            y: 49_152,
        },
        expected_matrix: [1911, -1912, 1912, 1911],
        expected_scroll: Pair { x: -129, y: -65 },
    },
    TransformCase {
        angle: 160,
        zoom: 1,
        pixels: Pair { x: -1, y: 0 },
        fractions: Pair {
            x: 65_535,
            y: 65_535,
        },
        expected_matrix: [-1, -1, 1, -1],
        expected_scroll: Pair { x: -1, y: 0 },
    },
    TransformCase {
        angle: 64,
        zoom: 32_767,
        pixels: Pair {
            x: i16::MIN,
            y: i16::MAX,
        },
        fractions: Pair { x: 0, y: 0 },
        expected_matrix: [0, 32_767, -32_767, 0],
        expected_scroll: Pair {
            x: i16::MIN,
            y: i16::MAX,
        },
    },
    TransformCase {
        angle: 192,
        zoom: 32_767,
        pixels: Pair { x: 3, y: -5 },
        fractions: Pair { x: 0, y: 0 },
        expected_matrix: [0, -32_767, 32_767, 0],
        expected_scroll: Pair { x: 3, y: -5 },
    },
    TransformCase {
        angle: 128,
        zoom: 32_767,
        pixels: Pair { x: 0, y: 0 },
        fractions: Pair { x: 0, y: 0 },
        expected_matrix: [-32_767, 0, 0, -32_767],
        expected_scroll: Pair { x: 0, y: 0 },
    },
    TransformCase {
        angle: 0,
        zoom: 0,
        pixels: Pair { x: -1, y: 1 },
        fractions: Pair { x: 65_535, y: 1 },
        expected_matrix: [0, 0, 0, 0],
        expected_scroll: Pair { x: -1, y: 1 },
    },
];

#[test]
fn plane_transforms() {
    const CLEARED: PlaneTransform = transform(PlanePose::CLEARED);
    assert_eq!(
        CLEARED.matrix,
        PlaneMatrix {
            a: 0,
            b: 0,
            c: 0,
            d: 0
        }
    );
    assert_eq!(CLEARED.scroll, Pair { x: 0, y: 0 });

    for (index, case) in TRANSFORM_CASES.into_iter().enumerate() {
        check_transform(index, &case);
    }
}

fn check_transform(index: usize, case: &TransformCase) {
    let initial_pose = PlanePose::at(
        PlaneAngle(case.angle),
        PlaneZoom::held(case.zoom),
        case.pixels,
    );
    assert_eq!(
        (initial_pose.scroll.x.sub(), initial_pose.scroll.y.sub()),
        (0, 0),
        "transform case {index}"
    );
    let pose = PlanePose {
        scroll: Pair {
            x: initial_pose.scroll.x.with_sub(case.fractions.x),
            y: initial_pose.scroll.y.with_sub(case.fractions.y),
        },
        ..initial_pose
    };
    assert_eq!(
        pose.whole_pixels(),
        case.expected_scroll,
        "transform case {index}"
    );
    let [a, b, c, d] = case.expected_matrix;
    assert_eq!(
        transform(pose),
        PlaneTransform {
            matrix: PlaneMatrix { a, b, c, d },
            scroll: case.expected_scroll,
        },
        "transform case {index}"
    );
}

#[test]
fn scroll_wraps_in_both_directions() {
    let start = PlanePose::at(
        PlaneAngle::SQUARE,
        PlaneZoom::NONE,
        Pair {
            x: i16::MAX,
            y: i16::MIN,
        },
    );
    let pose = PlanePose {
        scroll: Pair {
            x: start.scroll.x + PIXEL,
            y: start.scroll.y - num::Wrapping(1),
        },
        ..start
    };
    assert_eq!(
        transform(pose).scroll,
        Pair {
            x: i16::MIN,
            y: i16::MAX
        }
    );
}

#[test]
fn all_angle_and_zoom_combinations_obey_the_matrix_rule() {
    for step in u8::MIN..=u8::MAX {
        let angle = PlaneAngle(step);
        let cosine = i32::from(angle.cosine());
        let sine = i32::from(angle.sine());
        for zoom in 0..=32_767 {
            let pose = PlanePose {
                angle,
                zoom: PlaneZoom::held(zoom),
                ..PlanePose::CLEARED
            };
            let PlaneMatrix { a, b, c, d } = transform(pose).matrix;
            let diagonal = cosine.wrapping_mul(i32::from(zoom)) >> 8;
            let across = sine.wrapping_mul(i32::from(zoom)) >> 8;
            assert_eq!(
                [a, b, c, d].map(i32::from),
                [diagonal, across, -across, diagonal]
            );
            assert_eq!(
                [a, b, c, d].into_iter().position(|entry| entry == i16::MIN),
                None
            );
        }
    }
}
