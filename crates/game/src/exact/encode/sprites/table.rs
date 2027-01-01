use super::{
    Oam, OamEntry, Placement, Refusal, Rules, SpriteAttributes, SpriteContribution, SpriteFrame,
    SpritePlacedPiece, attributes, check_frame, check_placed, check_table, low_entry, mapped_high,
};
use render::sprite::{
    SpriteEntry, SpriteHalf, SpritePublication, SpriteReplacement, SpriteSetting, SpriteSettings,
    SpriteSize, SpriteTable,
};

fn setting(bits: u8) -> SpriteSetting {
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
    [x, place.row, tile, attributes]
        .map(unpack)
        .as_flattened()
        .try_into()
        .expect("four groups of four settings")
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
            match piece.placement {
                Placement::Beyond(_) => settings.groups.push(replacement(piece)),
                Placement::Slot(_) if Some(piece.request.0) == reset => settings.resets.push(index),
                Placement::Slot(_) => {}
            }
        }
        settings
    }

    fn publication<'a>(&'a self, initial: SpriteSettings<'a>) -> SpritePublication<'a> {
        SpritePublication {
            initial,
            replacements: &self.groups,
            reset_before_write: &self.resets,
        }
    }
}

pub(crate) fn apply(
    table: &mut SpriteTable,
    frame: &SpriteFrame,
    reset: Option<usize>,
) -> Result<(), Refusal> {
    check_frame(frame)?;
    check_table(frame.rules)?;
    let settings = Settings::plan(&frame.writes, reset);
    table
        .apply_frame(frame, settings.publication(SpriteSettings::Fresh))
        .map_err(|_| Refusal::InvalidCursor)
}

pub(crate) fn stage(
    batch: &mut crate::state::video::NmiBatch,
    table: &mut SpriteTable,
    cursor: &mut render::budget::Cursor,
    group: &SpriteContribution,
    reset: std::ops::Range<usize>,
) -> Result<(), Refusal> {
    if batch.sprites != *cursor || cursor.rules != group.rules {
        return Err(Refusal::InvalidCursor);
    }
    append(table, group, reset)?;
    *cursor = render::budget::Cursor {
        rules: group.rules,
        used: group.next,
    };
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
    let reset = reset
        .map(u16::try_from)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| Refusal::InvalidCursor)?;
    let settings = Settings::plan(&group.writes, None);
    table
        .append(group, settings.publication(SpriteSettings::Reset(&reset)))
        .map_err(|_| Refusal::InvalidCursor)
}

fn admitted(entry: &OamEntry, setting: SpriteSetting) -> Result<SpriteEntry, Refusal> {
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
    let entries = oam
        .low
        .iter()
        .zip(oam.high.into_iter().flat_map(unpack))
        .take(usize::from(rules.slots.slots()))
        .map(|(entry, setting)| admitted(entry, setting))
        .collect::<Result<Vec<_>, _>>()?;
    SpriteTable::restore(rules, entries).map_err(|_| Refusal::InvalidCursor)
}

#[must_use]
pub fn encode(table: &SpriteTable, previous: &Oam) -> Oam {
    let mut result = Oam {
        low: previous.low,
        high: [super::NEGATIVE_COLUMNS; super::OAM_HIGH_BYTES],
    };
    for (low, entry) in result.low.iter_mut().zip(table.entries()) {
        let [x, _] = entry.column.to_le_bytes();
        *low = low_entry(x, entry.row, attributes(entry.look));
    }
    let (groups, _) = table.entries().as_chunks::<4>();
    for (byte, group) in result.high.iter_mut().zip(groups) {
        *byte = group.iter().rev().fold(0, |packed, entry| {
            let [_, high] = entry.column.to_le_bytes();
            (packed << 2) | mapped_high(high, entry.look.size)
        });
    }
    for low in result.low.iter_mut().skip(table.entries().len()) {
        let [x, _] = super::OFFSCREEN_COLUMN.to_le_bytes();
        *low = OamEntry {
            x,
            y: super::HIDDEN_Y,
            ..*low
        };
    }
    result
}
