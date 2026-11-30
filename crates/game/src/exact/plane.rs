//! The affine plane's register encoding.

use types::{Pair, plane::PlaneTransform};

use crate::state::video::{Registers, Scroll};

/// Set the matrix, drawing origin and BG1 scroll in the register mirrors.
pub const fn write(registers: &mut Registers, transform: PlaneTransform, origin: Pair<i16>) {
    let matrix = transform.matrix;
    registers.mode7.matrix = [matrix.a, matrix.b, matrix.c, matrix.d];
    registers.mode7.centre = [origin.x, origin.y];
    if let Some(layer) = registers.scroll.first_mut() {
        *layer = Scroll {
            x: transform.scroll.x.cast_unsigned(),
            y: transform.scroll.y.cast_unsigned(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::write;
    use crate::state::video::{BgMode, Scroll, Video};
    use types::{
        Pair,
        plane::{PlaneMatrix, PlaneTransform},
    };

    #[test]
    fn a_signed_plane_reaches_the_display_registers() {
        let mut video = Video::default();
        video.batch.registers.mode = BgMode::AFFINE;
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
}
