//! Read discovery's finite animation, signed particle paths, sprite maps and sound offers.

use crate::frames::{FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::discovery::{Clip, Coord, Flight, Frame, Offset, Pair, RoomPoint, Scene};

const LIST_BANK: u8 = 0x8b;
const ART_BANK: u8 = 0x8c;

struct SceneReader<'a> {
    read: Reader<'a>,
    drawings: SheetBuilder<'a>,
}

impl<'a> SceneReader<'a> {
    fn value(&self, at: u16) -> Result<u16, Refused> {
        self.read.word(Place::new(LIST_BANK, at))
    }

    fn picture(&mut self, at: u16) -> Result<u16, Refused> {
        let address = Place::new(ART_BANK, self.value(at)?);
        Ok(self.drawings.drawing(address, self.read.name())?.0)
    }

    fn frame(&mut self, at: u16) -> Result<Frame, Refused> {
        let mut list = self.frame_list(at);
        self.read_frame(&mut list)
    }

    const fn frame_list(&self, at: u16) -> FrameList<'a> {
        FrameList::new(self.read, Place::new(LIST_BANK, at), 0, ART_BANK)
    }

    fn read_frame(&mut self, list: &mut FrameList<'_>) -> Result<Frame, Refused> {
        let frame = list.frame()?;
        let hold = frame.duration(self.read)?;
        let picture = self.drawings.drawing(frame.picture, self.read.name())?.0;
        Ok(Frame { picture, hold })
    }

    fn clip(&mut self, at: u16, count: u16) -> Result<Clip, Refused> {
        let mut list = self.frame_list(at);
        let first = self.read_frame(&mut list)?;
        let rest = (1..count)
            .map(|_| self.read_frame(&mut list))
            .collect::<Result<_, _>>()?;
        let clip = Clip { first, rest };
        duration(self.read, &clip)?;
        Ok(clip)
    }

    // The data between the closed and spent loops is finite. Expand only the
    // authored rocking group, retaining its actual repeat count and the scatter cue.
    fn hatch(&mut self) -> Result<(Clip, u16), Refused> {
        let first = self.frame(0xcb3b)?;
        if self.value(0xcb3f)? != 0x94d6
            || self.value(0xcb53)? != 0x94c3
            || self.value(0xcb55)? != 0xcb43
            || self.value(0xcb73)? != 0xa918
            || self.value(0xcb91)? != 0xb33e
        {
            return Err(self
                .read
                .record("discovery hatch markers")
                .refused(Why::Layout));
        }
        let repeats = self.value(0xcb41)?;
        if !(1..=128).contains(&repeats) {
            return Err(self
                .read
                .record("discovery rocking repeats")
                .refused(Why::Range));
        }
        let mut rest = Vec::new();
        let rocking = (0xcb43..0xcb53)
            .step_by(4)
            .map(|at| self.frame(at))
            .collect::<Result<Vec<_>, _>>()?;
        for _ in 0..repeats {
            rest.extend_from_slice(&rocking);
        }
        for at in (0xcb57..0xcb73).step_by(4) {
            rest.push(self.frame(at)?);
        }
        let mut hatch = Clip { first, rest };
        let release = duration(self.read, &hatch)?;
        for at in (0xcb75..0xcb91).step_by(4) {
            hatch.rest.push(self.frame(at)?);
        }
        if release >= duration(self.read, &hatch)? {
            return Err(self
                .read
                .record("discovery release outside hatch")
                .refused(Why::Range));
        }
        Ok((hatch, release))
    }

    fn offset(&self, at: u16) -> Result<Offset, Refused> {
        let whole = self.value(at)?;
        let fraction = self.value(at.wrapping_add(2))?;
        Ok(Offset(
            (i32::from(whole.cast_signed()) << 16) | i32::from(fraction),
        ))
    }

    fn path(&self, at: u16, steps: u16) -> Result<Vec<Offset>, Refused> {
        (0..steps)
            .map(|i| self.offset(at.wrapping_add(i.wrapping_mul(4))))
            .collect()
    }

    fn point(&self, x: u16, y: u16) -> Result<RoomPoint, Refused> {
        Ok(Pair {
            x: Coord(i32::from(self.value(x)?.cast_signed()) << 16),
            y: Coord(i32::from(self.value(y)?.cast_signed()) << 16),
        })
    }
}

fn duration(read: Reader<'_>, clip: &Clip) -> Result<u16, Refused> {
    clip.rest
        .iter()
        .try_fold(clip.first.hold.get(), |sum, frame| {
            sum.checked_add(frame.hold.get())
                .ok_or_else(|| read.record("discovery clip duration").refused(Why::Range))
        })
}

fn shifted(read: Reader<'_>, point: RoomPoint, offset: RoomPoint) -> Result<RoomPoint, Refused> {
    let axis = |at: Coord, by: Coord| {
        at.0.checked_add(by.0)
            .map(Coord)
            .ok_or_else(|| read.record("discovery anchor").refused(Why::Range))
    };
    Ok(Pair {
        x: axis(point.x, offset.x)?,
        y: axis(point.y, offset.y)?,
    })
}

fn check_flight(read: Reader<'_>, start: RoomPoint, flight: &Flight) -> Result<(), Refused> {
    let mut at = start;
    for step in &flight.path {
        at = shifted(
            read,
            at,
            Pair {
                x: Coord(flight.drift.0),
                y: Coord(step.0),
            },
        )?;
    }
    Ok(())
}

/// Import the scene's checked drawing and motion content.
///
/// # Errors
/// Refuses invalid picture data, durations, markers or motion outside the room coordinate range.
pub fn load(rom: Lorom<'_>) -> Result<Scene, Refused> {
    let read = Reader::new(rom, "discovery");
    let mut read = SceneReader {
        read,
        drawings: SheetBuilder::new(read),
    };
    let home = read.point(0xa8d6, 0xa8dc)?;
    if home != read.point(0xba4c, 0xba52)? {
        return Err(read
            .read
            .record("discovery egg and baby home")
            .refused(Why::Layout));
    }
    let (hatch, release_at) = read.hatch()?;
    let closed = read.picture(0xcb35)?;
    let spent = read.picture(0xcb99)?;
    let pulse = read.clip(0xcc2b, 4)?;
    let splash = read.clip(0xcd71, 4)?;
    let scatter_origin = read.point(0xa966, 0xa970)?;
    let mut fragments = Vec::new();
    for i in 0..6_u16 {
        let entry = i.wrapping_mul(4);
        let anchor = shifted(
            read.read,
            read.point(
                0xa97c_u16.wrapping_add(entry),
                0xa97e_u16.wrapping_add(entry),
            )?,
            scatter_origin,
        )?;
        let flight = Flight {
            picture: read.picture(0xcd3b_u16.wrapping_add(i.wrapping_mul(8)))?,
            drift: read.offset(0xa9ea_u16.wrapping_add(entry))?,
            path: read.path(0xaa02, 38)?,
        };
        check_flight(read.read, anchor, &flight)?;
        fragments.push((anchor, flight));
    }
    let mut drops = Vec::new();
    for (i, (at, steps)) in (0..4_u16).zip([(0xac41, 69), (0xab49, 62), (0xac41, 69), (0xab49, 62)])
    {
        let flight = Flight {
            picture: read.picture(0xcd6b)?,
            drift: read.offset(0xab35_u16.wrapping_add(i.wrapping_mul(4)))?,
            path: read.path(at, steps)?,
        };
        if flight.path.last().is_none_or(|step| step.0 <= 0) {
            return Err(read
                .read
                .record("discovery droplet descent")
                .refused(Why::Range));
        }
        check_flight(read.read, home, &flight)?;
        drops.push(flight);
    }
    let palette = u8::try_from(read.value(0xa976)? >> 9)
        .map_err(|_| read.read.record("discovery palette").refused(Why::Range))?;
    if palette > 7 {
        return Err(read.read.record("discovery palette").refused(Why::Range));
    }
    let sound = |at| {
        u8::try_from(read.value(at)?)
            .map_err(|_| read.read.record("discovery sound").refused(Why::Range))
    };
    let hatch_sound = sound(0xa950)?;
    let cry = sound(0xbaa0)?;
    Ok(Scene {
        home,
        closed,
        hatch,
        release_at,
        spent,
        pulse,
        fragments,
        drops,
        splash,
        palette,
        hatch_sound,
        cry,
        drawings: read.drawings.finish().0.sprites,
    })
}
