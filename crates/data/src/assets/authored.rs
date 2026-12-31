use super::art::{RowColours, Tile, TileSheet};
use super::audio::{Content, EffectOffer, Instrument, SampleSource};
use render::sprite::{SpriteFigure, SpriteLook, SpriteSize};
use types::program::{Frames, Program, Step, StepIndex, clip};
use types::room_cell::{CellKind, DoorMark, DoorPlace, Mark, RoomCell, RoomMarkFlag};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub width: u8,
    pub cells: Vec<Cell>,
    pub doors: Vec<tilemap::DoorExit>,
    pub radius: types::Radius,
    pub sprites: render::budget::Rules,
    pub art: Art,
    pub frames: Vec<Frame>,
    pub score: Content,
    pub echo_delay: u8,
    pub sounds: Sounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Air,
    Solid,
    Door(DoorPlace),
}

impl From<Cell> for RoomCell {
    fn from(cell: Cell) -> Self {
        let look = types::Look::default();
        match cell {
            Cell::Air => Self {
                kind: CellKind::Air,
                mark: Mark::Number(0),
                look,
            },
            Cell::Solid => Self {
                kind: CellKind::Solid,
                mark: Mark::Number(0),
                look,
            },
            Cell::Door(door) => Self {
                kind: CellKind::Door,
                mark: Mark::Door(DoorMark {
                    door,
                    flag: RoomMarkFlag::Clear,
                }),
                look,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Sounds {
    pub instruments: Vec<Instrument>,
    pub samples: Vec<SampleSource>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Art {
    pub tiles: TileSheet,
    pub colours: Vec<RowColours>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub hold: Frames,
    pub show: Show,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Show {
    pub figure: SpriteFigure,
    pub cue: Option<EffectOffer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Geometry,
    Door(DoorPlace),
    EmptyClip,
    Picture(SpriteLook),
    Ink,
    Sample,
    Cue(EffectOffer),
}

impl Sounds {
    pub fn validate(&self) -> Result<(), Fault> {
        let missing = self
            .instruments
            .iter()
            .any(|instrument| self.samples.get(instrument.sample.index()).is_none());
        let invalid = self.samples.iter().any(|sample| {
            sample.frames == 0 || matches!(sample.loop_from, Some(start) if start >= sample.frames)
        });
        if missing || invalid {
            Err(Fault::Sample)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink<'a> {
    pub tile: &'a Tile,
    pub colours: &'a RowColours,
}

impl Art {
    #[must_use]
    pub fn piece(&self, look: SpriteLook) -> Option<Ink<'_>> {
        match look.size {
            SpriteSize::Large => None,
            SpriteSize::Small => Some(Ink {
                tile: self.tiles.as_slice().get(usize::from(look.picture.get()))?,
                colours: self.colours.get(usize::from(look.colour_row.get()))?,
            }),
        }
    }

    pub fn animation(
        &self,
        frames: Vec<Frame>,
        score: &Content,
    ) -> Result<Program<clip::Clip<Show>>, Fault> {
        if frames.is_empty() {
            return Err(Fault::EmptyClip);
        }
        if !self.tiles.is_4bpp() {
            return Err(Fault::Ink);
        }
        let steps = frames.into_iter().map(|frame| self.step(frame, score));
        let restart = std::iter::once(Ok(Step::Goto(StepIndex(0))));
        steps
            .chain(restart)
            .collect::<Result<Vec<_>, _>>()
            .map(Program)
    }

    fn step(
        &self,
        Frame { hold, show }: Frame,
        score: &Content,
    ) -> Result<Step<clip::Clip<Show>>, Fault> {
        for piece in show.figure.pieces() {
            let _ = self.piece(piece.look).ok_or(Fault::Picture(piece.look))?;
        }
        if let Some(cue) = show.cue {
            let _ = score
                .effect_bank
                .resolve(cue)
                .map_err(|_| Fault::Cue(cue))?;
            let _ = score.effects.get(&cue.cue).ok_or(Fault::Cue(cue))?;
        }
        Ok(clip::show(show, hold))
    }
}
