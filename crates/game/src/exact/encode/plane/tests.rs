use super::write;
use crate::state::video::{BgMode, Mode7, Mode7Select, NmiBatch, Registers, Scroll, Video};
use core::num::Wrapping;
use render::plane::{PlaneMatrix, PlaneTransform};
use types::Pair;
use types::ceres_shaft::ShaftView;

#[test]
fn a_signed_plane_reaches_the_display_registers() {
    let mut video = Video {
        batch: NmiBatch {
            registers: Registers {
                mode: BgMode::AFFINE,
                ..Registers::default()
            },
            ..NmiBatch::default()
        },
        ..Video::default()
    };
    write(
        &mut video.batch.registers,
        PlaneTransform {
            matrix: PlaneMatrix {
                a: 300,
                b: -210,
                c: 73,
                d: 313,
            },
            scroll: Pair { x: -1, y: 1 },
        },
        Pair { x: -7, y: 39 },
    );
    video.commit_registers();
    assert_eq!(video.committed.mode7.matrix, [300, -210, 73, 313]);
    assert_eq!(video.committed.mode7.centre, [-7, 39]);
    assert_eq!(
        video.committed.scroll.first(),
        Some(&Scroll { x: 1023, y: 1 })
    );
}

#[test]
fn shaft_transforms_preserve_each_receivers_selector() {
    let prepared = Mode7 {
        select: Mode7Select(0x81),
        centre: [-7, 39],
        matrix: [300, -210, 73, 313],
    };
    let shown = Mode7 {
        select: Mode7Select(0xc2),
        centre: [13, i16::MIN],
        matrix: [-51, 8, -19, 220],
    };
    let receiver = |select| Registers {
        mode7: Mode7 {
            select,
            ..Mode7::default()
        },
        ..Registers::default()
    };
    let mut video = Video {
        batch: NmiBatch {
            registers: receiver(prepared.select),
            ..NmiBatch::default()
        },
        committed: receiver(shown.select),
        ..Video::default()
    };
    super::room_affine(&mut video, shaft_view(prepared), shaft_view(shown));
    assert_eq!(video.batch.registers.mode7, prepared);
    assert_eq!(video.committed.mode7, shown);
}

const fn shaft_view(plane: Mode7) -> ShaftView {
    let [x, y] = plane.centre;
    ShaftView {
        pivot: Pair {
            x: Wrapping(x.cast_unsigned()),
            y: Wrapping(y.cast_unsigned()),
        },
        matrix: plane.matrix,
    }
}
