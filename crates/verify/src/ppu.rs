use game::state::video::{
    BgMode, Brightness, ColourMath, ColourMathLayers, ColourMathSelect, DisplaySettings,
    FixedColour, ForcedBlank, Layers, Mode7, Mode7Select, Mosaic, ObjectSelect, Registers, Scroll,
    TileBases, TilemapBase, WindowSettings, Windows,
};
use oracle_record::PpuRegisters;

pub(crate) fn registers(ppu: &PpuRegisters) -> Registers {
    let [tm, ts, tmw, tsw] = ppu.screens;
    let layer = |bits| Layers {
        bits: u32::from(bits),
        ..Layers::default()
    };
    Registers {
        forced_blank: if ppu.inidisp & 0x80 == 0 {
            ForcedBlank::Inactive
        } else {
            ForcedBlank::Active
        },
        brightness: Brightness(ppu.inidisp & 15),
        objects: ObjectSelect(ppu.obsel),
        mode: BgMode(ppu.bgmode),
        mosaic: Mosaic(ppu.mosaic),
        tilemaps: ppu.bg_sc.map(TilemapBase),
        tile_bases: [TileBases(ppu.bg12nba), TileBases(ppu.bg34nba)],
        scroll: ppu.bg_scroll.map(|[x, y]| Scroll { x, y }),
        mode7: mode7(ppu),
        windows: windows(ppu),
        main_screen: layer(tm),
        sub_screen: layer(ts),
        main_window_mask: layer(tmw),
        sub_window_mask: layer(tsw),
        colour_math: colour_math(ppu),
        settings: DisplaySettings(ppu.setini),
    }
}

const fn mode7(ppu: &PpuRegisters) -> Mode7 {
    let [aa, ab, ba, bb, centre_x, centre_y] = ppu.m7;
    Mode7 {
        select: Mode7Select(ppu.m7sel),
        matrix: [aa, ab, ba, bb],
        centre: [centre_x, centre_y],
    }
}

fn windows(ppu: &PpuRegisters) -> Windows {
    Windows {
        select: ppu.window_select.map(WindowSettings),
        edges: ppu.window_positions,
        background_logic: WindowSettings(ppu.wbglog),
        object_logic: WindowSettings(ppu.wobjlog),
    }
}

const fn colour_math(ppu: &PpuRegisters) -> ColourMath {
    let [red, green, blue] = ppu.fixed_color;
    ColourMath {
        select: ColourMathSelect(ppu.cgwsel),
        layers: ColourMathLayers(ppu.cgadsub),
        fixed: FixedColour { red, green, blue },
    }
}
