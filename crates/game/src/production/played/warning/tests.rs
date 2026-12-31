use super::{Output, publish, show_glow};
use actors::passage_fade::FadeSteps;
use actors::population::inputs::GameFrames;
use actors::warning::picture::{
    PositionedGlyph, WarningColourPair, WarningContent, WarningForeground, WarningPalette,
    heading_glow,
};
use actors::warning::state::WarningState;
use actors::warning::text::{WarningEnglishCell, WarningEnglishProgram, WarningTerminalRest};
use actors::warning::{WarningInputs, WarningTurnMode};
use data::assets::actors::{room_colours, warning_owner};
use data::assets::art::PaletteRow;
use render::{ActorOwner, ActorSet, Colour, OwnerSets, Palette, Palettes, TileSet};
use types::options::Language;
use types::program::{Frames, Program, Step, clip};
use types::{Look, Pair, Picture};

fn shade(bits: u16) -> Colour {
    Colour::new(bits).unwrap()
}

fn turn(state: WarningState, sets: &OwnerSets) -> Output {
    let cell = Pair { x: 0, y: 0 };
    let english = WarningEnglishProgram {
        cells: Program(Vec::from([
            clip::show(WarningEnglishCell::Blank(cell), Frames::ONE),
            Step::End,
        ])),
        terminal_rest: WarningTerminalRest::new(0).unwrap(),
    };
    let heading = [PositionedGlyph {
        cell,
        glyph: Look::unflipped(Picture::new(4).unwrap()),
    }];
    let owner = warning_owner(WarningPalette::HeadingText);
    let glow = heading_glow(owner, &std::array::repeat([shade(4), shade(5), shade(6)])).unwrap();
    let model = WarningContent {
        schedule: &[&[]],
        heading: &heading,
        subtitle: None,
        english: &english,
        glow: &glow,
    };
    let mut next = state;
    let effects = actors::warning::step_warning(&mut next, inputs(), &model);
    publish(next, effects, sets).unwrap()
}

fn inputs() -> WarningInputs {
    WarningInputs {
        mode: WarningTurnMode::Playing,
        finished: GameFrames(4),
        fade_steps: FadeSteps::NONE,
        language: Language::English,
        foreground: WarningForeground {
            palette_zero: WarningColourPair {
                slot_one: shade(1),
                slot_three: shade(3),
            },
            palette_one: WarningColourPair {
                slot_one: shade(7),
                slot_three: shade(9),
            },
        },
    }
}

#[test]
fn the_heading_glyph_sparse_copy_and_glow_follow_the_moved_tile_owner() {
    let mut sets = room_colours(&[]).unwrap().owner_sets;
    let ActorOwner(id) = warning_owner(WarningPalette::HeadingText);
    let named = sets.actors_by_number.get_mut(usize::from(id)).unwrap();
    let _ = named.replace(ActorSet::Tile(TileSet::new(3).unwrap()));
    let mut palette = Palettes::BLACK;
    palette.current.lay_from(50, &[shade(2)]);
    let copy = turn(WarningState::ready(), &sets);
    let glyph = copy.text.first().unwrap().glyph.unwrap();
    assert_eq!(glyph.palette, PaletteRow(3));
    show_glow(&copy, &sets, &mut palette).unwrap();
    let mut expected = Palette::BLACK;
    expected.lay_from(49, &[shade(1), shade(2), shade(3)]);
    expected.lay_from(81, &[shade(7), Colour::BLACK, shade(9)]);
    assert_eq!(palette.current, expected);
    let pulse = turn(copy.state, &sets);
    show_glow(&pulse, &sets, &mut palette).unwrap();
    expected.lay_from(49, &[shade(4), shade(5), shade(6)]);
    assert_eq!(palette.current, expected);
    assert_eq!(palette.target, Palette::BLACK);
}
