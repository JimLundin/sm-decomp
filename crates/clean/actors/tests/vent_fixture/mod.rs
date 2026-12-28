use actors::vent::VentContent;
use actors::vent::figures::VentFigures;
use actors::vent::program::{VentPrograms, VentShow};
use actors::vent::puff::{PUFF_FIGURES, PuffFigure, VentFacing};
use enum_map::{EnumMap, enum_map};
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
        puffs: enum_map! { _ => [const { SpriteFigure::EMPTY }; PUFF_FIGURES] },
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
    let shows = std::array::from_fn(visible_show);
    enum_map! { _ => shows }
}

fn visible_show(index: usize) -> VentShow {
    VentShow {
        figure: PuffFigure::new(u8::try_from(index.strict_add(1)).unwrap()).unwrap(),
        hold: Frames::of::<3>(),
    }
}
