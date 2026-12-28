use actors::vent::VentContent;
use actors::vent::figures::VentFigures;
use actors::vent::program::{VentPrograms, VentShow};
use actors::vent::puff::{PUFF_FIGURES, PuffFigure, VentFacing};
use enum_map::EnumMap;
use render::sprite::SpriteFigure;
use types::ContactBoxOffsets;
use types::program::Frames;

pub(crate) fn vent_figures() -> VentFigures {
    VentFigures {
        placed: SpriteFigure::new(
            Vec::new(),
            Vec::from([ContactBoxOffsets::try_from([0, 0, 0, 0]).unwrap()]),
        )
        .unwrap(),
        placed_reactions: None,
        puffs: EnumMap::from_fn(no_puffs),
        puff_reactions: None,
    }
}

pub(crate) fn vent_content() -> VentContent {
    VentContent {
        programs: VentPrograms::new(visible_vent_shows()),
        figures: vent_figures(),
    }
}

pub(crate) fn visible_vent_shows() -> EnumMap<VentFacing, [VentShow; PUFF_FIGURES]> {
    EnumMap::from_fn(visible_shows)
}

fn no_puffs(_: VentFacing) -> [SpriteFigure; PUFF_FIGURES] {
    core::array::from_fn(no_puff)
}

const fn no_puff(_: usize) -> SpriteFigure {
    SpriteFigure::EMPTY
}

fn visible_shows(_: VentFacing) -> [VentShow; PUFF_FIGURES] {
    core::array::from_fn(visible_show)
}

fn visible_show(index: usize) -> VentShow {
    VentShow {
        figure: PuffFigure::new(u8::try_from(index.strict_add(1)).unwrap()).unwrap(),
        hold: Frames::of::<3>(),
    }
}
