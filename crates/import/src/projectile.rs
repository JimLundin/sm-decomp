//! The power-beam asset importer. Original pointers and control words stay at this edge.

use crate::frames::{Entry, FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use crate::samus::rom_tables::{POSE_COUNT, POSE_DEFINITIONS};
use data::assets::projectile::{
    Clip, ClipEnd, ClipId, Content, Damage, Frame, Heading, Headings, Hold, Muzzle, MuzzleAim,
    Offset, PowerBeam, Radius, TrailAppearance, TrailAppearanceId, TrailOffsets,
};
use data::assets::samus::{FrameNumber, map};

const SHOTS: u8 = 0x93;
const TRAIL_CODE: u8 = 0x90;

/// Original places of one clip, for record decoding and reconstruction only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipPlaces {
    /// Its named identity.
    pub id: ClipId,
    /// Original addresses of its frames.
    pub frames: Vec<u16>,
    /// The place of its ending.
    pub end: u16,
}

/// Verification-only mapping; no engine record holds these pointers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// Original picture pointers, indexed by our sprite identifier.
    pub pictures: Vec<u16>,
    /// The original places of each named clip.
    pub clips: Vec<ClipPlaces>,
}

/// Content beside the original-place map used by the verifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    /// The engine's content records.
    pub content: Content,
    /// Mapping used only to decode and check original records.
    pub places: Places,
}

/// Import all ten flight headings, the common impact and every named pose's muzzle.
///
/// # Errors
///
/// Returns [`Refused`] for malformed content or inconsistent pose identities.
pub fn import(rom: Lorom<'_>) -> Result<Imported, Refused> {
    // These are the two ordinary family references, not the heading-offset table.
    // A zero first duration terminates before either a picture or command is consumed.
    let read = Reader::new(rom, "power beam trail");
    for table in [0xb5bb, 0xb609] {
        let animation = read.word(Place::new(TRAIL_CODE, table))?;
        if read.word(Place::new(TRAIL_CODE, animation))? != 0 {
            return Err(read.refused(Why::Layout));
        }
    }
    let read = read.record("power beam damage");
    let descriptor = Place::new(SHOTS, read.word(Place::new(SHOTS, 0x83c1))?);
    let damage = Damage::try_from(read.word(descriptor)?).map_err(|_| read.refused(Why::Range))?;
    let mut pools = Pools::new(read);
    let flight = headings(|heading| {
        let name = format!("power beam flight {heading:?}");
        let read = read.record(&name);
        let offset = direction_code(heading).wrapping_mul(2).wrapping_add(2);
        let pointer = read.word(read.advance(descriptor, usize::from(offset))?)?;
        pools.clip(read, pointer, ClipId::Flight(heading))
    })?;
    let read = read.record("power beam impact");
    let impact = pools.clip(read, read.word(Place::new(SHOTS, 0x867b))?, ClipId::Impact)?;
    if impact.end != ClipEnd::Remove {
        return Err(read.refused(Why::Layout));
    }
    let stationary = offsets(read.record("stationary muzzle offsets"), 0xc204, 0xc218)?;
    let moving = offsets(read.record("moving muzzle offsets"), 0xc22c, 0xc240)?;
    // Read complete records even though muzzle content uses only aim and unsigned lift.
    let read = read.record("power beam muzzle");
    let definitions = read.bytes(POSE_DEFINITIONS, POSE_COUNT.saturating_mul(8))?;
    let mut muzzles: Vec<Muzzle> = Vec::new();
    for entry in &map::MAP {
        let start = usize::from(entry.id.0).saturating_mul(8);
        let aim = definitions
            .get(start.saturating_add(3))
            .copied()
            .ok_or_else(|| read.refused(Why::Outside))?;
        let lift = definitions
            .get(start.saturating_add(4))
            .copied()
            .ok_or_else(|| read.refused(Why::Outside))?;
        let muzzle = Muzzle {
            pose: entry.key,
            aim: muzzle_aim(aim)?,
            lift,
            stationary: stationary.clone(),
            moving: moving.clone(),
        };
        if let Some(existing) = muzzles.iter().find(|existing| existing.pose == entry.key) {
            if existing != &muzzle {
                return Err(read.refused(Why::Layout));
            }
        } else {
            muzzles.push(muzzle);
        }
    }
    let (sheet, picture_places) = pools.sheet.finish();
    pools.places.pictures = picture_places
        .into_iter()
        .map(|place| place.offset)
        .collect();
    let imported = Imported {
        content: Content {
            power: PowerBeam {
                sheet,
                flight,
                impact,
                damage,
                trails: pools.trails,
                trail_presentation: data::assets::projectile::TrailPresentation::EndsImmediately,
            },
            muzzles,
        },
        places: pools.places,
    };
    validate(&imported.content)?;
    Ok(imported)
}

/// Check relations between owned records, including identifiers and repeat targets.
///
/// # Errors
///
/// Returns [`Refused`] when clips or pose descriptors cannot name valid content.
pub fn validate(content: &Content) -> Result<(), Refused> {
    let power = &content.power;
    headings(|heading| {
        validate_clip(
            power,
            power.flight.get(heading),
            &format!("power beam flight {heading:?}"),
        )
    })?;
    validate_clip(power, &power.impact, "power beam impact")?;
    if power.impact.end != ClipEnd::Remove {
        return Err(Refused::new("power beam impact", Why::Layout));
    }
    for (index, muzzle) in content.muzzles.iter().enumerate() {
        if content
            .muzzles
            .iter()
            .take(index)
            .any(|previous| previous.pose == muzzle.pose)
        {
            return Err(Refused::new("power beam muzzle", Why::Layout));
        }
        if !map::MAP.iter().any(|entry| entry.key == muzzle.pose) {
            return Err(Refused::new("power beam muzzle", Why::Unknown));
        }
    }
    if map::MAP
        .iter()
        .any(|entry| content.muzzle(entry.key).is_none())
    {
        return Err(Refused::new("power beam muzzle", Why::Unknown));
    }
    Ok(())
}

fn validate_clip(power: &PowerBeam, clip: &Clip, record: &str) -> Result<(), Refused> {
    if clip.frames.is_empty() {
        return Err(Refused::new(record, Why::Layout));
    }
    if let ClipEnd::RepeatFrom(from) = clip.end
        && usize::from(from.0) >= clip.frames.len()
    {
        return Err(Refused::new(record, Why::Unknown));
    }
    for frame in &clip.frames {
        if power.sheet.sprite(frame.picture).is_none()
            || power
                .trails
                .get(usize::from(frame.trail_appearance.0))
                .is_none()
        {
            return Err(Refused::new(record, Why::Unknown));
        }
    }
    Ok(())
}

fn headings<T>(
    mut make: impl FnMut(Heading) -> Result<T, Refused>,
) -> Result<Headings<T>, Refused> {
    Ok(Headings {
        up_facing_right: make(Heading::UpFacingRight)?,
        up_right: make(Heading::UpRight)?,
        right: make(Heading::Right)?,
        down_right: make(Heading::DownRight)?,
        down_facing_right: make(Heading::DownFacingRight)?,
        down_facing_left: make(Heading::DownFacingLeft)?,
        down_left: make(Heading::DownLeft)?,
        left: make(Heading::Left)?,
        up_left: make(Heading::UpLeft)?,
        up_facing_left: make(Heading::UpFacingLeft)?,
    })
}

const fn direction_code(heading: Heading) -> u16 {
    match heading {
        Heading::UpFacingRight => 0,
        Heading::UpRight => 1,
        Heading::Right => 2,
        Heading::DownRight => 3,
        Heading::DownFacingRight => 4,
        Heading::DownFacingLeft => 5,
        Heading::DownLeft => 6,
        Heading::Left => 7,
        Heading::UpLeft => 8,
        Heading::UpFacingLeft => 9,
    }
}

fn muzzle_aim(byte: u8) -> Result<MuzzleAim, Refused> {
    let heading = match byte {
        0 => Heading::UpFacingRight,
        1 => Heading::UpRight,
        2 => Heading::Right,
        3 => Heading::DownRight,
        4 => Heading::DownFacingRight,
        5 => Heading::DownFacingLeft,
        6 => Heading::DownLeft,
        7 => Heading::Left,
        8 => Heading::UpLeft,
        9 => Heading::UpFacingLeft,
        0x10 => return Ok(MuzzleAim::PreviousAim),
        0x11..=0xff => return Ok(MuzzleAim::Forbidden),
        0x0a..=0x0f => return Err(Refused::new("power beam muzzle aim", Why::Unknown)),
    };
    Ok(MuzzleAim::Aimed(heading))
}

fn offsets(read: Reader<'_>, x: u16, y: u16) -> Result<Headings<Offset>, Refused> {
    headings(|heading| {
        let bytes = usize::from(direction_code(heading).wrapping_mul(2));
        Ok(Offset {
            x: read
                .word(read.advance(Place::new(TRAIL_CODE, x), bytes)?)?
                .cast_signed(),
            y: read
                .word(read.advance(Place::new(TRAIL_CODE, y), bytes)?)?
                .cast_signed(),
        })
    })
}

struct Pools<'a> {
    sheet: SheetBuilder<'a>,
    places: Places,
    trails: Vec<TrailAppearance>,
}

impl<'a> Pools<'a> {
    fn new(read: Reader<'a>) -> Self {
        Self {
            sheet: SheetBuilder::new(read),
            places: Places::default(),
            trails: Vec::new(),
        }
    }

    fn trail(
        &mut self,
        read: Reader<'_>,
        id: ClipId,
        selector: u16,
    ) -> Result<TrailAppearanceId, Refused> {
        // The registered power family has one appearance per heading. A different selector
        // is not a registered appearance and must not alias neighbouring content.
        let appearance = match id {
            ClipId::Impact => TrailAppearance::Inactive,
            ClipId::Flight(heading) => {
                if selector != 0 {
                    return Err(read.refused(Why::Unknown));
                }
                let table = Place::new(0x9b, read.word(Place::new(0x9b, 0xa4b3))?);
                let offset = usize::from(direction_code(heading).wrapping_mul(2));
                let pointer = read.word(read.advance(table, offset)?)?;
                let bytes = read.bytes(Place::new(0x9b, pointer), 4)?;
                let [left_x, left_y, right_x, right_y] = *bytes
                    .first_chunk::<4>()
                    .ok_or_else(|| read.refused(Why::Outside))?;
                let offset = |value| i16::from(i8::from_le_bytes([value])).wrapping_sub(4);
                TrailAppearance::PowerBeam(TrailOffsets {
                    left: Offset {
                        x: offset(left_x),
                        y: offset(left_y),
                    },
                    right: Offset {
                        x: offset(right_x),
                        y: offset(right_y),
                    },
                })
            }
        };
        if let Some(index) = self
            .trails
            .iter()
            .position(|&existing| existing == appearance)
        {
            return u16::try_from(index)
                .map(TrailAppearanceId)
                .map_err(|_| read.refused(Why::Range));
        }
        let id = TrailAppearanceId(
            u16::try_from(self.trails.len()).map_err(|_| read.refused(Why::Range))?,
        );
        self.trails.push(appearance);
        Ok(id)
    }

    fn clip(&mut self, read: Reader<'_>, start: u16, id: ClipId) -> Result<Clip, Refused> {
        let (clip, frames, end) =
            self.read_clip(read, start, |pool, selector| pool.trail(read, id, selector))?;
        self.places.clips.push(ClipPlaces { id, frames, end });
        Ok(clip)
    }

    fn read_clip(
        &mut self,
        read: Reader<'_>,
        start: u16,
        mut trail: impl FnMut(&mut Self, u16) -> Result<TrailAppearanceId, Refused>,
    ) -> Result<(Clip, Vec<u16>, u16), Refused> {
        let mut list = FrameList::new(read, Place::new(SHOTS, start), 4, SHOTS);
        let mut frames = Vec::new();
        let mut starts = Vec::new();
        let end = loop {
            let at = list.place();
            let frame = match list.entry()? {
                Entry::Control(0x822f) => break ClipEnd::Remove,
                Entry::Control(0x8239) => {
                    let target = read.word(read.advance(at, 2)?)?;
                    let index = starts
                        .iter()
                        .position(|&place| place == target)
                        .ok_or_else(|| read.refused(Why::Unknown))?;
                    break ClipEnd::RepeatFrom(FrameNumber(
                        u16::try_from(index).map_err(|_| read.refused(Why::Range))?,
                    ));
                }
                Entry::Control(_) => return Err(read.refused(Why::Unknown)),
                Entry::Frame(frame) => frame,
            };
            let &[x, y, trail_low, trail_high] = read
                .bytes(read.advance(at, 4)?, 4)?
                .first_chunk()
                .ok_or_else(|| read.refused(Why::Outside))?;
            let trail_appearance = trail(self, u16::from_le_bytes([trail_low, trail_high]))?;
            let picture = self.sheet.picture(frame.picture, read.name())?;
            starts.push(at.offset);
            frames.push(Frame {
                hold: Hold::try_from(frame.hold).map_err(|_| read.refused(Why::Range))?,
                picture,
                radius: Radius { x, y },
                trail_appearance,
            });
        };
        if frames.is_empty() {
            return Err(read.refused(Why::Layout));
        }
        Ok((Clip { frames, end }, starts, list.place().offset))
    }
}

#[cfg(test)]
mod tests;

mod intro_missile;
pub use intro_missile::import_intro_missile;
