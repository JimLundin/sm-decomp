use render::plane::PlaneTransform;
use types::Pair;

use crate::state::video::{Mode7, Registers, Scroll, Video};

#[derive(Clone, Copy)]
pub enum FrontScrollSink {
    Encode,
    Discard,
}

impl FrontScrollSink {
    pub(crate) const fn write(self, registers: &mut Registers, scroll: Scroll) {
        if matches!(self, Self::Encode) {
            registers.scroll[0] = scroll;
        }
    }
}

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

pub(crate) const fn room_affine(video: &mut Video, prepared: Mode7, displayed: Mode7) {
    video.batch.registers.mode7.matrix = prepared.matrix;
    video.batch.registers.mode7.centre = prepared.centre;
    video.committed.mode7.matrix = displayed.matrix;
    video.committed.mode7.centre = displayed.centre;
}

#[cfg(test)]
mod tests {
    use super::write;
    use crate::state::video::{BgMode, Scroll, Video};
    use render::plane::{PlaneMatrix, PlaneTransform};
    use types::Pair;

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
