use super::{data_failure, result::Outcome};
use data::level::AxisFlip;
use game::state::video::{DisplaySettings, OAM_SPRITES, Oam, OamEntry, ObjectSelect, Registers};
use types::Pair;

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().copied().flat_map(u16::to_le_bytes).collect()
}

pub(crate) fn oam_bytes(o: &Oam) -> Vec<u8> {
    o.low
        .iter()
        .flat_map(|e| [e.x, e.y, e.tile, e.attributes])
        .chain(o.high.iter().copied())
        .collect()
}

pub(crate) fn oam_low(bytes: &[u8]) -> Option<[OamEntry; OAM_SPRITES]> {
    let (chunks, []) = bytes.as_chunks::<4>() else {
        return None;
    };
    let entries: &[[u8; 4]; OAM_SPRITES] = chunks.try_into().ok()?;
    Some(entries.map(|[x, y, tile, attributes]| OamEntry {
        x,
        y,
        tile,
        attributes,
    }))
}

fn high_bits(high: &[u8], slot: usize) -> Option<u8> {
    high.get(slot / 4)
        .map(|byte| (byte >> ((slot % 4).strict_mul(2))) & 3)
}

const fn entry_bytes([x, y, tile, attributes]: [u8; 4], high: Option<u8>) -> [Option<u8>; 5] {
    [Some(x), Some(y), Some(tile), Some(attributes), high]
}

pub(crate) fn packed_oam(raw: &[u8], slots: core::ops::Range<usize>) -> Option<Vec<u8>> {
    const LOW_ENTRY_BYTES: usize = 4;
    let (low, high) = raw.split_at_checked(OAM_SPRITES * LOW_ENTRY_BYTES)?;
    let (entries, _) = low.as_chunks::<LOW_ENTRY_BYTES>();
    let first = slots.start;
    entries
        .get(slots)?
        .iter()
        .enumerate()
        .flat_map(|(offset, &entry)| entry_bytes(entry, high_bits(high, first.strict_add(offset))))
        .collect()
}

const TILE_SIDE: usize = data::assets::art::TILE_SIDE;
pub(super) const TILE_WORDS: usize = TILE_SIDE * 2;
const TILE_PIXELS: u8 = 8;
const SCREEN_WIDTH: i16 = 256;
const MAX_HEIGHT: usize = 64;
const LEFTMOST_TILE_X: i16 = -7;
const SCREEN_ROWS: u8 = 224;
const OVERSCAN_ROWS: u8 = 239;
const OBJECTS_PER_LINE: usize = 32;
const TILES_PER_LINE: usize = 34;
const OBJECT_BANK: usize = 0x2000;
const OBJECT_NAME_GAP: usize = 0x1000;
pub(super) const CGRAM_OBJECT_FIRST: usize = 128;
#[derive(Clone, Copy)]
struct ObjectSize {
    width: u8,
    height: u8,
}

impl ObjectSize {
    const fn square(side: u8) -> Self {
        Self {
            width: side,
            height: side,
        }
    }
}

const OBJECT_SIZES: [[ObjectSize; 2]; 8] = [
    [ObjectSize::square(8), ObjectSize::square(16)],
    [ObjectSize::square(8), ObjectSize::square(32)],
    [ObjectSize::square(8), ObjectSize::square(64)],
    [ObjectSize::square(16), ObjectSize::square(32)],
    [ObjectSize::square(16), ObjectSize::square(64)],
    [ObjectSize::square(32), ObjectSize::square(64)],
    [
        ObjectSize {
            width: 16,
            height: 32,
        },
        ObjectSize {
            width: 32,
            height: 64,
        },
    ],
    [
        ObjectSize {
            width: 16,
            height: 32,
        },
        ObjectSize::square(32),
    ],
];

#[derive(Clone, Copy)]
pub(super) enum SpriteRows {
    All,
    Even,
    Odd,
}

impl SpriteRows {
    const fn source(self, screen: u8) -> u8 {
        match self {
            Self::All => screen,
            Self::Even => screen.wrapping_mul(2),
            Self::Odd => screen.wrapping_mul(2).wrapping_add(1),
        }
    }

    const fn screen(self, source: u8) -> u8 {
        match self {
            Self::All => source,
            Self::Even | Self::Odd => source / 2,
        }
    }
}

pub(super) struct SpritePicture {
    sprites: Vec<Sprite>,
    objects: u8,
}

struct Sprite {
    slot: usize,
    y: u8,
    tile: u8,
    attributes: u8,
    x: i16,
    size: ObjectSize,
    rows: SpriteRows,
    fetched: [u8; MAX_HEIGHT],
}

impl Sprite {
    fn read(
        slot: usize,
        [low_x, y, tile, attributes, high]: [u8; 5],
        objects: u8,
        rows: SpriteRows,
    ) -> Option<Self> {
        let x = i16::from(low_x).wrapping_sub(i16::from(high & 1).wrapping_mul(SCREEN_WIDTH));
        let &size = OBJECT_SIZES
            .get(usize::from(objects >> 5))?
            .get(usize::from(high >> 1))?;
        Some(Self {
            slot,
            y,
            tile,
            attributes,
            x,
            size,
            rows,
            fetched: [0; MAX_HEIGHT],
        })
    }

    const fn placement(&self) -> [u8; 6] {
        let priority = (self.attributes >> 4) & 3;
        let [lo, hi] = self.x.to_le_bytes();
        [lo, hi, self.y, self.size.width, self.size.height, priority]
    }

    fn is_displayed(&self) -> bool {
        self.x != -SCREEN_WIDTH && self.fetched.iter().any(|&mask| mask != 0)
    }

    fn is_competing(&self, rows: u8) -> bool {
        (self.y < rows || self.is_on_line(0))
            && (self.x == -SCREEN_WIDTH || self.x.wrapping_add(i16::from(self.size.width)) > 0)
    }

    const fn is_on_line(&self, y: u8) -> bool {
        y.wrapping_sub(self.y) < self.rows.screen(self.size.height)
    }

    fn tile_x(&self, column: u8) -> i16 {
        self.x
            .wrapping_add(i16::from(column).wrapping_mul(i16::from(TILE_PIXELS)))
    }

    fn is_fetched_column(&self, column: u8) -> bool {
        self.x == -SCREEN_WIDTH || (LEFTMOST_TILE_X..SCREEN_WIDTH).contains(&self.tile_x(column))
    }

    fn fetch(&mut self, row: u8, available: usize) -> usize {
        let fetched_columns = (0..self.size.width / TILE_PIXELS)
            .filter(|&column| self.is_fetched_column(column))
            .take(available);
        let remaining = available.saturating_sub(fetched_columns.clone().count());
        let mask = fetched_columns.fold(0u8, |mask, column| mask | (1 << column));
        if let Some(fetched) = self
            .fetched
            .get_mut(usize::from(self.rows.source(row.wrapping_sub(self.y))))
        {
            *fetched = mask;
        }
        remaining
    }

    const fn grid(&self) -> ObjectSize {
        ObjectSize {
            width: self.size.width / TILE_PIXELS,
            height: self.size.height / TILE_PIXELS,
        }
    }

    fn tiles(&self, settings: u8) -> impl Iterator<Item = SpriteTile> + '_ {
        let grid = self.grid();
        (0..grid.height)
            .flat_map(move |y| (0..grid.width).map(move |x| Pair { x, y }))
            .filter_map(move |location| self.tile_at(settings, location, grid))
    }

    fn banked_tiles(&self, settings: u8, selected: u8) -> impl Iterator<Item = BankedTile> + '_ {
        self.tiles(settings)
            .filter_map(move |piece| self.banked(piece, selected))
    }

    fn banked(&self, piece: SpriteTile, bank: u8) -> Option<BankedTile> {
        let selected = self.tile_at(bank, piece.location, self.grid())?;
        Some(BankedTile {
            piece,
            selected: selected.address,
        })
    }

    fn page(&self, settings: u8) -> usize {
        let base = usize::from(settings & 7).strict_mul(OBJECT_BANK);
        let name_gap = (usize::from((settings >> 3) & 3).strict_add(1)).strict_mul(OBJECT_NAME_GAP);
        base.strict_add(usize::from(self.attributes & 1).strict_mul(name_gap))
    }

    fn colour(&self) -> usize {
        CGRAM_OBJECT_FIRST
            .strict_add(usize::from((self.attributes >> 1) & 7).strict_mul(render::ROW_COLOURS))
    }

    fn visible_rows(&self, Pair { x, y }: Pair<u8>) -> u8 {
        let row_start = y.wrapping_mul(TILE_PIXELS);
        (0..TILE_PIXELS)
            .filter(|&offset| matches!(self.fetched.get(usize::from(row_start.wrapping_add(offset))), Some(mask) if mask & (1 << x) != 0))
            .fold(0, with_pixel)
    }

    fn tile_at(
        &self,
        settings: u8,
        Pair { x, y }: Pair<u8>,
        ObjectSize { width, height }: ObjectSize,
    ) -> Option<SpriteTile> {
        let flip_x = AxisFlip::from_mask(u16::from(self.attributes & 0x40));
        let flip_y = AxisFlip::from_mask(u16::from(self.attributes & 0x80));
        let shown_x = self.tile_x(x);
        let columns = visible_columns(shown_x);
        let rows = self.visible_rows(Pair { x, y });
        if columns == 0 || rows == 0 {
            None
        } else {
            let page = self.page(settings);
            let colour = self.colour();
            let named = self.named_tile(
                Pair { x, y },
                ObjectSize { width, height },
                [flip_x, flip_y],
            );
            let address =
                page.strict_add(named.strict_mul(TILE_WORDS)) % game::state::video::VRAM_WORDS;
            Some(SpriteTile {
                address,
                colour,
                shown_columns: columns,
                shown_rows: rows,
                flip_x,
                flip_y,
                location: Pair { x, y },
            })
        }
    }

    fn named_tile(
        &self,
        Pair { x, y }: Pair<u8>,
        ObjectSize { width, height }: ObjectSize,
        [flip_x, flip_y]: [AxisFlip; 2],
    ) -> usize {
        const NAME_ROW_TILES: usize = 16;
        let tile = usize::from(self.tile);
        let column =
            tile.strict_add(usize::from(flipped_offset(x, width, flip_x))) % NAME_ROW_TILES;
        let row = tile
            .strict_add(usize::from(flipped_offset(y, height, flip_y)).strict_mul(NAME_ROW_TILES))
            & 0xf0;
        row | column
    }

    fn inks(&self, piece: &SpriteTile, art: &data::assets::art::Tile) -> Vec<SpriteInk> {
        piece
            .samples(art)
            .filter(|sample| sample.palette_index != 0)
            .map(|sample| self.ink(piece, &sample))
            .collect()
    }

    fn banked_inks(
        &self,
        banked: &BankedTile,
        tile: &impl Fn(usize, usize) -> Result<data::assets::art::Tile, Outcome>,
    ) -> Result<Vec<SpriteInk>, Outcome> {
        Ok(self.inks(&banked.piece, &tile(banked.piece.address, banked.selected)?))
    }

    fn ink(&self, piece: &SpriteTile, sample: &SpriteSample) -> SpriteInk {
        let Pair { x: column, y: row } = piece.location;
        let [left, _] = self.tile_x(column).to_le_bytes();
        let top = row.wrapping_mul(TILE_PIXELS);
        let Pair { x: dx, y: dy } = sample.offset;
        SpriteInk {
            x: left.wrapping_add(dx),
            y: self.y.wrapping_add(self.rows.screen(top.wrapping_add(dy))),
            slot: piece.colour.strict_add(usize::from(sample.palette_index)),
            priority: (self.attributes >> 4) & 3,
            address: piece.address,
        }
    }

    fn draw(&self) -> Vec<u8> {
        let rows = self.fetched.iter().take(usize::from(self.size.height));
        Vec::from_iter(
            self.placement()
                .into_iter()
                .chain([self.tile, self.attributes])
                .chain(rows.copied()),
        )
    }

    fn drawing(&self, settings: u8, vram: &[u16]) -> Result<Vec<u8>, Outcome> {
        let tiles = self
            .tiles(settings)
            .map(|tile| read_tile(vram, tile.address).map(|art| tile.drawing(&art)))
            .collect::<Result<Vec<Vec<u8>>, Outcome>>()?;
        let pixels = Vec::from_iter(tiles.into_iter().flatten());
        if pixels.is_empty() {
            Ok(Vec::new())
        } else {
            let size = u16::try_from(pixels.len())
                .map_err(|_| data_failure(None, "object picture size"))?;
            Ok(Vec::from_iter(
                self.placement()
                    .into_iter()
                    .chain(words(&[size]))
                    .chain(pixels),
            ))
        }
    }
}

fn sample_at(
    data::assets::art::Tile(tile): &data::assets::art::Tile,
    flip_x: AxisFlip,
    flip_y: AxisFlip,
    offset: Pair<u8>,
) -> Option<SpriteSample> {
    let Pair { x, y } = offset;
    let row = flipped_offset(y, TILE_PIXELS, flip_y);
    let col = flipped_offset(x, TILE_PIXELS, flip_x);
    let &index = tile.get(usize::from(row))?.get(usize::from(col))?;
    Some(SpriteSample {
        offset,
        palette_index: index,
    })
}

const fn flipped_offset(at: u8, width: u8, flipped: AxisFlip) -> u8 {
    if flipped.is_reversed() {
        width.wrapping_sub(1).wrapping_sub(at)
    } else {
        at
    }
}

fn visible_columns(shown_x: i16) -> u8 {
    (0..TILE_PIXELS)
        .filter(|&offset| (0..SCREEN_WIDTH).contains(&shown_x.wrapping_add(i16::from(offset))))
        .fold(0, with_pixel)
}

const fn with_pixel(mask: u8, offset: u8) -> u8 {
    mask | (1 << offset)
}

fn fetch_line(sprites: &mut [Sprite], y: u8) {
    let mut entries = sprites
        .iter()
        .enumerate()
        .filter(|(_, sprite)| sprite.is_on_line(y));
    let stop = match entries.nth(OBJECTS_PER_LINE) {
        Some((slot, _)) => slot,
        None => sprites.len(),
    };
    let _unfetched = sprites
        .iter_mut()
        .take(stop)
        .rev()
        .filter(|sprite| sprite.is_on_line(y))
        .fold(TILES_PER_LINE, |left, sprite| sprite.fetch(y, left));
}

pub(super) struct SpriteTile {
    pub(super) address: usize,
    colour: usize,
    shown_columns: u8,
    shown_rows: u8,
    flip_x: AxisFlip,
    flip_y: AxisFlip,
    location: Pair<u8>,
}

struct BankedTile {
    piece: SpriteTile,
    selected: usize,
}

struct SpriteSample {
    offset: Pair<u8>,
    palette_index: u8,
}

impl SpriteTile {
    pub(super) fn selection(&self) -> Result<[u8; 4], Outcome> {
        let word = |value| {
            u16::try_from(value)
                .map(u16::to_le_bytes)
                .map_err(|_| data_failure(None, "object tile selection"))
        };
        let [a, b] = word(self.address)?;
        let [c, d] = word(self.palette_start())?;
        Ok([a, b, c, d])
    }

    pub(super) const fn palette_start(&self) -> usize {
        self.colour
    }

    pub(super) const fn coverage(&self) -> [u8; 4] {
        let Pair { x, y } = self.location;
        [x, y, self.shown_columns, self.shown_rows]
    }

    pub(super) fn pixels(&self, tile: &data::assets::art::Tile) -> Vec<u8> {
        self.samples(tile)
            .map(|sample| sample.palette_index)
            .collect()
    }

    fn samples(&self, tile: &data::assets::art::Tile) -> impl Iterator<Item = SpriteSample> {
        let &Self {
            shown_columns,
            shown_rows,
            flip_x,
            flip_y,
            ..
        } = self;
        (0..TILE_PIXELS)
            .filter(move |y| shown_rows & (1 << y) != 0)
            .flat_map(|y| (0..TILE_PIXELS).map(move |x| Pair { x, y }))
            .filter(move |Pair { x, .. }| shown_columns & (1 << x) != 0)
            .filter_map(move |offset| sample_at(tile, flip_x, flip_y, offset))
    }

    fn drawing(&self, art: &data::assets::art::Tile) -> Vec<u8> {
        let shown = self.pixels(art);
        if shown.iter().any(|&index| index != 0) {
            Vec::from_iter(self.coverage().into_iter().chain(shown))
        } else {
            Vec::new()
        }
    }

    fn colours(&self, art: &data::assets::art::Tile, cgram: &[u16]) -> Result<Vec<u8>, Outcome> {
        let used = self
            .pixels(art)
            .into_iter()
            .filter(|&index| index != 0)
            .fold(0u16, |used, index| used | (1 << index));
        let palette = cgram
            .get(self.colour..self.colour.wrapping_add(render::ROW_COLOURS))
            .ok_or_else(|| data_failure(None, "sprite colours"))?;
        let shown = Vec::from_iter(
            std::iter::once(used).chain(
                palette
                    .iter()
                    .enumerate()
                    .filter(|&(index, _)| used & (1 << index) != 0)
                    .map(|(_, &rgb)| rgb & 0x7fff),
            ),
        );
        Ok(words(&shown))
    }
}

pub(super) fn read_tile(vram: &[u16], address: usize) -> Result<data::assets::art::Tile, Outcome> {
    let bad = || data_failure(None, "object picture tile");
    let tile = vram
        .get(address..address.wrapping_add(TILE_WORDS))
        .ok_or_else(bad)?;
    decode_tile(tile).ok_or_else(bad)
}

pub(super) fn decode_tile(words: &[u16]) -> Option<data::assets::art::Tile> {
    let ([low, high], []) = words.as_chunks::<TILE_SIDE>() else {
        return None;
    };
    let rows = Vec::from_iter(
        low.iter()
            .zip(high)
            .map(|(&low_word, &high_word)| tile_row(low_word, high_word)),
    );
    Some(data::assets::art::Tile(rows.try_into().ok()?))
}

fn tile_row(low_word: u16, high_word: u16) -> [u8; TILE_SIDE] {
    let [a, b] = low_word.to_le_bytes();
    let [c, d] = high_word.to_le_bytes();
    core::array::from_fn(|x| {
        let bit = TILE_SIDE.wrapping_sub(x).wrapping_sub(1);
        ((a >> bit) & 1)
            | (((b >> bit) & 1) << 1)
            | (((c >> bit) & 1) << 2)
            | (((d >> bit) & 1) << 3)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpriteInk {
    pub(super) x: u8,
    pub(super) y: u8,
    pub(super) slot: usize,
    pub(super) priority: u8,
    pub(super) address: usize,
}

struct FrontInks {
    seen: std::collections::BTreeSet<[u8; 2]>,
    inks: Vec<SpriteInk>,
}

impl FrontInks {
    fn with(mut self, ink: SpriteInk) -> Self {
        if self.seen.insert([ink.x, ink.y]) {
            self.inks.push(ink);
        }
        self
    }
}

fn hidden_after(oam: &[u8], count: usize) -> Result<Vec<u8>, Outcome> {
    use game::exact::sprites::HIDDEN_Y;
    let (low, rest) = oam
        .split_at_checked(OAM_SPRITES.strict_mul(4))
        .ok_or_else(|| data_failure(None, "prepared sprite entries"))?;
    let (chunks, _) = low.as_chunks::<4>();
    let (written, unwritten) = chunks
        .split_at_checked(count)
        .ok_or_else(|| data_failure(None, "prepared sprite count"))?;
    Ok(written
        .iter()
        .copied()
        .flatten()
        .chain(
            unwritten
                .iter()
                .flat_map(|&[x, _, tile, attributes]| [x, HIDDEN_Y, tile, attributes]),
        )
        .chain(rest.iter().copied())
        .collect())
}

impl SpritePicture {
    pub(super) fn read(oam: &[u8], objects: u8) -> Result<Self, Outcome> {
        Self::read_selected(oam, ObjectSelect(objects))
    }

    pub(super) fn read_selected(oam: &[u8], selector: ObjectSelect) -> Result<Self, Outcome> {
        let ObjectSelect(objects) = selector;
        Self::with_rows(oam, objects, SCREEN_ROWS, SpriteRows::All)
    }

    pub(super) fn prepared(oam: &[u8], count: usize, display: &Registers) -> Result<Self, Outcome> {
        if count == 0 {
            Self::published(oam, display)
        } else {
            Self::published(&hidden_after(oam, count)?, display)
        }
    }

    pub(super) fn published(oam: &[u8], display: &Registers) -> Result<Self, Outcome> {
        Self::scan(oam, display, SpriteRows::All)
    }

    pub(super) fn scan(
        oam: &[u8],
        display: &Registers,
        field: SpriteRows,
    ) -> Result<Self, Outcome> {
        const OVERSCAN: u8 = 4;
        let DisplaySettings(settings) = display.settings;
        let ObjectSelect(objects) = display.objects;
        let rows = if settings & OVERSCAN == 0 {
            SCREEN_ROWS
        } else {
            OVERSCAN_ROWS
        };
        Self::with_rows(oam, objects, rows, field)
    }

    fn with_rows(oam: &[u8], objects: u8, rows: u8, field: SpriteRows) -> Result<Self, Outcome> {
        let bad = || data_failure(None, "object picture entries");
        let packed = packed_oam(oam, 0..OAM_SPRITES).ok_or_else(bad)?;
        let (entries, _) = packed.as_chunks::<5>();
        let mut sprites = entries
            .iter()
            .enumerate()
            .map(|(slot, &entry)| Sprite::read(slot, entry, objects, field))
            .collect::<Option<Vec<Sprite>>>()
            .ok_or_else(bad)?;
        sprites.retain(|sprite| sprite.is_competing(rows));
        for y in 0..rows {
            fetch_line(&mut sprites, y);
        }
        sprites.retain(Sprite::is_displayed);
        Ok(Self { sprites, objects })
    }

    fn displayed(&self, slots: core::ops::Range<usize>) -> impl Iterator<Item = &Sprite> {
        self.sprites
            .iter()
            .filter(move |sprite| slots.contains(&sprite.slot))
    }

    pub(super) fn draws(&self) -> Vec<u8> {
        self.sprites.iter().flat_map(Sprite::draw).collect()
    }

    pub(super) fn placements(&self, slots: core::ops::Range<usize>) -> Vec<u8> {
        self.displayed(slots).flat_map(Sprite::placement).collect()
    }

    pub(super) fn tiles(&self, slots: core::ops::Range<usize>) -> Vec<SpriteTile> {
        self.displayed(slots)
            .flat_map(|sprite| sprite.tiles(self.objects))
            .collect()
    }

    pub(super) fn ink(&self, vram: &[u16]) -> Result<Vec<SpriteInk>, Outcome> {
        let banks = ObjectSelect(self.objects);
        self.ink_from(banks, |address, _| read_tile(vram, address))
    }

    pub(super) fn ink_from(
        &self,
        banks: ObjectSelect,
        tile: impl Fn(usize, usize) -> Result<data::assets::art::Tile, Outcome>,
    ) -> Result<Vec<SpriteInk>, Outcome> {
        let ObjectSelect(selected_bank) = banks;
        let read = &tile;
        let drawn = self
            .sprites
            .iter()
            .flat_map(|sprite| {
                sprite
                    .banked_tiles(self.objects, selected_bank)
                    .map(move |banked| sprite.banked_inks(&banked, read))
            })
            .collect::<Result<Vec<Vec<SpriteInk>>, Outcome>>()?;
        let front = FrontInks {
            seen: std::collections::BTreeSet::new(),
            inks: Vec::new(),
        };
        Ok(drawn
            .into_iter()
            .flatten()
            .fold(front, FrontInks::with)
            .inks)
    }

    pub(super) fn drawing(
        &self,
        slots: core::ops::Range<usize>,
        vram: &[u16],
    ) -> Result<Vec<u8>, Outcome> {
        let drawn = self
            .displayed(slots)
            .map(|sprite| sprite.drawing(self.objects, vram))
            .collect::<Result<Vec<Vec<u8>>, Outcome>>()?;
        Ok(Vec::from_iter(drawn.into_iter().flatten()))
    }

    pub(super) fn colours(
        &self,
        slots: core::ops::Range<usize>,
        vram: &[u16],
        cgram: &[u16],
    ) -> Result<Vec<u8>, Outcome> {
        let colours = self
            .tiles(slots)
            .iter()
            .map(|tile| read_tile(vram, tile.address).and_then(|art| tile.colours(&art, cgram)))
            .collect::<Result<Vec<Vec<u8>>, Outcome>>()?;
        Ok(Vec::from_iter(colours.into_iter().flatten()))
    }
}

#[test]
fn a_later_sprite_reappears_when_the_earlier_pieces_leave_the_scanline() -> Result<(), Outcome> {
    let crowded = |first_y: u8| Oam {
        low: core::array::from_fn(|slot| OamEntry {
            y: if slot == 0 {
                first_y
            } else {
                crowded_line_y(slot)
            },
            ..OamEntry::default()
        }),
        ..Oam::default()
    };
    let late_slot = OBJECTS_PER_LINE..33;
    let rows = |memory: &Oam| {
        let sprite = SpritePicture::read(&oam_bytes(memory), 0)?;
        let tiles = sprite.tiles(late_slot.clone());
        let [tile] = tiles.as_slice() else {
            return Err(data_failure(None, "later sprite in the scanline budget"));
        };
        Ok(tile.shown_rows)
    };
    assert_eq!(rows(&crowded(0))?, 0xfe);
    assert_eq!(rows(&crowded(240))?, 0xff);
    Ok(())
}

#[cfg(test)]
fn crowded_line_y(slot: usize) -> u8 {
    match slot.cmp(&OBJECTS_PER_LINE) {
        core::cmp::Ordering::Less => 0,
        core::cmp::Ordering::Equal => 7,
        core::cmp::Ordering::Greater => 240,
    }
}

#[cfg(test)]
fn edge_oam(first: OamEntry, second: OamEntry) -> Oam {
    let hidden = OamEntry {
        y: 240,
        ..OamEntry::default()
    };
    let at_bottom = OamEntry {
        x: 0,
        y: 223,
        tile: 3,
        attributes: 0,
    };
    let leading = [
        first,
        second,
        at_bottom,
        OamEntry {
            y: 224,
            ..at_bottom
        },
    ];
    Oam {
        low: core::array::from_fn(|slot| leading.get(slot).copied().unwrap_or(hidden)),
        high: core::array::from_fn(|byte| if byte == 0 { 0b0000_0101 } else { 0 }),
    }
}

#[test]
fn clipping_keeps_the_left_and_top_edges_and_respects_overscan() -> Result<(), Outcome> {
    let wrapped = OamEntry {
        x: 248,
        y: 250,
        tile: 2,
        attributes: 4,
    };
    let oam = edge_oam(wrapped, OamEntry { x: 250, ..wrapped });
    let swapped = edge_oam(OamEntry { x: 250, ..wrapped }, wrapped);

    let shown = |memory: &Oam| SpritePicture::read(&oam_bytes(memory), 0);
    let expected = shown(&oam)?;
    assert_eq!(
        expected.placements(0..4),
        [250, 255, 250, 8, 8, 0, 0, 0, 223, 8, 8, 0]
    );
    let tiles = expected.tiles(0..4);
    assert_eq!(tiles.first().map(|tile| tile.shown_rows), Some(0xc0));
    assert_eq!(tiles.get(1).map(|tile| tile.shown_rows), Some(1));
    assert_eq!(shown(&swapped)?.draws(), expected.draws());
    let extended =
        SpritePicture::with_rows(&oam_bytes(&swapped), 0, OVERSCAN_ROWS, SpriteRows::All)?;
    assert_eq!(extended.sprites.len(), 3);
    Ok(())
}

#[test]
fn fewer_than_32_objects_can_still_exhaust_the_34_tiles_on_one_line() -> Result<(), Outcome> {
    let large = Oam {
        low: core::array::from_fn(|slot| OamEntry {
            y: if slot < 18 { 0 } else { 128 },
            ..OamEntry::default()
        }),
        high: [0xaa; game::state::video::OAM_HIGH_BYTES],
    };
    let sprites = SpritePicture::read(&oam_bytes(&large), 0)?;
    assert_eq!(sprites.tiles(0..1).len(), 0);
    let first_row = sprites
        .tiles(1..18)
        .into_iter()
        .filter(|tile| tile.location.y == 0);
    assert_eq!(first_row.count(), 34);
    Ok(())
}

#[test]
fn a_short_table_excludes_the_tail_even_when_tall_objects_wrap() -> Result<(), Outcome> {
    use game::state::video::NmiBatch;
    use render::budget::{Cursor, Rules, SlotsUsed, TableSize};

    let mut batch = NmiBatch {
        sprites: Cursor {
            rules: Rules {
                slots: TableSize::new(16).unwrap(),
            },
            used: SlotsUsed(16),
        },
        oam: Oam {
            low: core::array::from_fn(|slot| OamEntry {
                y: if slot < 16 { 80 } else { 240 },
                ..OamEntry::default()
            }),
            high: [0xaa; game::state::video::OAM_HIGH_BYTES],
        },
        ..NmiBatch::default()
    };
    let before = oam_bytes(&batch.oam);
    assert_ne!(SpritePicture::read(&before, 0x20)?.tiles(16..128).len(), 0);
    batch.finalise_oam().unwrap();
    let encoded = oam_bytes(&batch.oam);
    let tail = packed_oam(&encoded, 16..128).unwrap();
    let (entries, _) = tail.as_chunks::<5>();
    for mode in 0..8 {
        let shown = SpritePicture::read(&encoded, mode << 5)?;
        let competing = entries
            .iter()
            .map(|&entry| Sprite::read(16, entry, mode << 5, SpriteRows::All).unwrap())
            .filter(|sprite| sprite.is_competing(OVERSCAN_ROWS));
        assert_eq!(competing.count(), 0, "competing tail in size mode {mode}");
        assert_eq!(shown.tiles(16..128).len(), 0, "size mode {mode}");
        assert_ne!(shown.tiles(0..16).len(), 0, "size mode {mode}");
    }
    Ok(())
}
