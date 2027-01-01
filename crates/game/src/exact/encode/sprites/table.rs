use super::{
    Oam, OamEntry, Placement, Refusal, Rules, SpriteAttributes, SpriteContribution, SpriteFrame,
    SpritePlacedPiece, attributes, check_frame, check_placed, check_table, low_entry, mapped_high,
};
use render::sprite::{
    SpriteEntry, SpriteHalf, SpritePublication, SpriteReplacement, SpriteSetting, SpriteSettings,
    SpriteSize, SpriteTable,
};

const fn setting(bits: u8) -> SpriteSetting {
    SpriteSetting {
        size: if bits & 2 == 0 {
            SpriteSize::Small
        } else {
            SpriteSize::Large
        },
        half: if bits & 1 == 0 {
            SpriteHalf::Near
        } else {
            SpriteHalf::Far
        },
    }
}

fn unpack(byte: u8) -> [SpriteSetting; 4] {
    [0, 2, 4, 6].map(|shift| setting(byte >> shift))
}

fn replacement(piece: &SpritePlacedPiece) -> SpriteReplacement {
    let place = piece.decoded.encoded_position();
    let [x, _] = place.column.to_le_bytes();
    let [tile, attributes] = attributes(piece.look).word().to_le_bytes();
    let [
        [x0, x1, x2, x3],
        [y0, y1, y2, y3],
        [tile0, tile1, tile2, tile3],
        [attr0, attr1, attr2, attr3],
    ] = [x, place.row, tile, attributes].map(unpack);
    [
        x0, x1, x2, x3, y0, y1, y2, y3, tile0, tile1, tile2, tile3, attr0, attr1, attr2, attr3,
    ]
}

#[derive(Default)]
struct Settings {
    groups: Vec<SpriteReplacement>,
    resets: Vec<usize>,
}

impl Settings {
    fn plan(writes: &[SpritePlacedPiece], reset: Option<usize>) -> Self {
        let mut settings = Self::default();
        for (index, piece) in writes.iter().enumerate() {
            settings.record(index, piece, reset);
        }
        settings
    }
    fn record(&mut self, index: usize, piece: &SpritePlacedPiece, reset: Option<usize>) {
        match piece.placement {
            Placement::Beyond(_) => self.groups.push(replacement(piece)),
            Placement::Slot(_) if Some(piece.request.0) == reset => self.resets.push(index),
            Placement::Slot(_) => {}
        }
    }

    fn publication(&self) -> SpritePublication<'_> {
        SpritePublication {
            initial: SpriteSettings::Fresh,
            replacements: &self.groups,
            reset_before_write: &self.resets,
        }
    }
}

pub fn apply(
    table: &mut SpriteTable,
    frame: &SpriteFrame,
    reset: Option<usize>,
) -> Result<(), Refusal> {
    check_frame(frame)?;
    check_table(frame.rules)?;
    let settings = Settings::plan(&frame.writes, reset);
    table
        .apply_frame(frame, settings.publication())
        .map_err(|_| Refusal::InvalidCursor)
}

pub(crate) fn stage(
    batch: &mut crate::state::video::NmiBatch,
    (table, cursor): (
        &mut render::sprite::SpriteTable,
        &mut render::budget::Cursor,
    ),
    group: &SpriteContribution,
    reset: std::ops::Range<usize>,
) -> Result<(), Refusal> {
    if batch.sprites != *cursor || cursor.rules != group.rules {
        return Err(Refusal::InvalidCursor);
    }
    append(table, group, reset)?;
    cursor.clone_from(&render::budget::Cursor {
        rules: group.rules,
        used: group.next,
    });
    batch.reserve_sprites(group.next);
    batch.stage_oam(&encode(table, &batch.oam));
    Ok(())
}

fn append(
    table: &mut SpriteTable,
    group: &SpriteContribution,
    reset: std::ops::Range<usize>,
) -> Result<(), Refusal> {
    check_table(group.rules)?;
    check_placed(group.rules, &group.writes)?;
    let slots = reset
        .map(u16::try_from)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Refusal::InvalidCursor)?;
    let settings = Settings::plan(&group.writes, None);
    table
        .append(
            group,
            SpritePublication {
                initial: SpriteSettings::Reset(&slots),
                ..settings.publication()
            },
        )
        .map_err(|_| Refusal::InvalidCursor)
}

fn admitted(entry: OamEntry, setting: SpriteSetting) -> Result<SpriteEntry, Refusal> {
    let high = match setting.half {
        SpriteHalf::Near => 0,
        SpriteHalf::Far => 1,
    };
    let size = match setting.size {
        SpriteSize::Small => data::spritemap::SpriteSize::Small,
        SpriteSize::Large => data::spritemap::SpriteSize::Large,
    };
    Ok(SpriteEntry {
        column: u16::from_le_bytes([entry.x, high]),
        row: entry.y,
        look: SpriteAttributes::from_word(u16::from_le_bytes([entry.tile, entry.attributes]))
            .look(size)
            .ok_or(Refusal::Pieces)?,
    })
}

pub fn admit(rules: Rules, oam: &Oam) -> Result<SpriteTable, Refusal> {
    check_table(rules)?;
    let mut settings = oam.high.into_iter().flat_map(unpack);
    let entries = oam
        .low
        .iter()
        .take(usize::from(rules.slots.slots()))
        .map(|&entry| admitted(entry, settings.next().ok_or(Refusal::Pieces)?))
        .collect::<Result<Vec<_>, _>>()?;
    SpriteTable::restore(rules, entries).map_err(|_| Refusal::InvalidCursor)
}

fn encoded_entry(previous: OamEntry, entry: Option<&SpriteEntry>) -> OamEntry {
    match entry {
        Some(sprite) => {
            let [x, _] = sprite.column.to_le_bytes();
            low_entry(x, sprite.row, attributes(sprite.look))
        }
        None => {
            let [x, _] = super::OFFSCREEN_COLUMN.to_le_bytes();
            OamEntry {
                x,
                y: super::HIDDEN_Y,
                ..previous
            }
        }
    }
}
const fn pack_setting(packed: u8, entry: &SpriteEntry) -> u8 {
    let [_, high] = entry.column.to_le_bytes();
    (packed << 2) | mapped_high(high, entry.look.size)
}
#[must_use]
pub fn encode(table: &SpriteTable, previous: &Oam) -> Oam {
    let mut result = Oam {
        low: previous.low,
        high: [super::NEGATIVE_COLUMNS; super::OAM_HIGH_BYTES],
    };
    let mut entries = table.entries().iter();
    for low in &mut result.low {
        *low = encoded_entry(*low, entries.next());
    }
    let (groups, _) = table.entries().as_chunks::<4>();
    for (byte, group) in result.high.iter_mut().zip(groups) {
        *byte = group.iter().rev().fold(0, pack_setting);
    }
    result
}

use crate::state::video::Video;
use render::budget::{Cursor, SlotsUsed};
pub type Tables = crate::exact::encode::staged::Staged<SpriteTable, SpriteTable>;

pub(crate) fn blank(rules: Rules) -> Result<SpriteTable, Refusal> {
    admit(rules, &Oam::default())
}
pub(crate) fn empty(rules: Rules) -> Result<Tables, Refusal> {
    let prepared = blank(rules)?;
    Ok(Tables {
        published: prepared.clone(),
        prepared,
    })
}

pub(crate) fn check_rules(table: &SpriteTable, rules: Rules) -> Result<(), Refusal> {
    if table.rules() == rules {
        check_table(rules)
    } else {
        Err(Refusal::InvalidCursor)
    }
}

impl Tables {
    pub(crate) fn arrival(previous: Option<&SpriteTable>, rules: Rules) -> Result<Self, Refusal> {
        let mut tables = empty(rules)?;
        if let Some(history) = previous {
            let mut entries = tables.prepared.entries().to_vec();
            let count = history.entries().len().min(entries.len());
            let (prefix, tail) = entries.split_at_mut_checked(count).ok_or(Refusal::Pieces)?;
            tail.fill(admitted(
                encoded_entry(OamEntry::default(), None),
                setting(1),
            )?);
            let (carried, _) = history
                .entries()
                .split_at_checked(count)
                .ok_or(Refusal::Pieces)?;
            prefix.copy_from_slice(carried);
            let prepared =
                SpriteTable::restore(rules, entries).map_err(|_| Refusal::InvalidCursor)?;
            tables.install(Some(prepared), rooms::doors::PassagePublication::Publishes);
        }
        Ok(tables)
    }
    pub(crate) fn continuing(previous: Option<&Self>, rules: Rules) -> Result<Self, Refusal> {
        match previous {
            Some(history) => Ok(history.clone()),
            None => empty(rules),
        }
    }
    pub(crate) fn install_pending(previous: Option<&mut Self>) {
        if let Some(history) = previous {
            history.install(None, rooms::doors::PassagePublication::Publishes);
        }
    }
    pub(crate) fn has_rules(&self, rules: Rules) -> bool {
        self.published.rules() == rules && self.prepared.rules() == rules
    }

    pub(crate) fn has_valid_image(&self, video: Option<&Video>, cursor: Cursor) -> bool {
        self.has_rules(cursor.rules)
            && matches!(video,Some(image) if image.batch.sprites==cursor && image.is_valid_image())
    }

    pub(crate) fn publish(&mut self, cursor: &mut Cursor) -> Result<(), Refusal> {
        check_rules(&self.prepared, cursor.rules)?;
        if cursor.used != SlotsUsed::NONE {
            self.prepared
                .finish(cursor.used)
                .map_err(|_| Refusal::InvalidCursor)?;
        }
        self.install(None, rooms::doors::PassagePublication::Publishes);
        cursor.clone_from(&Cursor::start(cursor.rules));
        Ok(())
    }
}
