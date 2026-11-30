use core::f64::consts::TAU;

use serde::de::value::{Error, U16Deserializer};

use super::*;
use crate::{PIXEL, Parts};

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
    assert!(PlaneZoom::NONE < PlaneZoom::AT_SIZE && PlaneZoom::AT_SIZE < highest);

    for number in [0, 256, 32_767] {
        let restored = PlaneZoom::deserialize(U16Deserializer::<Error>::new(number));
        assert_eq!(restored.unwrap().get(), number);
    }
    assert!(PlaneZoom::deserialize(U16Deserializer::<Error>::new(32_768)).is_err());
}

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

    let poses = [
        (0, 256, (0, 0), (0, 0), [256, 0, 0, 256], (0, 0)),
        (
            32,
            256,
            (128, -104),
            (0, 0),
            [181, 181, -181, 181],
            (128, -104),
        ),
        (32, 16, (62, -112), (0, 0), [11, 11, -11, 11], (62, -112)),
        (
            32,
            20,
            (61, -112),
            (32_768, 8192),
            [14, 14, -14, 14],
            (61, -112),
        ),
        (
            31,
            1168,
            (-81, -77),
            (0, 49_152),
            [844, 803, -803, 844],
            (-81, -77),
        ),
        (
            255,
            272,
            (-1, 0),
            (32_768, 8192),
            [270, -7, 7, 270],
            (-1, 0),
        ),
        (
            224,
            2704,
            (-129, -65),
            (40_960, 49_152),
            [1911, -1912, 1912, 1911],
            (-129, -65),
        ),
        (160, 1, (-1, 0), (65_535, 65_535), [-1, -1, 1, -1], (-1, 0)),
        (
            64,
            32_767,
            (i16::MIN, i16::MAX),
            (0, 0),
            [0, 32_767, -32_767, 0],
            (i16::MIN, i16::MAX),
        ),
        (
            192,
            32_767,
            (3, -5),
            (0, 0),
            [0, -32_767, 32_767, 0],
            (3, -5),
        ),
        (
            128,
            32_767,
            (0, 0),
            (0, 0),
            [-32_767, 0, 0, -32_767],
            (0, 0),
        ),
        (0, 0, (-1, 1), (65_535, 1), [0, 0, 0, 0], (-1, 1)),
    ];
    for (angle, zoom, (x, y), (x_sub, y_sub), [a, b, c, d], (whole_x, whole_y)) in poses {
        let mut pose = PlanePose::at(PlaneAngle(angle), PlaneZoom::held(zoom), Pair { x, y });
        assert_eq!((pose.scroll.x.sub(), pose.scroll.y.sub()), (0, 0));
        pose.scroll.x = pose.scroll.x.with_sub(x_sub);
        pose.scroll.y = pose.scroll.y.with_sub(y_sub);
        let scroll = Pair {
            x: whole_x,
            y: whole_y,
        };
        assert_eq!(pose.whole_pixels(), scroll);
        assert_eq!(
            transform(pose),
            PlaneTransform {
                matrix: PlaneMatrix { a, b, c, d },
                scroll
            }
        );
    }
}

#[test]
fn scroll_wraps_in_both_directions() {
    let mut pose = PlanePose::at(
        PlaneAngle::SQUARE,
        PlaneZoom::NONE,
        Pair {
            x: i16::MAX,
            y: i16::MIN,
        },
    );
    pose.scroll.x += PIXEL;
    pose.scroll.y -= num::Wrapping(1);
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
            assert!([a, b, c, d].into_iter().all(|entry| entry != i16::MIN));
        }
    }
}
