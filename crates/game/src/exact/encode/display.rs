use crate::state::video::{
    BgMode, ColourMath, DisplaySettings as Setini, Layer, Layers, Mosaic, ObjectSelect, Registers,
    Windows,
};
use render::light::{Level, ScreenLight};
use rooms::landing_load::{
    BackgroundMode, Bg3Placement, ColourBlending, DisplaySettings, Layer as ModelLayer,
    Mosaic as ModelMosaic, MosaicSize, ObjectSizes, Scanning, TileSize, WindowMask,
};
use types::Set;

const MODE_BITS: u8 = 0x07;
const BG3_FRONT: u8 = 0x08;
const TILE_SIZES: u8 = 0xF0;
const BRIGHTNESS_BITS: u8 = 0x0F;
const OBJECT_SIZE_AT: u32 = 5;
const OBJECT_BASES: u8 = 0x1F;
const MOSAIC_SIZE_AT: u32 = 4;
const MOSAIC_LAYERS: u8 = 0x0F;
const INTERLACE: u8 = 0x01;

const OBJECT_SIZES: [(u8, u8); 6] = [(8, 16), (8, 32), (8, 64), (16, 32), (16, 64), (32, 64)];

const LAYERS: [(ModelLayer, Layer); 4] = [
    (ModelLayer::Bg1, Layer::Bg1),
    (ModelLayer::Bg2, Layer::Bg2),
    (ModelLayer::Bg3, Layer::Bg3),
    (ModelLayer::Objects, Layer::Objects),
];

fn layers(set: Set<ModelLayer>) -> Layers {
    LAYERS
        .into_iter()
        .filter(|(model, _)| set[*model])
        .map(|(_, ppu)| ppu)
        .collect()
}

fn model_layers(layers: Layers) -> Option<Set<ModelLayer>> {
    if layers.contains(Layer::Bg4) {
        return None;
    }
    Some(
        LAYERS
            .into_iter()
            .map(|(model, ppu)| (model, layers.contains(ppu)))
            .collect(),
    )
}

#[must_use]
pub fn write(registers: &mut Registers, settings: &DisplaySettings) -> Option<()> {
    let ObjectSizes { small, large } = settings.object_sizes;
    let size = OBJECT_SIZES
        .iter()
        .position(|&sizes| sizes == (small, large))
        .and_then(|size| u8::try_from(size).ok())?;
    if settings.mode.0 > MODE_BITS
        || settings.windows == WindowMask::Applied
        || settings.blending == ColourBlending::On
        || settings.mosaic.layers[ModelLayer::Objects]
    {
        return None;
    }
    let mut mosaic_layers = settings.mosaic.layers;
    mosaic_layers[ModelLayer::Objects] = false;
    let mosaic = settings.mosaic.size.get().wrapping_shl(MOSAIC_SIZE_AT)
        | u8::try_from(layers(mosaic_layers).bits).ok()?;
    *registers = Registers {
        mode: BgMode(
            settings.mode.0
                | match settings.bg3 {
                    Bg3Placement::Front => BG3_FRONT,
                    Bg3Placement::Usual => 0,
                }
                | match settings.tiles {
                    TileSize::Large => TILE_SIZES,
                    TileSize::Small => 0,
                },
        ),
        mosaic: Mosaic(mosaic),
        windows: Windows::default(),
        main_screen: layers(settings.primary),
        sub_screen: layers(settings.secondary),
        main_window_mask: Layers::default(),
        sub_window_mask: Layers::default(),
        colour_math: ColourMath {
            fixed: registers.colour_math.fixed,
            ..ColourMath::default()
        },
        settings: Setini(match settings.scanning {
            Scanning::Interlaced => INTERLACE,
            Scanning::Noninterlaced => 0,
        }),
        ..*registers
    };
    super::light::write(registers, settings.brightness);
    registers.set_gameplay_tile_layout();
    registers.objects =
        ObjectSelect((registers.objects.0 & OBJECT_BASES) | size.wrapping_shl(OBJECT_SIZE_AT));
    Some(())
}

#[must_use]
pub fn read(registers: &Registers) -> Option<DisplaySettings> {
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
        windows: (registers.windows != Windows::default()
            || !registers.main_window_mask.is_empty()
            || !registers.sub_window_mask.is_empty())
        .into(),
        blending: (registers.colour_math
            != ColourMath {
                fixed: registers.colour_math.fixed,
                ..ColourMath::default()
            })
        .into(),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoControl {
    Carried,
    Loading,
}

impl VideoControl {
    #[must_use]
    pub const fn auto_read(self) -> bool {
        matches!(self, Self::Loading)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flight_display_round_trips() {
        let mut registers = Registers {
            forced_blank: true.into(),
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
}
