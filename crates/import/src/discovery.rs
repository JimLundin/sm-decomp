use crate::frames::{FrameList, SheetBuilder};
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::discovery::Scene;
use scenes::discovery::{
    scene::{
        DiscoveryScene, DrawingRef, DropletContent, FragmentContent, PaletteRef, PictureShow,
        ShellPictures, SpriteRef, Track,
    },
    state::{Coord, Offset, RoomPoint},
};
use types::Pair;
use types::program::clip;
use types::program::{Frames, Program, Step, StepIndex};

const LIST_BANK: u8 = 0x8b;
const ART_BANK: u8 = 0x8c;

#[derive(Clone, Copy)]
struct Frame {
    picture: DrawingRef,
    hold: Frames,
}

struct Clip {
    first: Frame,
    rest: Vec<Frame>,
}

struct Flight {
    picture: DrawingRef,
    drift: Offset,
    path: Vec<Offset>,
}

const fn sprite(drawing: DrawingRef, palette: PaletteRef) -> SpriteRef {
    SpriteRef { drawing, palette }
}

impl Flight {
    fn check_descent(&self, read: Reader<'_>) -> Result<(), Refused> {
        if matches!(self.path.last(), Some(step) if step.0 > 0) {
            Ok(())
        } else {
            Err(read.record("discovery droplet descent").refused(Why::Range))
        }
    }

    fn checked(
        self,
        palette: PaletteRef,
        read: Reader<'_>,
    ) -> Result<(SpriteRef, Offset, Track), Refused> {
        let track = Track::new(self.path)
            .ok_or_else(|| read.record("discovery motion").refused(Why::Range))?;
        Ok((sprite(self.picture, palette), self.drift, track))
    }
}

impl Clip {
    fn program(self, palette: PaletteRef, end: Step<clip::Clip<SpriteRef>>) -> PictureShow {
        let rows = core::iter::once(self.first)
            .chain(self.rest)
            .map(|frame| clip::show(sprite(frame.picture, palette), frame.hold))
            .chain(core::iter::once(end))
            .collect();
        Program(rows)
    }
}

struct SceneReader<'a> {
    read: Reader<'a>,
    drawings: SheetBuilder<'a>,
}

impl<'a> SceneReader<'a> {
    fn value(&self, at: u16) -> Result<u16, Refused> {
        self.read.word(Place::new(LIST_BANK, at))
    }

    fn picture(&mut self, at: u16) -> Result<DrawingRef, Refused> {
        let address = Place::new(ART_BANK, self.value(at)?);
        let data::assets::samus::SpriteId(id) = self.drawings.drawing(address, self.read.name())?;
        Ok(DrawingRef(id))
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
        let hold = Frames::new(frame.duration(self.read)?.get())
            .ok_or_else(|| self.read.record("discovery hold").refused(Why::Range))?;
        let data::assets::samus::SpriteId(id) =
            self.drawings.drawing(frame.picture, self.read.name())?;
        Ok(Frame {
            picture: DrawingRef(id),
            hold,
        })
    }

    fn clip(&mut self, at: u16, count: u16) -> Result<Clip, Refused> {
        let mut list = self.frame_list(at);
        let first = self.read_frame(&mut list)?;
        let rest = (1..count)
            .map(|_| self.read_frame(&mut list))
            .collect::<Result<_, _>>()?;
        let clip = Clip { first, rest };
        let _ = duration(self.read, &clip)?;
        Ok(clip)
    }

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
        let rocking = self.frames(0xcb43..0xcb53)?;
        for _ in 0..repeats {
            rest.extend_from_slice(&rocking);
        }
        rest.extend(self.frames(0xcb57..0xcb73)?);
        let mut hatch = Clip { first, rest };
        let release = duration(self.read, &hatch)?;
        hatch.rest.extend(self.frames(0xcb75..0xcb91)?);
        if release >= duration(self.read, &hatch)? {
            Err(self
                .read
                .record("discovery release outside hatch")
                .refused(Why::Range))
        } else {
            Ok((hatch, release))
        }
    }

    fn frames(&mut self, addresses: core::ops::Range<u16>) -> Result<Vec<Frame>, Refused> {
        addresses.step_by(4).map(|at| self.frame(at)).collect()
    }

    fn fragments(&mut self) -> Result<Vec<(RoomPoint, Flight)>, Refused> {
        let scatter_origin = self.point(0xa966, 0xa970)?;
        let mut fragments = Vec::new();
        for i in 0..6_u16 {
            let entry = i.wrapping_mul(4);
            let anchor = shifted(
                self.read,
                self.point(
                    0xa97c_u16.wrapping_add(entry),
                    0xa97e_u16.wrapping_add(entry),
                )?,
                scatter_origin,
            )?;
            let flight = Flight {
                picture: self.picture(0xcd3b_u16.wrapping_add(i.wrapping_mul(8)))?,
                drift: self.offset(0xa9ea_u16.wrapping_add(entry))?,
                path: self.path(0xaa02, 38)?,
            };
            check_flight(self.read, anchor, &flight)?;
            fragments.push((anchor, flight));
        }
        Ok(fragments)
    }

    fn droplets(&mut self, home: RoomPoint) -> Result<Vec<Flight>, Refused> {
        let mut drops = Vec::new();
        for (i, (at, steps)) in
            (0..4_u16).zip([(0xac41, 69), (0xab49, 62), (0xac41, 69), (0xab49, 62)])
        {
            let flight = Flight {
                picture: self.picture(0xcd6b)?,
                drift: self.offset(0xab35_u16.wrapping_add(i.wrapping_mul(4)))?,
                path: self.path(at, steps)?,
            };
            flight.check_descent(self.read)?;
            check_flight(self.read, home, &flight)?;
            drops.push(flight);
        }
        Ok(drops)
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
    let axis = |Coord(at), Coord(by)| {
        at.checked_add(by)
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
    let Offset(drift) = flight.drift;
    for &Offset(step) in &flight.path {
        at = shifted(
            read,
            at,
            Pair {
                x: Coord(drift),
                y: Coord(step),
            },
        )?;
    }
    Ok(())
}

pub fn load(rom: Lorom<'_>) -> Result<Scene, Refused> {
    let read = Reader::new(rom, "discovery");
    let mut scene_reader = SceneReader {
        read,
        drawings: SheetBuilder::new(read),
    };
    let home = scene_reader.point(0xa8d6, 0xa8dc)?;
    if home != scene_reader.point(0xba4c, 0xba52)? {
        return Err(scene_reader
            .read
            .record("discovery egg and baby home")
            .refused(Why::Layout));
    }
    let (hatch, release_at) = scene_reader.hatch()?;
    let closed = scene_reader.picture(0xcb35)?;
    let spent = scene_reader.picture(0xcb99)?;
    let pulse = scene_reader.clip(0xcc2b, 4)?;
    let splash = scene_reader.clip(0xcd71, 4)?;
    let fragments = scene_reader.fragments()?;
    let drops = scene_reader.droplets(home)?;
    let palette = u8::try_from(scene_reader.value(0xa976)? >> 9).map_err(|_| {
        scene_reader
            .read
            .record("discovery palette")
            .refused(Why::Range)
    })?;
    if palette > 7 {
        return Err(scene_reader
            .read
            .record("discovery palette")
            .refused(Why::Range));
    }
    let [hatch_sound, cry_sound] = crate::audio::discovery_offers(rom)?;
    let palette_ref = PaletteRef(u16::from(palette));
    let content = DiscoveryScene {
        home,
        shell: ShellPictures {
            closed: sprite(closed, palette_ref),
            hatch: hatch.program(palette_ref, Step::End),
            spent: sprite(spent, palette_ref),
            scatter_at: release_at,
            release_at,
        },
        baby: pulse.program(palette_ref, Step::Goto(StepIndex(0))),
        fragments: fragments
            .into_iter()
            .map(|(anchor, flight)| {
                let (sprite, drift, track) = flight.checked(palette_ref, scene_reader.read)?;
                Ok(FragmentContent {
                    anchor,
                    sprite,
                    drift,
                    track,
                })
            })
            .collect::<Result<Vec<FragmentContent>, Refused>>()?,
        droplets: drops
            .into_iter()
            .map(|flight| {
                let (sprite, drift, track) = flight.checked(palette_ref, scene_reader.read)?;
                Ok(DropletContent {
                    sprite,
                    drift,
                    track,
                })
            })
            .collect::<Result<Vec<DropletContent>, Refused>>()?,
        splash: splash.program(palette_ref, Step::End),
        hatch_sound,
        cry_sound,
    };
    let (sheet, _) = scene_reader.drawings.finish();
    Ok(Scene {
        scene: content,
        art: sheet.sprites,
    })
}
