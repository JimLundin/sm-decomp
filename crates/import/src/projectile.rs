use crate::frames::{Entry, FrameList, SheetBuilder};
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use crate::samus::rom_tables::records::Shot;
use crate::samus::rom_tables::{DEFINITION_BYTES, POSE_COUNT, POSE_DEFINITIONS};
use data::assets::projectile::{
    Clip, Content, FLIGHT_HEADINGS, Frame, Muzzle, Offset, PowerBeam, PowerClipId, PowerTrailId,
    TrailAppearance, TrailOffsets,
};
use data::assets::samus::map;
use enum_map::EnumMap;
use projectiles::Radius;
use projectiles::{ClipEnding, ClipFrame, Damage, FrameHold, MuzzleAim};
use types::Pair;
use types::weapons::FiringDirection;

const SHOTS: u8 = 0x93;
const TRAIL_CODE: u8 = 0x90;

const STATIONARY_MUZZLE: Pair<RomAddress> = Pair {
    x: RomAddress::new(TRAIL_CODE, 0xc204),
    y: RomAddress::new(TRAIL_CODE, 0xc218),
};

const MOVING_MUZZLE: Pair<RomAddress> = Pair {
    x: RomAddress::new(TRAIL_CODE, 0xc22c),
    y: RomAddress::new(TRAIL_CODE, 0xc240),
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipPlaces {
    pub id: PowerClipId,
    pub frames: Vec<u16>,
    pub end: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub pictures: Vec<u16>,
    pub clips: Vec<ClipPlaces>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub content: Content,
    pub places: Places,
}

fn check_trail_code(read: Reader<'_>, table: u16) -> Result<(), Refused> {
    let animation = read.word(RomAddress::new(TRAIL_CODE, table))?;
    if read.word(RomAddress::new(TRAIL_CODE, animation))? == 0 {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }
}

fn same_muzzle(read: Reader<'_>, existing: &Muzzle, muzzle: &Muzzle) -> Result<(), Refused> {
    if existing == muzzle {
        Ok(())
    } else {
        Err(read.refused(Why::Layout))
    }
}

#[derive(Default)]
struct Muzzles {
    list: Vec<Muzzle>,
}

impl Muzzles {
    fn add(&mut self, read: Reader<'_>, muzzle: Muzzle) -> Result<(), Refused> {
        match self
            .list
            .iter()
            .find(|existing| existing.pose == muzzle.pose)
        {
            Some(existing) => same_muzzle(read, existing, &muzzle),
            None => {
                self.list.push(muzzle);
                Ok(())
            }
        }
    }
}

fn muzzles(read: Reader<'_>) -> Result<Vec<Muzzle>, Refused> {
    let stationary = offsets(read.record("stationary muzzle offsets"), STATIONARY_MUZZLE)?;
    let moving = offsets(read.record("moving muzzle offsets"), MOVING_MUZZLE)?;
    let muzzle_reader = read.record("power beam muzzle");
    let definitions =
        muzzle_reader.records::<DEFINITION_BYTES>(POSE_DEFINITIONS, usize::from(POSE_COUNT))?;
    let mut muzzles = Muzzles::default();
    for entry in &map::MAP {
        let &[_, _, _, aim, lift, ..] = definitions
            .get(entry.id.index())
            .ok_or_else(|| muzzle_reader.refused(Why::Outside))?;
        let muzzle = Muzzle {
            pose: entry.key,
            aim: muzzle_aim(aim)?,
            lift,
            stationary,
            moving,
        };
        muzzles.add(muzzle_reader, muzzle)?;
    }
    Ok(muzzles.list)
}

fn impact(read: Reader<'_>, pools: &mut Pools) -> Result<Clip, Refused> {
    let impact = pools.clip(
        read,
        read.word(RomAddress::new(SHOTS, 0x867b))?,
        PowerClipId::Impact,
    )?;
    if impact.end == ClipEnding::Remove {
        Ok(impact)
    } else {
        Err(read.refused(Why::Layout))
    }
}

fn flight_clip(
    damage_reader: Reader<'_>,
    descriptor: RomAddress,
    pools: &mut Pools,
    heading: FiringDirection,
) -> Result<Clip, Refused> {
    let name = format!("power beam flight {heading:?}");
    let beam_reader = damage_reader.record(&name);
    let offset = direction_word_offset(heading).saturating_add(size_of::<u16>());
    let pointer = beam_reader.word(beam_reader.advance(descriptor, offset)?)?;
    pools.clip(beam_reader, pointer, PowerClipId::Flight(heading))
}

pub fn import(rom: Lorom<'_>) -> Result<Imported, Refused> {
    let read = Reader::new(rom, "power beam trail");
    for table in [0xb5bb, 0xb609] {
        check_trail_code(read, table)?;
    }
    let damage_reader = read.record("power beam damage");
    let descriptor = RomAddress::new(SHOTS, damage_reader.word(RomAddress::new(SHOTS, 0x83c1))?);
    let damage = Damage::try_from(damage_reader.word(descriptor)?)
        .map_err(|_| damage_reader.refused(Why::Range))?;
    let mut pools = Pools::default();
    let flight = headings(damage_reader, |heading| {
        flight_clip(damage_reader, descriptor, &mut pools, heading)
    })?;
    let impact_reader = damage_reader.record("power beam impact");
    let impact = impact(impact_reader, &mut pools)?;
    let muzzles = muzzles(impact_reader)?;
    let finished = pools.sheet.finish();
    let pictures = finished.places.iter().map(|place| place.offset).collect();
    let imported = Imported {
        content: Content {
            power: PowerBeam {
                sheet: finished.sheet,
                flight,
                impact,
                damage,
                trails: pools.trails,
                trail_presentation: data::assets::projectile::TrailPresentation::EndsImmediately,
            },
            muzzles,
        },
        places: Places {
            pictures,
            clips: pools.clip_places,
        },
    };
    validate(&imported.content)?;
    Ok(imported)
}

pub fn validate(content: &Content) -> Result<(), Refused> {
    content.validate().map_err(projectile_refusal)
}

fn projectile_refusal(error: data::assets::projectile::Invalid) -> Refused {
    use data::assets::projectile::Invalid;
    match error {
        Invalid::ClipLayout(id) => clip_refusal(id, Why::Layout),
        Invalid::ClipLink(id) => clip_refusal(id, Why::Unknown),
        Invalid::RepeatedMuzzle(_) => Refused::new("power beam muzzle", Why::Layout),
        Invalid::UnknownMuzzle(_) | Invalid::MissingMuzzle(_) => {
            Refused::new("power beam muzzle", Why::Unknown)
        }
    }
}

fn clip_refusal(id: PowerClipId, why: Why) -> Refused {
    match id {
        PowerClipId::Flight(heading) => {
            Refused::new(&format!("power beam flight {heading:?}"), why)
        }
        PowerClipId::Impact => Refused::new("power beam impact", why),
    }
}

fn headings<T>(
    read: Reader<'_>,
    mut make: impl FnMut(FiringDirection) -> Result<T, Refused>,
) -> Result<EnumMap<FiringDirection, T>, Refused> {
    let mut rows = EnumMap::default();
    for heading in FLIGHT_HEADINGS {
        rows[heading] = Some(make(heading)?);
    }
    rows.try_map(|_, row| row.ok_or_else(|| read.refused(Why::Layout)))
}

fn direction_word_offset(heading: FiringDirection) -> usize {
    usize::from(u8::from(Shot::Fires(heading))).saturating_mul(size_of::<u16>())
}

fn muzzle_aim(byte: u8) -> Result<MuzzleAim, Refused> {
    let shot =
        Shot::try_from(byte).map_err(|_| Refused::new("power beam muzzle aim", Why::Unknown))?;
    match shot {
        Shot::Fires(heading) => Ok(MuzzleAim::Aimed(heading)),
        Shot::Withheld(0x10) => Ok(MuzzleAim::PreviousAim),
        Shot::Withheld(_) => Ok(MuzzleAim::Forbidden),
    }
}

fn offsets(
    read: Reader<'_>,
    tables: Pair<RomAddress>,
) -> Result<EnumMap<FiringDirection, Offset>, Refused> {
    headings(read, |heading| {
        let bytes = direction_word_offset(heading);
        Ok(Offset {
            x: read.word(read.advance(tables.x, bytes)?)?.cast_signed(),
            y: read.word(read.advance(tables.y, bytes)?)?.cast_signed(),
        })
    })
}

struct ImportedClip {
    clip: Clip,
    frame_addresses: Vec<u16>,
    end_address: u16,
}

enum TrailSource {
    PowerBeam(PowerClipId),
    IntroMissile,
}

#[derive(Default)]
struct Pools {
    sheet: SheetBuilder,
    clip_places: Vec<ClipPlaces>,
    trails: Vec<TrailAppearance>,
}

fn repeat_from(read: Reader<'_>, at: RomAddress, starts: &[u16]) -> Result<ClipEnding, Refused> {
    let target = read.word(read.advance(at, 2)?)?;
    let index = starts
        .iter()
        .position(|&place| place == target)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    ClipFrame::new(index, starts.len())
        .map(ClipEnding::RepeatFrom)
        .ok_or_else(|| read.refused(Why::Range))
}

fn trail_appearance(
    read: Reader<'_>,
    id: PowerClipId,
    selector: u16,
) -> Result<TrailAppearance, Refused> {
    match id {
        PowerClipId::Impact => Ok(TrailAppearance::Inactive),
        PowerClipId::Flight(heading) => {
            if selector == 0 {
                flight_trail(read, heading)
            } else {
                Err(read.refused(Why::Unknown))
            }
        }
    }
}

fn flight_trail(read: Reader<'_>, heading: FiringDirection) -> Result<TrailAppearance, Refused> {
    let table = RomAddress::new(0x9b, read.word(RomAddress::new(0x9b, 0xa4b3))?);
    let offset = direction_word_offset(heading);
    let pointer = read.word(read.advance(table, offset)?)?;
    let [left_x, left_y, right_x, right_y] = read.array(RomAddress::new(0x9b, pointer))?;
    let signed_offset = |value| i16::from(i8::from_le_bytes([value])).wrapping_sub(4);
    Ok(TrailAppearance::PowerBeam(TrailOffsets {
        left: Offset {
            x: signed_offset(left_x),
            y: signed_offset(left_y),
        },
        right: Offset {
            x: signed_offset(right_x),
            y: signed_offset(right_y),
        },
    }))
}

impl Pools {
    fn trail(
        &mut self,
        read: Reader<'_>,
        id: PowerClipId,
        selector: u16,
    ) -> Result<PowerTrailId, Refused> {
        let appearance = trail_appearance(read, id, selector)?;
        match self
            .trails
            .iter()
            .position(|&existing| existing == appearance)
        {
            Some(index) => u16::try_from(index)
                .map(PowerTrailId)
                .map_err(|_| read.refused(Why::Range)),
            None => self.new_trail(read, appearance),
        }
    }

    fn new_trail(
        &mut self,
        read: Reader<'_>,
        appearance: TrailAppearance,
    ) -> Result<PowerTrailId, Refused> {
        let trail_id =
            PowerTrailId(u16::try_from(self.trails.len()).map_err(|_| read.refused(Why::Range))?);
        self.trails.push(appearance);
        Ok(trail_id)
    }

    fn clip(&mut self, read: Reader<'_>, start: u16, id: PowerClipId) -> Result<Clip, Refused> {
        let imported = self.read_clip(read, start, &TrailSource::PowerBeam(id))?;
        self.clip_places.push(ClipPlaces {
            id,
            frames: imported.frame_addresses,
            end: imported.end_address,
        });
        Ok(imported.clip)
    }

    fn read_clip(
        &mut self,
        read: Reader<'_>,
        start: u16,
        source: &TrailSource,
    ) -> Result<ImportedClip, Refused> {
        let mut list = FrameList::new(RomAddress::new(SHOTS, start), 4, SHOTS);
        let rows = std::iter::repeat(())
            .scan(&mut list, |rows, ()| self.next_row(read, rows, source))
            .collect::<Result<Vec<ClipRow>, Refused>>()?;
        let starts: Vec<u16> = rows.iter().map(|row| row.start).collect();
        let end = clip_end(read, list.place(), &starts)?;
        if rows.is_empty() {
            Err(read.refused(Why::Layout))
        } else {
            Ok(ImportedClip {
                clip: Clip {
                    frames: rows.into_iter().map(|row| row.frame).collect(),
                    end,
                },
                frame_addresses: starts,
                end_address: list.place().offset,
            })
        }
    }

    fn next_row(
        &mut self,
        read: Reader<'_>,
        list: &mut FrameList,
        source: &TrailSource,
    ) -> Option<Result<ClipRow, Refused>> {
        self.clip_row(read, list, source).transpose()
    }

    fn clip_row(
        &mut self,
        read: Reader<'_>,
        list: &mut FrameList,
        source: &TrailSource,
    ) -> Result<Option<ClipRow>, Refused> {
        let at = list.place();
        let Entry::Frame(frame) = list.entry(read)? else {
            return Ok(None);
        };
        let &[x, y, trail_low, trail_high] = read
            .bytes(read.advance(at, 4)?, 4)?
            .first_chunk()
            .ok_or_else(|| read.refused(Why::Outside))?;
        let selector = u16::from_le_bytes([trail_low, trail_high]);
        let trail_appearance = match source {
            &TrailSource::PowerBeam(id) => self.trail(read, id, selector)?,
            TrailSource::IntroMissile => PowerTrailId(0),
        };
        let picture = self.sheet.picture(read, frame.picture)?;
        Ok(Some(ClipRow {
            start: at.offset,
            frame: Frame {
                hold: FrameHold::try_from(frame.hold).map_err(|_| read.refused(Why::Range))?,
                picture,
                radius: Pair {
                    x: Radius(x),
                    y: Radius(y),
                },
                trail_appearance,
            },
        }))
    }
}

struct ClipRow {
    start: u16,
    frame: Frame,
}

fn clip_end(read: Reader<'_>, at: RomAddress, starts: &[u16]) -> Result<ClipEnding, Refused> {
    match read.word(at)? {
        0x822f => Ok(ClipEnding::Remove),
        0x8239 => repeat_from(read, at, starts),
        _ => Err(read.refused(Why::Unknown)),
    }
}

#[cfg(test)]
mod tests;

mod intro_missile;
pub use intro_missile::import_intro_missile;
