use actors::vent::figures::VentFigures;
use actors::vent::puff::PUFF_FIGURES;
use enum_map::enum_map;
use render::sprite::SpriteFigure;
use types::ContactBoxOffsets;

pub fn vent_figures() -> VentFigures {
    VentFigures {
        placed: SpriteFigure::new(
            Vec::new(),
            vec![ContactBoxOffsets::try_from([0, 0, 0, 0]).unwrap()],
        )
        .unwrap(),
        placed_reactions: None,
        puffs: enum_map! { _ => [const { SpriteFigure::EMPTY }; PUFF_FIGURES] },
        puff_reactions: None,
    }
}
