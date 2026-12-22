use super::*;
use crate::state::video::ForcedBlank;
use render::light::Level;
const BRIGHTNESS_BITS: u8 = 0x0F;
const MOSAIC_LAYERS: u8 = 0x0F;

fn model_layers(layers: Layers) -> Option<Set<ModelLayer>> {
    if layers.contains(Layer::Bg4) {
        return None;
    }
    Some(
        LAYERS
            .into_iter()
            .filter(|(_, ppu)| layers.contains(*ppu))
            .map(|(model, _)| model)
            .collect(),
    )
}

fn read(registers: &Registers) -> Option<DisplaySettings> {
    let (small, large) = *OBJECT_SIZES.get(usize::from(
        registers.objects.0.wrapping_shr(OBJECT_SIZE_AT),
    ))?;
    let tiles = match registers.mode.0 & TILE_SIZES {
        0 => TileSize::Small,
        TILE_SIZES => TileSize::Large,
        _ => return None,
    };
    let mosaic_layers = Layers {
        bits: u32::from(registers.mosaic.0 & MOSAIC_LAYERS),
        members: std::marker::PhantomData,
    };
    let level = Level::new(registers.brightness.0 & BRIGHTNESS_BITS)?;
    Some(DisplaySettings {
        brightness: if registers.is_forced_blank() {
            ScreenLight::Blank(level)
        } else {
            ScreenLight::Lit(level)
        },
        mode: BackgroundMode(registers.mode.0 & MODE_BITS),
        bg3: if registers.mode.0 & BG3_FRONT == 0 {
            Bg3Placement::Usual
        } else {
            Bg3Placement::Front
        },
        tiles,
        object_sizes: ObjectSizes { small, large },
        primary: model_layers(registers.main_screen)?,
        secondary: model_layers(registers.sub_screen)?,
        windows: if registers.windows != Windows::default()
            || !registers.main_window_mask.is_empty()
            || !registers.sub_window_mask.is_empty()
        {
            WindowMask::Applied
        } else {
            WindowMask::Clear
        },
        blending: if registers.colour_math
            == (ColourMath {
                fixed: registers.colour_math.fixed,
                ..ColourMath::default()
            }) {
            ColourBlending::Off
        } else {
            ColourBlending::On
        },
        scanning: if registers.settings.0 & INTERLACE == 0 {
            Scanning::Noninterlaced
        } else {
            Scanning::Interlaced
        },
        mosaic: ModelMosaic {
            size: MosaicSize::new(registers.mosaic.0.wrapping_shr(MOSAIC_SIZE_AT))?,
            layers: model_layers(mosaic_layers)?,
        },
    })
}

#[test]
fn landing_loading_encodes_the_same_profile_for_both_register_sets() {
    let mut live = Registers {
        objects: ObjectSelect(0xA0),
        mode: BgMode::AFFINE,
        mosaic: Mosaic(0x31),
        ..Registers::default()
    };
    live.mode7.select = Mode7Select(0x80);
    let mut next = Registers {
        settings: Setini(1),
        ..Registers::default()
    };
    next.main_screen.insert(Layer::Bg4);
    let [live_before, next_before] = [live, next];

    let snapshot = write_landing(&mut live, &mut next, LandingView::Loading).unwrap();
    for (registers, before, saved) in [
        (live, live_before, snapshot.live),
        (next, next_before, snapshot.next),
    ] {
        let expected = Registers {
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
            mode7: before.mode7,
            ..Registers::default()
        };
        assert_eq!(registers, expected);
        assert_eq!(read(&registers), Some(saved));
    }
}

#[test]
fn the_flight_display_round_trips() {
    let mut registers = Registers {
        forced_blank: ForcedBlank::Active,
        objects: ObjectSelect(3),
        mode: BgMode(7),
        mosaic: Mosaic(1),
        ..Registers::default()
    };
    registers.main_screen.insert(Layer::Objects);
    let settings = read(&registers).unwrap();
    let mut encoded = registers;
    write(&mut encoded, &settings).unwrap();
    assert_eq!(read(&encoded), Some(settings));
}
