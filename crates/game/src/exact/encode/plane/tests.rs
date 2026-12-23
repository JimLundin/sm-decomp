use super::write;
use crate::state::video::{BgMode, NmiBatch, Registers, Scroll, Video};
use render::plane::{PlaneMatrix, PlaneTransform};
use types::Pair;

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
