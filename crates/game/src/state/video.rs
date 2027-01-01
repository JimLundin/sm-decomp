use core::ops::Range;
use data::assets::art::Cell;
use data::assets::samus::TilesId;
use data::assets::samus::body::StandingStripId;
use serde::{Deserialize, Serialize};

use super::video_flags::FlagSet;
use render::budget::{Cursor, Rules};

pub const VRAM_WORDS: usize = 0x8000;
pub const CGRAM_COLOURS: usize = 256;
pub const OAM_SPRITES: usize = 128;
pub const OAM_HIGH_BYTES: usize = OAM_SPRITES / 4;
pub(crate) const SAMUS_TILE_HALVES: usize = 2;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CgramWord(pub u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VramWord(pub u16);

impl CgramWord {
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }
}

impl VramWord {
    #[must_use]
    pub const fn address(self) -> u16 {
        self.0
    }

    pub(crate) fn checked_span(self, words: usize) -> Option<Range<usize>> {
        let Self(address) = self;
        let start = usize::from(address);
        Some(start..start.checked_add(words)?)
    }

    pub(crate) const fn wrapping_offset(self, words: u16) -> Self {
        Self(types::bounded::add_words(self.0, words).value.get())
    }
}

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
    pub low: [OamEntry; 128],
    pub high: [u8; OAM_HIGH_BYTES],
}

impl Default for Oam {
    fn default() -> Self {
        Self {
            low: std::array::repeat(OamEntry::default()),
            high: [0; OAM_HIGH_BYTES],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(try_from = "Vec<u16>")]
pub struct Vram(Vec<u16>);

impl Vram {
    #[must_use]
    pub const fn as_slice(&self) -> &[u16] {
        self.0.as_slice()
    }

    pub const fn as_mut_slice(&mut self) -> &mut [u16] {
        self.0.as_mut_slice()
    }

    #[cfg(test)]
    pub fn write_word(&mut self, at: usize, word: u16) {
        self.0
            .get_mut(at..=at)
            .expect("test VRAM word in range")
            .fill(word);
    }

    #[cfg(test)]
    pub fn fill_words(&mut self, words: core::ops::Range<usize>, word: u16) {
        self.0
            .get_mut(words)
            .expect("test VRAM words in range")
            .fill(word);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VramError {
    #[error("VRAM has the wrong word count")]
    WordCount,
}

impl TryFrom<Vec<u16>> for Vram {
    type Error = VramError;

    fn try_from(words: Vec<u16>) -> Result<Self, Self::Error> {
        if words.len() == VRAM_WORDS {
            Ok(Self(words))
        } else {
            Err(VramError::WordCount)
        }
    }
}

impl Default for Vram {
    fn default() -> Self {
        Self(Vec::from_iter(std::iter::repeat_n(0, VRAM_WORDS)))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct VideoMemory {
    pub vram: Vram,
    #[serde(with = "serde_big_array::BigArray")]
    pub cgram: [CgramWord; 256],
    pub oam: Oam,
}

impl VideoMemory {
    pub const fn show_oam(&mut self, oam: Oam) {
        self.oam = oam;
    }

    pub fn fill_vram(&mut self, vram: Vram) {
        self.vram = vram;
    }

    pub const fn show_colours(&mut self, cgram: [CgramWord; CGRAM_COLOURS]) {
        self.cgram = cgram;
    }
}

impl Default for VideoMemory {
    fn default() -> Self {
        Self {
            vram: Vram::default(),
            cgram: std::array::repeat(CgramWord::default()),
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

impl Layer {
    #[must_use]
    pub const fn bit(self) -> u32 {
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
    #[cfg(test)]
    pub(crate) const fn pixels(self) -> types::Pair<types::Px> {
        types::Pair {
            x: core::num::Wrapping(self.x),
            y: core::num::Wrapping(self.y),
        }
    }

    pub(crate) const fn from_pixels(
        types::Pair {
            x: core::num::Wrapping(x),
            y: core::num::Wrapping(y),
        }: types::Pair<types::Px>,
    ) -> Self {
        Self { x, y }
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
pub enum ForcedBlank {
    #[default]
    Inactive,
    Active,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registers {
    pub forced_blank: ForcedBlank,
    pub brightness: Brightness,
    pub objects: ObjectSelect,
    pub mode: BgMode,
    pub mosaic: Mosaic,
    pub tilemaps: [TilemapBase; BACKGROUNDS],
    pub tile_bases: [TileBases; TILE_BASE_REGISTERS],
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
    pub const fn set_objects(&mut self, objects: ObjectSelect) {
        self.objects = objects;
    }

    pub const fn set_front_scroll(&mut self, front: Scroll) {
        let [_, back, third, fourth] = self.scroll;
        self.scroll = [front, back, third, fourth];
    }

    pub const fn set_back_scroll(&mut self, back: Scroll) {
        let [front, _, third, fourth] = self.scroll;
        self.scroll = [front, back, third, fourth];
    }

    #[must_use]
    pub const fn is_forced_blank(&self) -> bool {
        matches!(self.forced_blank, ForcedBlank::Active)
    }

    pub(crate) const fn set_tile_layout(&mut self) {
        let Self {
            objects,
            tilemaps,
            tile_bases,
            ..
        } = self.gameplay_tile_layout(0);
        self.objects = objects;
        self.tilemaps = tilemaps;
        self.tile_bases = tile_bases;
    }

    pub(crate) const fn gameplay_tile_layout(self, object_size: u8) -> Self {
        Self {
            objects: ObjectSelect::standard(object_size),
            tilemaps: [
                TilemapBase(0x51),
                TilemapBase(0x49),
                TilemapBase(0x5a),
                TilemapBase(0),
            ],
            tile_bases: [TileBases(0), TileBases(4)],
            ..self
        }
    }
}

const OBJECT_SIZE_AT: u32 = 5;
pub const BACKGROUNDS: usize = 4;
const TILE_BASE_REGISTERS: usize = BACKGROUNDS / 2;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectSelect(pub u8);

impl ObjectSelect {
    pub(crate) const fn standard(size: u8) -> Self {
        Self(3 | size.wrapping_shl(OBJECT_SIZE_AT))
    }
}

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

pub(crate) enum ColourCoverage {
    None,
    Partial,
    All,
}

impl ColourWrite {
    pub(crate) const CLEAR: [Self; 3] = {
        let [red, green, blue] = COLOUR_SELECTS;
        [Self(red), Self(green), Self(blue)]
    };

    pub(crate) const fn rgb(colour: FixedColour) -> [Self; 3] {
        let [red, green, blue] = COLOUR_SELECTS;
        [
            Self(red | colour.red),
            Self(green | colour.green),
            Self(blue | colour.blue),
        ]
    }

    pub(crate) fn coverage(writes: [Self; 3]) -> ColourCoverage {
        let selected = writes.into_iter().fold(0, |mask, Self(bits)| mask | bits);
        let [red, green, blue] = COLOUR_SELECTS;
        let all = red | green | blue;
        match selected & all {
            0 => ColourCoverage::None,
            covered if covered == all => ColourCoverage::All,
            _ => ColourCoverage::Partial,
        }
    }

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
        Self(types::bounded::add_words(self.0, 1).value.get())
    }

    #[must_use]
    pub const fn is_pending(self) -> bool {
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
    pub top: [Cell; 34],
    #[serde(with = "serde_big_array::BigArray")]
    pub bottom: [Cell; 34],
    pub first: TilemapPart,
    pub wrapped: TilemapPart,
    pub requests: UploadRequests,
}

impl Default for RowUpload {
    fn default() -> Self {
        Self {
            top: std::array::repeat(Cell::default()),
            bottom: std::array::repeat(Cell::default()),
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

impl LayerUploads {
    pub(crate) const fn stage_column(&mut self, &column: &ColumnUpload) {
        self.column = column;
    }

    pub(crate) const fn stage_row(&mut self, &row: &RowUpload) {
        self.row = row;
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LevelUploads {
    pub bg1: LayerUploads,
    pub bg2: LayerUploads,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum VramStep {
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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct VramTransfer {
    pub to: VramWord,
    pub step: VramStep,
    pub words: Vec<u16>,
}

impl Default for VramTransfer {
    fn default() -> Self {
        Self {
            to: VramWord::default(),
            step: VramStep::Row,
            words: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct NmiBatch {
    pub registers: Registers,
    pub fixed_colour: [ColourWrite; 3],
    pub oam: Oam,
    pub sprites: Cursor,
    #[serde(with = "serde_big_array::BigArray")]
    pub cgram: [CgramWord; 256],
    pub vram: Vec<VramTransfer>,
    pub samus_tiles: SamusTileUploads,
    pub standing_strips: StandingStrips,
    pub level: LevelUploads,
}

impl Default for NmiBatch {
    fn default() -> Self {
        Self {
            registers: Registers::default(),
            fixed_colour: std::array::repeat(ColourWrite::default()),
            oam: Oam::default(),
            sprites: Cursor::start(Rules::REFERENCE),
            cgram: std::array::repeat(CgramWord::default()),
            vram: Vec::new(),
            samus_tiles: SamusTileUploads::default(),
            standing_strips: StandingStrips::default(),
            level: LevelUploads::default(),
        }
    }
}

impl NmiBatch {
    pub(crate) fn stage_cgram(&mut self, cgram: &[CgramWord; CGRAM_COLOURS]) {
        self.cgram.clone_from(cgram);
    }

    pub(crate) fn begin_frame(&self) -> Self {
        Self {
            oam: Oam {
                low: self.oam.low,
                high: [0; OAM_HIGH_BYTES],
            },
            sprites: Cursor::start(self.sprites.rules()),
            standing_strips: self.standing_strips,
            ..Self::default()
        }
    }

    pub(crate) const fn stage_level(&mut self, &level: &LevelUploads) {
        self.level = level;
    }

    pub const fn stage_oam(&mut self, &oam: &Oam) {
        self.oam = oam;
    }

    pub const fn queue_samus_tiles(&mut self, uploads: SamusTileUploads) {
        self.samus_tiles = uploads;
    }

    pub const fn replace_registers(&mut self, registers: Registers) {
        self.registers = registers;
    }

    pub const fn queue_fixed_colour(&mut self, writes: [ColourWrite; 3]) {
        self.fixed_colour = writes;
    }

    pub const fn queue_standing_strips(&mut self, strips: StandingStrips) {
        self.standing_strips = strips;
    }

    pub(crate) const fn begin_sprite_table(&mut self, rules: Rules) {
        self.sprites = Cursor::start(rules);
    }

    pub fn reserve_sprites(
        &mut self,
        used: render::budget::SlotsUsed,
    ) -> Result<(), crate::production::sprite_budget::Refusal> {
        self.sprites = Cursor::restore(self.sprites.rules(), used.count())
            .map_err(|_| crate::production::sprite_budget::Refusal::InvalidCursor)?;
        Ok(())
    }
    pub(crate) const fn resume_cursor(&mut self, cursor: Cursor) {
        self.sprites = cursor;
    }

    pub(crate) const fn stage_sprite_frame(&mut self, drawn: &Self) {
        self.oam = drawn.oam;
        self.sprites = drawn.sprites;
        self.standing_strips = drawn.standing_strips;
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum NmiRequest {
    Idle,
    Requested,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Video {
    pub memory: VideoMemory,
    pub committed: Registers,
    pub published: Registers,
    pub batch: NmiBatch,
    pub nmi_requested: NmiRequest,
}

impl Default for Video {
    fn default() -> Self {
        Self::seeded(
            VideoMemory::default(),
            Registers::default(),
            NmiBatch::default(),
        )
    }
}

impl Video {
    pub(crate) fn has_sprite_rules(&self, rules: Rules) -> bool {
        self.batch.sprites.rules() == rules && self.is_valid_image()
    }

    pub(crate) const fn has_valid_image(video: Option<&Self>) -> bool {
        matches!(video, Some(image) if image.is_valid_image())
    }

    #[must_use]
    pub(crate) const fn is_valid_image(&self) -> bool {
        self.batch.is_cursor_admitted()
    }

    pub const fn replace_published(&mut self, published: Registers) {
        self.published = published;
    }

    #[must_use]
    pub const fn seeded(memory: VideoMemory, committed: Registers, batch: NmiBatch) -> Self {
        Self {
            memory,
            committed,
            published: committed,
            batch,
            nmi_requested: NmiRequest::Idle,
        }
    }
}

#[cfg(test)]
mod tests;
