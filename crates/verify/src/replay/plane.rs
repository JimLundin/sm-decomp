use game::state::video::Mode7;

const AFFINE_COORDINATE_BITS: u32 = 13;
const AFFINE_UNIT: i16 = 256;
const SCREEN_OVERFLOW: u8 = 0x80;

#[derive(serde::Serialize)]
pub(super) struct Transform {
    horizontal_step: [i16; 2],
    vertical_step: [i16; 2],
    pivot: [u16; 2],
}

impl Transform {
    pub(super) const fn from_plane(plane: Mode7) -> Self {
        let [xx, xy, yx, yy] = plane.matrix;
        let [pivot_x, pivot_y] = plane.centre;
        Self {
            horizontal_step: [xx, yx],
            vertical_step: [xy, yy],
            pivot: [pivot_x.cast_unsigned(), pivot_y.cast_unsigned()],
        }
    }
}

#[derive(serde::Serialize)]
pub(super) struct PublishedTransform {
    horizontal_step: [i16; 2],
    vertical_step: [i16; 2],
    pivot: [Option<i16>; 2],
}

#[derive(Clone, Copy)]
pub(super) enum PlaneEdge {
    Repeat,
    Limited,
}

impl PublishedTransform {
    pub(super) fn from_plane(plane: Mode7, edge: PlaneEdge) -> Self {
        let Transform {
            horizontal_step,
            vertical_step,
            pivot: [pivot_x, pivot_y],
        } = Transform::from_plane(plane);
        let sign = i16::BITS - AFFINE_COORDINATE_BITS;
        let signed = |axis: u16| (axis.wrapping_shl(sign).cast_signed()) >> sign;
        let effective_x =
            if matches!(edge, PlaneEdge::Repeat) && horizontal_step == [AFFINE_UNIT, 0] {
                None
            } else {
                Some(signed(pivot_x))
            };
        let effective_y = if matches!(edge, PlaneEdge::Repeat) && vertical_step == [0, AFFINE_UNIT]
        {
            None
        } else {
            Some(signed(pivot_y))
        };
        Self {
            horizontal_step,
            vertical_step,
            pivot: [effective_x, effective_y],
        }
    }
}

impl PlaneEdge {
    pub(super) const fn read(plane: Mode7) -> Self {
        let game::state::video::Mode7Select(select) = plane.select;
        if select & SCREEN_OVERFLOW == 0 {
            Self::Repeat
        } else {
            Self::Limited
        }
    }
}
