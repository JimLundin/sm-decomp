use super::{
    BG3_FRONT, BackgroundMode, Bg3Placement, BgMode, ColourBlending, ColourMath, DisplaySettings,
    INTERLACE, LandingView, Layer, Layers, MODE_BITS, MOSAIC_SIZE_AT, Mode7Select, Mosaic,
    MosaicSize, OBJECT_SIZES, Registers, Scanning, ScreenLight, Set, TILE_SIZES, TileBases,
    TileSize, TilemapBase, WindowMask, Windows, register_layer, write, write_landing,
};
use crate::state::video::{self, Brightness, ForcedBlank, Mode7, ObjectSelect};
use render::light::Level;
use rooms::landing_load;
const BRIGHTNESS_BITS: u8 = 0x0F;
const MOSAIC_LAYERS: u8 = 0x0F;

fn model_layers(layers: Layers) -> Option<Set<landing_load::Layer>> {
    if layers.contains(Layer::Bg4) {
        None
    } else {
        Some(Set::from_fn(|model| layers.contains(register_layer(model))))
    }
}

const fn tile_size(mode: u8) -> Option<TileSize> {
    match mode & TILE_SIZES {
        0 => Some(TileSize::Small),
        TILE_SIZES => Some(TileSize::Large),
        _ => None,
    }
}

const fn bg3_placement(mode: u8) -> Bg3Placement {
    if mode & BG3_FRONT == 0 {
        Bg3Placement::Usual
    } else {
        Bg3Placement::Front
    }
}

const fn screen_light(registers: &Registers, level: Level) -> ScreenLight {
    if registers.is_forced_blank() {
        ScreenLight::Blank(level)
    } else {
        ScreenLight::Lit(level)
    }
}

fn window_mask(registers: &Registers) -> WindowMask {
    if registers.windows != Windows::default()
        || !registers.main_window_mask.is_empty()
        || !registers.sub_window_mask.is_empty()
    {
        WindowMask::Applied
    } else {
        WindowMask::Clear
    }
}

fn colour_blending(registers: &Registers) -> ColourBlending {
    if registers.colour_math
        == (ColourMath {
            fixed: registers.colour_math.fixed,
            ..ColourMath::default()
        })
    {
        ColourBlending::Off
    } else {
        ColourBlending::On
    }
}

fn read(registers: &Registers) -> Option<DisplaySettings> {
    let &Registers {
        objects: ObjectSelect(objects),
        mode: BgMode(mode),
        mosaic: Mosaic(mosaic),
        brightness: Brightness(brightness),
        settings: video::DisplaySettings(scanning),
        ..
    } = registers;
    let &object_sizes = OBJECT_SIZES.get(usize::from(objects.wrapping_shr(5)))?;
    let tiles = tile_size(mode)?;
    let mosaic_layers = Layers {
        bits: u32::from(mosaic & MOSAIC_LAYERS),
        members: std::marker::PhantomData,
    };
    let level = Level::new(brightness & BRIGHTNESS_BITS)?;
    Some(DisplaySettings {
        brightness: screen_light(registers, level),
        mode: BackgroundMode(mode & MODE_BITS),
        bg3: bg3_placement(mode),
        tiles,
        object_sizes,
        primary: model_layers(registers.main_screen)?,
        secondary: model_layers(registers.sub_screen)?,
        windows: window_mask(registers),
        blending: colour_blending(registers),
        scanning: if scanning & INTERLACE == 0 {
            Scanning::Noninterlaced
        } else {
            Scanning::Interlaced
        },
        mosaic: landing_load::Mosaic {
            size: MosaicSize::new(mosaic.wrapping_shr(MOSAIC_SIZE_AT))?,
            layers: model_layers(mosaic_layers)?,
        },
    })
}

fn loading_registers(mode7: Mode7) -> Registers {
    Registers {
        forced_blank: ForcedBlank::Active,
        objects: ObjectSelect(3),
        mode: BgMode::TILED,
        tilemaps: [
            TilemapBase(0x51),
            TilemapBase(0x49),
            TilemapBase(0x5a),
            TilemapBase(0),
        ],
        tile_bases: [TileBases(0), TileBases(4)],
        main_screen: [Layer::Bg1, Layer::Bg2, Layer::Bg3, Layer::Objects]
            .into_iter()
            .collect(),
        mode7,
        ..Registers::default()
    }
}

#[test]
fn landing_loading_encodes_the_same_profile_for_both_register_sets() {
    let mut live = Registers {
        objects: ObjectSelect(0xA0),
        mode: BgMode::AFFINE,
        mosaic: Mosaic(0x31),
        mode7: Mode7 {
            select: Mode7Select(0x80),
            ..Mode7::default()
        },
        ..Registers::default()
    };
    let mut next = Registers {
        settings: video::DisplaySettings(1),
        main_screen: core::iter::once(Layer::Bg4).collect(),
        ..Registers::default()
    };
    let [live_before, next_before] = [live, next];

    let snapshot = write_landing(&mut live, &mut next, LandingView::Loading).unwrap();
    for (registers, before, saved) in [
        (live, live_before, snapshot.live),
        (next, next_before, snapshot.next),
    ] {
        assert_eq!(registers, loading_registers(before.mode7));
        assert_eq!(read(&registers), Some(saved));
    }
}

#[test]
fn the_flight_display_round_trips() {
    let registers = Registers {
        forced_blank: ForcedBlank::Active,
        objects: ObjectSelect(3),
        mode: BgMode(7),
        mosaic: Mosaic(1),
        main_screen: std::iter::once(Layer::Objects).collect(),
        ..Registers::default()
    };
    let settings = read(&registers).unwrap();
    let mut encoded = registers;
    write(&mut encoded, &settings).unwrap();
    assert_eq!(read(&encoded), Some(settings));
}
