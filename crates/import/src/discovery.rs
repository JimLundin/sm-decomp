use crate::frames::{FrameList, SheetBuilder};
use crate::reader::{Reader, Refused, RomAddress, Why};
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

struct ShellHatch {
    clip: Clip,
    release_at: u16,
}

struct Fragment {
    anchor: RoomPoint,
    flight: Flight,
}

struct FragmentSource {
    anchor_x: u16,
    anchor_y: u16,
    picture: u16,
    drift: u16,
}

const FRAGMENT_SOURCES: [FragmentSource; 6] = [
    FragmentSource {
        anchor_x: 0xa97c,
        anchor_y: 0xa97e,
        picture: 0xcd3b,
        drift: 0xa9ea,
    },
    FragmentSource {
        anchor_x: 0xa980,
        anchor_y: 0xa982,
        picture: 0xcd43,
        drift: 0xa9ee,
    },
    FragmentSource {
        anchor_x: 0xa984,
        anchor_y: 0xa986,
        picture: 0xcd4b,
        drift: 0xa9f2,
    },
    FragmentSource {
        anchor_x: 0xa988,
        anchor_y: 0xa98a,
        picture: 0xcd53,
        drift: 0xa9f6,
    },
    FragmentSource {
        anchor_x: 0xa98c,
        anchor_y: 0xa98e,
        picture: 0xcd5b,
        drift: 0xa9fa,
    },
    FragmentSource {
        anchor_x: 0xa990,
        anchor_y: 0xa992,
        picture: 0xcd63,
        drift: 0xa9fe,
    },
];

struct DropSource {
    drift: u16,
    track_start: u16,
    steps: u16,
}

const DROP_TRACKS: [DropSource; 4] = [
    DropSource {
        drift: 0xab35,
        track_start: 0xac41,
        steps: 69,
    },
    DropSource {
        drift: 0xab39,
        track_start: 0xab49,
        steps: 62,
    },
    DropSource {
        drift: 0xab3d,
        track_start: 0xac41,
        steps: 69,
    },
    DropSource {
        drift: 0xab41,
        track_start: 0xab49,
        steps: 62,
    },
];

struct AdmittedFlight {
    sprite: SpriteRef,
    drift: Offset,
    track: Track,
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

    fn checked(self, palette: PaletteRef, read: Reader<'_>) -> Result<AdmittedFlight, Refused> {
        let track = Track::new(self.path)
            .ok_or_else(|| read.record("discovery motion").refused(Why::Range))?;
        Ok(AdmittedFlight {
            sprite: sprite(self.picture, palette),
            drift: self.drift,
            track,
        })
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
    drawings: SheetBuilder,
}

impl SceneReader<'_> {
    fn value(&self, at: u16) -> Result<u16, Refused> {
        self.read.word(RomAddress::new(LIST_BANK, at))
    }

    fn picture(&mut self, at: u16) -> Result<DrawingRef, Refused> {
        let address = RomAddress::new(ART_BANK, self.value(at)?);
        let data::assets::samus::SpriteId(id) = self.drawings.drawing(self.read, address)?;
        Ok(DrawingRef(id))
    }

    fn frame(&mut self, at: u16) -> Result<Frame, Refused> {
        let mut list = Self::frame_list(at);
        self.read_frame(&mut list)
    }

    const fn frame_list(at: u16) -> FrameList {
        FrameList::new(RomAddress::new(LIST_BANK, at), 0, ART_BANK)
    }

    fn read_frame(&mut self, list: &mut FrameList) -> Result<Frame, Refused> {
        let frame = list.frame(self.read)?;
        let hold = Frames::new(frame.duration(self.read)?.get())
            .ok_or_else(|| self.read.record("discovery hold").refused(Why::Range))?;
        let data::assets::samus::SpriteId(id) = self.drawings.drawing(self.read, frame.picture)?;
        Ok(Frame {
            picture: DrawingRef(id),
            hold,
        })
    }

    fn clip(&mut self, at: u16, count: u16) -> Result<Clip, Refused> {
        let mut list = Self::frame_list(at);
        let first = self.read_frame(&mut list)?;
        let rest = (1..count)
            .map(|_| self.read_frame(&mut list))
            .collect::<Result<Vec<Frame>, Refused>>()?;
        let clip = Clip { first, rest };
        let _ = duration(self.read, &clip)?;
        Ok(clip)
    }

    fn check_hatch_markers(&self) -> Result<(), Refused> {
        if self.value(0xcb3f)? != 0x94d6
            || self.value(0xcb53)? != 0x94c3
            || self.value(0xcb55)? != 0xcb43
            || self.value(0xcb73)? != 0xa918
            || self.value(0xcb91)? != 0xb33e
        {
            Err(self
                .read
                .record("discovery hatch markers")
                .refused(Why::Layout))
        } else {
            Ok(())
        }
    }

    fn rocking_repeats(&self) -> Result<u16, Refused> {
        let repeats = self.value(0xcb41)?;
        if (1..=128).contains(&repeats) {
            Ok(repeats)
        } else {
            Err(self
                .read
                .record("discovery rocking repeats")
                .refused(Why::Range))
        }
    }

    fn hatch(&mut self) -> Result<ShellHatch, Refused> {
        let first = self.frame(0xcb3b)?;
        self.check_hatch_markers()?;
        let repeats = self.rocking_repeats()?;
        let rocking = self.frames(0xcb43..0xcb53)?;
        let rocked = std::iter::repeat_n(rocking, usize::from(repeats)).flatten();
        let rest = rocked.chain(self.frames(0xcb57..0xcb73)?).collect();
        let held = Clip { first, rest };
        let release = duration(self.read, &held)?;
        let hatch = Clip {
            first: held.first,
            rest: held
                .rest
                .into_iter()
                .chain(self.frames(0xcb75..0xcb91)?)
                .collect(),
        };
        if release >= duration(self.read, &hatch)? {
            Err(self
                .read
                .record("discovery release outside hatch")
                .refused(Why::Range))
        } else {
            Ok(ShellHatch {
                clip: hatch,
                release_at: release,
            })
        }
    }

    fn frames(&mut self, addresses: core::ops::Range<u16>) -> Result<Vec<Frame>, Refused> {
        addresses.step_by(4).map(|at| self.frame(at)).collect()
    }

    fn fragments(&mut self) -> Result<Vec<Fragment>, Refused> {
        let scatter_origin = self.point(0xa966, 0xa970)?;
        FRAGMENT_SOURCES
            .iter()
            .map(|source| self.fragment(scatter_origin, source))
            .collect()
    }

    fn fragment(
        &mut self,
        scatter_origin: RoomPoint,
        source: &FragmentSource,
    ) -> Result<Fragment, Refused> {
        let anchor = shifted(
            self.read,
            self.point(source.anchor_x, source.anchor_y)?,
            scatter_origin,
        )?;
        let flight = Flight {
            picture: self.picture(source.picture)?,
            drift: self.offset(source.drift)?,
            path: self.path(0xaa02, 38)?,
        };
        check_flight(self.read, anchor, &flight)?;
        Ok(Fragment { anchor, flight })
    }

    fn droplets(&mut self, home: RoomPoint) -> Result<Vec<Flight>, Refused> {
        DROP_TRACKS
            .iter()
            .map(|source| self.droplet(home, source))
            .collect()
    }

    fn droplet(&mut self, home: RoomPoint, source: &DropSource) -> Result<Flight, Refused> {
        let flight = Flight {
            picture: self.picture(0xcd6b)?,
            drift: self.offset(source.drift)?,
            path: self.path(source.track_start, source.steps)?,
        };
        flight.check_descent(self.read)?;
        check_flight(self.read, home, &flight)?;
        Ok(flight)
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

    fn palette(&self) -> Result<PaletteRef, Refused> {
        let palette = self.value(0xa976)? >> 9;
        if palette > 7 {
            Err(self.read.record("discovery palette").refused(Why::Range))
        } else {
            Ok(PaletteRef(palette))
        }
    }

    fn home(&self) -> Result<RoomPoint, Refused> {
        let home = self.point(0xa8d6, 0xa8dc)?;
        if home == self.point(0xba4c, 0xba52)? {
            Ok(home)
        } else {
            Err(self
                .read
                .record("discovery egg and baby home")
                .refused(Why::Layout))
        }
    }

    fn point(&self, x: u16, y: u16) -> Result<RoomPoint, Refused> {
        Ok(Pair {
            x: Coord(i32::from(self.value(x)?.cast_signed()) << 16),
            y: Coord(i32::from(self.value(y)?.cast_signed()) << 16),
        })
    }
}

fn duration(read: Reader<'_>, clip: &Clip) -> Result<u16, Refused> {
    let first = clip.first.hold.get();
    clip.rest
        .iter()
        .try_fold(first, |sum, &frame| add_hold(read, sum, frame))
}

fn add_hold(read: Reader<'_>, sum: u16, frame: Frame) -> Result<u16, Refused> {
    sum.checked_add(frame.hold.get())
        .ok_or_else(|| read.record("discovery clip duration").refused(Why::Range))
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
    let Offset(drift) = flight.drift;
    let _end = flight
        .path
        .iter()
        .try_fold(start, |at, &Offset(step)| moved(read, at, drift, step))?;
    Ok(())
}

fn moved(read: Reader<'_>, at: RoomPoint, drift: i32, step: i32) -> Result<RoomPoint, Refused> {
    shifted(
        read,
        at,
        Pair {
            x: Coord(drift),
            y: Coord(step),
        },
    )
}

fn fragment_content(
    read: Reader<'_>,
    palette: PaletteRef,
    Fragment { anchor, flight }: Fragment,
) -> Result<FragmentContent, Refused> {
    let admitted = flight.checked(palette, read)?;
    Ok(FragmentContent {
        anchor,
        sprite: admitted.sprite,
        drift: admitted.drift,
        track: admitted.track,
    })
}

fn droplet_content(
    read: Reader<'_>,
    palette: PaletteRef,
    flight: Flight,
) -> Result<DropletContent, Refused> {
    let admitted = flight.checked(palette, read)?;
    Ok(DropletContent {
        sprite: admitted.sprite,
        drift: admitted.drift,
        track: admitted.track,
    })
}

fn scene_reader(read: Reader<'_>) -> SceneReader<'_> {
    SceneReader {
        read,
        drawings: SheetBuilder::default(),
    }
}

pub fn load(rom: Lorom<'_>) -> Result<Scene, Refused> {
    let read = Reader::new(rom, "discovery");
    let mut scene_reader = scene_reader(read);
    let home = scene_reader.home()?;
    let hatch = scene_reader.hatch()?;
    let closed = scene_reader.picture(0xcb35)?;
    let spent = scene_reader.picture(0xcb99)?;
    let pulse = scene_reader.clip(0xcc2b, 4)?;
    let splash = scene_reader.clip(0xcd71, 4)?;
    let fragments = scene_reader.fragments()?;
    let drops = scene_reader.droplets(home)?;
    let palette_ref = scene_reader.palette()?;
    let [hatch_sound, cry_sound] = crate::audio::discovery_offers(rom)?;
    let content = DiscoveryScene {
        home,
        shell: ShellPictures {
            closed: sprite(closed, palette_ref),
            hatch: hatch.clip.program(palette_ref, Step::End),
            spent: sprite(spent, palette_ref),
            scatter_at: hatch.release_at,
            release_at: hatch.release_at,
        },
        baby: pulse.program(palette_ref, Step::Goto(StepIndex(0))),
        fragments: fragments
            .into_iter()
            .map(|fragment| fragment_content(scene_reader.read, palette_ref, fragment))
            .collect::<Result<Vec<FragmentContent>, Refused>>()?,
        droplets: drops
            .into_iter()
            .map(|flight| droplet_content(scene_reader.read, palette_ref, flight))
            .collect::<Result<Vec<DropletContent>, Refused>>()?,
        splash: splash.program(palette_ref, Step::End),
        hatch_sound,
        cry_sound,
    };
    Ok(Scene {
        scene: content,
        art: scene_reader.drawings.finish().sheet.sprites,
    })
}
