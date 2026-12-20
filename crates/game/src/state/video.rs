use data::assets::art::Cell;
use data::assets::samus::TilesId;
use data::assets::samus::body::StandingStripId;
pub use data::dma::BusAddress;
pub use data::dma::{GraphicsRef, RomWords};
use serde::{Deserialize, Serialize};

use super::video_flags::{Flag, FlagSet};
use crate::production::sprite_budget::NO_SLOTS;

pub const VRAM_WORDS: usize = 0x8000;
pub const CGRAM_COLOURS: usize = 256;
pub const OAM_SPRITES: usize = 128;
pub const OAM_HIGH_BYTES: usize = OAM_SPRITES / 4;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CgramWord(pub u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VramWord(pub u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OamEntry {
    pub x: u8,
    pub y: u8,
    pub tile: u8,
    pub attributes: u8,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oam {
    #[serde(with = "serde_big_array::BigArray")]
    pub low: [OamEntry; OAM_SPRITES],
    pub high: [u8; OAM_HIGH_BYTES],
}

impl Default for Oam {
    fn default() -> Self {
        Self {
            low: [OamEntry::default(); OAM_SPRITES],
            high: [0; OAM_HIGH_BYTES],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct VideoMemory {
    pub vram: Vec<u16>,
    #[serde(with = "serde_big_array::BigArray")]
    pub cgram: [CgramWord; CGRAM_COLOURS],
    pub oam: Oam,
}

impl Default for VideoMemory {
    fn default() -> Self {
        Self {
            vram: vec![0; VRAM_WORDS],
            cgram: [CgramWord::default(); CGRAM_COLOURS],
            oam: Oam::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Bg1,
    Bg2,
    Bg3,
    Bg4,
    Objects,
}

impl Flag for Layer {
    fn bit(self) -> u32 {
        let place = match self {
            Self::Bg1 => 0,
            Self::Bg2 => 1,
            Self::Bg3 => 2,
            Self::Bg4 => 3,
            Self::Objects => 4,
        };
        1 << place
    }
}

pub type Layers = FlagSet<Layer>;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scroll {
    pub x: u16,
    pub y: u16,
}

impl Scroll {
    pub(crate) const fn pixels(self) -> types::Pair<types::Px> {
        types::Pair {
            x: core::num::Wrapping(self.x),
            y: core::num::Wrapping(self.y),
        }
    }

    pub(crate) const fn from_pixels(pixels: types::Pair<types::Px>) -> Self {
        Self {
            x: pixels.x.0,
            y: pixels.y.0,
        }
    }

    pub(crate) const fn latched(self) -> Self {
        Self {
            x: self.x & SCROLL_BITS,
            y: self.y & SCROLL_BITS,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Brightness(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool", into = "bool")]
pub enum ForcedBlank {
    #[default]
    Inactive,
    Active,
}

types::stored_choice!(ForcedBlank, false => Inactive, true => Active);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    pub forced_blank: ForcedBlank,
    pub brightness: Brightness,
    pub objects: ObjectSelect,
    pub mode: BgMode,
    pub mosaic: Mosaic,
    pub tilemaps: [TilemapBase; BACKGROUNDS],
    pub tile_bases: [TileBases; BACKGROUNDS / 2],
    pub scroll: [Scroll; BACKGROUNDS],
    pub mode7: Mode7,
    pub windows: Windows,
    pub main_screen: Layers,
    pub sub_screen: Layers,
    pub main_window_mask: Layers,
    pub sub_window_mask: Layers,
    pub colour_math: ColourMath,
    pub settings: DisplaySettings,
}

impl Registers {
    #[must_use]
    pub const fn is_forced_blank(&self) -> bool {
        matches!(self.forced_blank, ForcedBlank::Active)
    }

    pub(crate) const fn set_gameplay_tile_layout(&mut self) {
        self.objects = ObjectSelect(3);
        self.tilemaps = [
            TilemapBase(0x51),
            TilemapBase(0x49),
            TilemapBase(0x5a),
            TilemapBase(0),
        ];
        self.tile_bases = [TileBases(0), TileBases(4)];
    }
}

pub const BACKGROUNDS: usize = 4;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectSelect(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BgMode(pub u8);

impl BgMode {
    pub const TILED: Self = Self(9);
    pub const AFFINE: Self = Self(7);

    #[must_use]
    pub const fn is_mode7(self) -> bool {
        self.0 & 0x07 == 7
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mosaic(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TilemapBase(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileBases(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplaySettings(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mode7 {
    pub select: Mode7Select,
    pub matrix: [i16; 4],
    pub centre: [i16; 2],
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mode7Select(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowSettings(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Windows {
    pub select: [WindowSettings; 3],
    pub edges: [u8; 4],
    pub background_logic: WindowSettings,
    pub object_logic: WindowSettings,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourMath {
    pub select: ColourMathSelect,
    pub layers: ColourMathLayers,
    pub fixed: FixedColour,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourMathSelect(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourMathLayers(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedColour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColourWrite(pub u8);

const COLOUR_INTENSITY: u8 = 0x1F;
const COLOUR_SELECTS: [u8; 3] = [0x20, 0x40, 0x80];

impl ColourWrite {
    const fn component(self, select: u8, old: u8) -> u8 {
        if self.0 & select == 0 {
            old
        } else {
            self.0 & COLOUR_INTENSITY
        }
    }
}

impl FixedColour {
    #[must_use]
    pub const fn with(self, write: ColourWrite) -> Self {
        let [red, green, blue] = COLOUR_SELECTS;
        Self {
            red: write.component(red, self.red),
            green: write.component(green, self.green),
            blue: write.component(blue, self.blue),
        }
    }
}

pub const SCROLL_BITS: u16 = 0x03FF;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DmaDirection {
    #[default]
    ToRegister,
    FromRegister,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DmaAddressStep {
    #[default]
    Increment,
    Fixed,
    Decrement,
    FixedAgain,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DmaPattern {
    #[default]
    OneRegister,
    TwoRegisters,
    WriteTwice,
    TwoRegistersTwice,
    FourRegisters,
    TwoRegistersMirror,
    WriteTwiceMirror,
    TwoRegistersTwiceMirror,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool", into = "bool")]
pub enum HdmaAddressing {
    #[default]
    Direct,
    Indirect,
}

types::stored_choice!(HdmaAddressing, false => Direct, true => Indirect);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool", into = "bool")]
pub enum DmaUnusedBit {
    #[default]
    Clear,
    Set,
}

types::stored_choice!(DmaUnusedBit, false => Clear, true => Set);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DmaControl {
    pub direction: DmaDirection,
    pub indirect: HdmaAddressing,
    pub unused: DmaUnusedBit,
    pub step: DmaAddressStep,
    pub pattern: DmaPattern,
}

impl DmaControl {
    pub const TO_ONE_REGISTER: Self = Self::to_register(DmaPattern::OneRegister);
    pub const TO_TWO_REGISTERS: Self = Self::to_register(DmaPattern::TwoRegisters);
    pub const HDMA_INDIRECT_WRITE_TWICE: Self = Self {
        indirect: HdmaAddressing::Indirect,
        ..Self::to_register(DmaPattern::WriteTwice)
    };

    const fn to_register(pattern: DmaPattern) -> Self {
        Self {
            direction: DmaDirection::ToRegister,
            indirect: HdmaAddressing::Direct,
            unused: DmaUnusedBit::Clear,
            step: DmaAddressStep::Increment,
            pattern,
        }
    }

    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        Self {
            direction: if byte & 0x80 == 0 {
                DmaDirection::ToRegister
            } else {
                DmaDirection::FromRegister
            },
            indirect: if byte & 0x40 == 0 {
                HdmaAddressing::Direct
            } else {
                HdmaAddressing::Indirect
            },
            unused: if byte & 0x20 == 0 {
                DmaUnusedBit::Clear
            } else {
                DmaUnusedBit::Set
            },
            step: match (byte >> 3) & 0b11 {
                0 => DmaAddressStep::Increment,
                1 => DmaAddressStep::Fixed,
                2 => DmaAddressStep::Decrement,
                _ => DmaAddressStep::FixedAgain,
            },
            pattern: match byte & 0b111 {
                0 => DmaPattern::OneRegister,
                1 => DmaPattern::TwoRegisters,
                2 => DmaPattern::WriteTwice,
                3 => DmaPattern::TwoRegistersTwice,
                4 => DmaPattern::FourRegisters,
                5 => DmaPattern::TwoRegistersMirror,
                6 => DmaPattern::WriteTwiceMirror,
                _ => DmaPattern::TwoRegistersTwiceMirror,
            },
        }
    }

    #[must_use]
    pub const fn to_byte(self) -> u8 {
        let direction = match self.direction {
            DmaDirection::ToRegister => 0,
            DmaDirection::FromRegister => 0x80,
        };
        let step = match self.step {
            DmaAddressStep::Increment => 0,
            DmaAddressStep::Fixed => 1,
            DmaAddressStep::Decrement => 2,
            DmaAddressStep::FixedAgain => 3,
        };
        let pattern = match self.pattern {
            DmaPattern::OneRegister => 0,
            DmaPattern::TwoRegisters => 1,
            DmaPattern::WriteTwice => 2,
            DmaPattern::TwoRegistersTwice => 3,
            DmaPattern::FourRegisters => 4,
            DmaPattern::TwoRegistersMirror => 5,
            DmaPattern::WriteTwiceMirror => 6,
            DmaPattern::TwoRegistersTwiceMirror => 7,
        };
        let indirect = match self.indirect {
            HdmaAddressing::Direct => 0,
            HdmaAddressing::Indirect => 0x40,
        };
        let unused = match self.unused {
            DmaUnusedBit::Clear => 0,
            DmaUnusedBit::Set => 0x20,
        };
        direction | indirect | unused | (step << 3) | pattern
    }
}

impl From<u8> for DmaControl {
    fn from(byte: u8) -> Self {
        Self::from_byte(byte)
    }
}

impl From<DmaControl> for u8 {
    fn from(control: DmaControl) -> Self {
        control.to_byte()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BBusRegister {
    OamData,
    Bg3VerticalScroll,
    VramData,
    ColourData,
    VramDataRead,
    Other(u8),
}

impl BBusRegister {
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0x04 => Self::OamData,
            0x12 => Self::Bg3VerticalScroll,
            0x18 => Self::VramData,
            0x22 => Self::ColourData,
            0x39 => Self::VramDataRead,
            other => Self::Other(other),
        }
    }

    #[must_use]
    pub const fn to_byte(self) -> u8 {
        match self {
            Self::OamData => 0x04,
            Self::Bg3VerticalScroll => 0x12,
            Self::VramData => 0x18,
            Self::ColourData => 0x22,
            Self::VramDataRead => 0x39,
            Self::Other(byte) => byte,
        }
    }
}

impl Default for BBusRegister {
    fn default() -> Self {
        Self::from_byte(0)
    }
}

impl From<u8> for BBusRegister {
    fn from(byte: u8) -> Self {
        Self::from_byte(byte)
    }
}

impl From<BBusRegister> for u8 {
    fn from(register: BBusRegister) -> Self {
        register.to_byte()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DmaChannel {
    pub control: DmaControl,
    pub destination: BBusRegister,
    pub source: u16,
    pub source_bank: u8,
    pub count: u16,
    pub indirect_bank: u8,
    pub table: u16,
    pub line_counter: u8,
}

impl DmaChannel {
    pub const AT_POWER_ON: Self = Self {
        control: DmaControl::from_byte(u8::MAX),
        destination: BBusRegister::from_byte(u8::MAX),
        source: u16::MAX,
        source_bank: u8::MAX,
        count: u16::MAX,
        indirect_bank: u8::MAX,
        table: u16::MAX,
        line_counter: u8::MAX,
    };

    pub fn clear_room_effect(&mut self) {
        *self = Self {
            control: DmaControl::TO_ONE_REGISTER,
            destination: BBusRegister::Other(0x13),
            indirect_bank: self.indirect_bank,
            line_counter: self.line_counter,
            ..Self::default()
        };
    }

    #[must_use]
    pub const fn restart_indirect_hdma(
        &mut self,
        header: data::assets::countdown::IndirectHdmaStart,
    ) -> bool {
        if !matches!(self.control.indirect, HdmaAddressing::Indirect)
            || self.source != header.source.offset
            || self.source_bank != header.source.bank
            || header.lines == 0
        {
            return false;
        }
        self.count = header.indirect_address;
        self.table = self.source.wrapping_add(3);
        self.line_counter = header.lines;
        true
    }
}

pub const DMA_CHANNELS: usize = 8;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum VramSource {
    Words { from: BusAddress, words: Vec<u16> },
    Content(RomWords),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StandingStrips {
    pub upper_first: Option<StandingStripId>,
    pub upper_second: Option<StandingStripId>,
    pub lower_first: Option<StandingStripId>,
    pub lower_second: Option<StandingStripId>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SamusTileUploads {
    pub top: Option<TilesId>,
    pub bottom: Option<TilesId>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TilemapPart {
    pub to: VramWord,
    pub bytes: u16,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UploadRequests(pub u16);

impl UploadRequests {
    #[must_use]
    pub const fn requested(self) -> Self {
        Self(self.0.wrapping_add(1))
    }

    #[must_use]
    pub const fn pending(self) -> bool {
        self.0 & 0x00FF != 0
    }

    #[must_use]
    pub const fn served(self) -> Self {
        Self(self.0 & 0xFF00)
    }
}

pub const COLUMN_WORDS: usize = 32;
pub const ROW_WORDS: usize = 34;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColumnUpload {
    pub left: [Cell; COLUMN_WORDS],
    pub right: [Cell; COLUMN_WORDS],
    pub first: TilemapPart,
    pub wrapped: TilemapPart,
    pub requests: UploadRequests,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowUpload {
    #[serde(with = "serde_big_array::BigArray")]
    pub top: [Cell; ROW_WORDS],
    #[serde(with = "serde_big_array::BigArray")]
    pub bottom: [Cell; ROW_WORDS],
    pub first: TilemapPart,
    pub wrapped: TilemapPart,
    pub requests: UploadRequests,
}

impl Default for RowUpload {
    fn default() -> Self {
        Self {
            top: [Cell::default(); ROW_WORDS],
            bottom: [Cell::default(); ROW_WORDS],
            first: TilemapPart::default(),
            wrapped: TilemapPart::default(),
            requests: UploadRequests::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayerUploads {
    pub column: ColumnUpload,
    pub row: RowUpload,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelUploads {
    pub bg1: LayerUploads,
    pub bg2: LayerUploads,
}

impl Default for VramSource {
    fn default() -> Self {
        Self::Words {
            from: BusAddress::default(),
            words: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VramStep {
    #[default]
    Row,
    Column,
}

impl VramStep {
    #[must_use]
    pub const fn words(self) -> usize {
        match self {
            Self::Row => 1,
            Self::Column => 32,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct VramTransfer {
    pub to: VramWord,
    pub step: VramStep,
    pub source: VramSource,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NmiBatch {
    pub registers: Registers,
    pub fixed_colour: [ColourWrite; 3],
    pub oam: Oam,
    #[serde(deserialize_with = "restore_sprite_cursor")]
    pub sprites: render::budget::SlotsUsed,
    #[serde(with = "serde_big_array::BigArray")]
    pub cgram: [CgramWord; CGRAM_COLOURS],
    pub vram: Vec<VramTransfer>,
    pub samus_tiles: SamusTileUploads,
    pub standing_strips: StandingStrips,
    pub level: LevelUploads,
}

fn restore_sprite_cursor<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> Result<render::budget::SlotsUsed, D::Error> {
    use render::budget::{Rules, SlotsUsed};
    let stored = SlotsUsed::deserialize(reader)?;
    SlotsUsed::restore(Rules::REFERENCE, stored.0)
        .map_err(|_| serde::de::Error::custom("sprite cursor beyond the physical table's reach"))
}

impl Default for NmiBatch {
    fn default() -> Self {
        Self {
            registers: Registers::default(),
            fixed_colour: [ColourWrite::default(); 3],
            oam: Oam::default(),
            sprites: NO_SLOTS,
            cgram: [CgramWord::default(); CGRAM_COLOURS],
            vram: Vec::new(),
            samus_tiles: SamusTileUploads::default(),
            standing_strips: StandingStrips::default(),
            level: LevelUploads::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool", into = "bool")]
pub enum NmiRequest {
    #[default]
    Idle,
    Requested,
}

impl From<bool> for NmiRequest {
    fn from(value: bool) -> Self {
        if value { Self::Requested } else { Self::Idle }
    }
}

impl From<NmiRequest> for bool {
    fn from(value: NmiRequest) -> Self {
        matches!(value, NmiRequest::Requested)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Video {
    pub memory: VideoMemory,
    pub committed: Registers,
    pub published: Registers,
    dma: [DmaChannel; DMA_CHANNELS],
    pub batch: NmiBatch,
    pub nmi_requested: NmiRequest,
}

impl Video {
    pub(crate) const fn has_valid_image(video: Option<&Self>) -> bool {
        matches!(video, Some(image) if image.valid_image())
    }

    #[must_use]
    pub(crate) const fn valid_image(&self) -> bool {
        self.memory.vram.len() == VRAM_WORDS && self.batch.valid_cursor()
    }

    #[must_use]
    pub const fn dma(&self) -> &[DmaChannel; DMA_CHANNELS] {
        &self.dma
    }

    pub(crate) const fn dma_mut(&mut self) -> &mut [DmaChannel; DMA_CHANNELS] {
        &mut self.dma
    }

    pub(crate) const fn dma_parts(
        &mut self,
    ) -> (
        &mut [DmaChannel; DMA_CHANNELS],
        &mut VideoMemory,
        &mut NmiBatch,
    ) {
        (&mut self.dma, &mut self.memory, &mut self.batch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ShaftRaster {
    Pending,
    Installed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RoomEffects {
    Uninitialized,
    Initialized,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub(crate) enum Sprites {
    #[default]
    Published,
    Pending,
}

types::stored_choice!(Sprites, false => Published, true => Pending);

impl ShaftRaster {
    pub(crate) const fn installed(self) -> bool {
        matches!(self, Self::Installed)
    }
}

impl RoomEffects {
    pub(crate) const fn initialized(self) -> bool {
        matches!(self, Self::Initialized)
    }
}
