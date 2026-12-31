use crate::production::{
    AdmissionFault, AudioFrame, Bus, Content, FrameInput, MovementAudioWork, MovementContent,
    MovementFrame, MovementInputs, Production, ProductionFault, Rules, SavedProduction, System,
    audio, world::MovementWorld,
};
use data::assets::authored::{self, Art, Cell, Show, Sounds};
use data::assets::samus::{PoseContent, map};
use render::budget::{self, Placing};
use render::sprite::{self, SpriteDrawRequest, SpriteFrame, SpriteFrameOrder, SpriteLayer};
use sound::frame::FrameCadence;
use std::sync::Arc;
use types::program::{Cursor, Event, Program, clip};
use types::{GridCell, Pair, Parts, World};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
struct Room {
    world: MovementWorld,
    art: Art,
    animation: Program<clip::Clip<Show>>,
    sounds: Sounds,
    sprites: budget::Rules,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectedRoom(Option<Arc<Room>>);

impl serde::Serialize for SelectedRoom {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self(room) = self;
        match room {
            None => serializer.serialize_unit(),
            Some(selected) => serializer.serialize_some(selected),
        }
    }
}

impl SelectedRoom {
    fn room(&self) -> Result<&Arc<Room>, ProductionFault> {
        let Self(selected) = self;
        selected.as_ref().ok_or(ProductionFault::WrongScope)
    }

    #[must_use]
    pub fn sounds(&self) -> Option<&Sounds> {
        let Self(room) = self;
        room.as_ref().map(|selected| &selected.sounds)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    Asset(authored::Fault),
    Exits(super::loader::ContentFault),
    Admission(AdmissionFault),
}

impl Content {
    pub fn from_authored(source: authored::Room) -> Result<Self, Fault> {
        let world = terrain(source.width, source.cells, source.doors)?;
        let animation = source
            .art
            .animation(source.frames, &source.score)
            .map_err(Fault::Asset)?;
        source.sounds.validate().map_err(Fault::Asset)?;
        let sound = audio::Content::checked(
            source.score,
            source.sounds.instruments.len(),
            source.echo_delay,
        )
        .map_err(Fault::Admission)?;
        let movement = uniform_body(source.radius)?;
        let room = Room {
            world,
            art: source.art,
            animation,
            sounds: source.sounds,
            sprites: source.sprites,
        };
        Ok(Self {
            movement: Some(Box::new(movement)),
            audio: Some(Box::new(sound)),
            authored: SelectedRoom(Some(Arc::new(room))),
            ..Self::default()
        })
    }
}

fn terrain(
    width: u8,
    cells: Vec<Cell>,
    doors: Vec<tilemap::DoorExit>,
) -> Result<MovementWorld, Fault> {
    let exits = super::loader::exits(doors).map_err(Fault::Exits)?;
    for cell in &cells {
        if let &Cell::Door(key) = cell {
            let _ = exits
                .door(key)
                .ok_or(Fault::Asset(authored::Fault::Door(key)))?;
        }
    }
    let grid = tilemap::RoomCells::new(width, cells.into_iter().map(Into::into).collect())
        .ok_or(Fault::Asset(authored::Fault::Geometry))?;

    let last = grid
        .cells()
        .len()
        .checked_sub(1)
        .and_then(|index| grid.cell_at(index))
        .ok_or(Fault::Asset(authored::Fault::Geometry))?;
    let at = GridCell::try_from(last).map_err(|_| Fault::Asset(authored::Fault::Geometry))?;
    let world = MovementWorld::new(grid, exits, Vec::new())
        .map_err(|_| Fault::Asset(authored::Fault::Geometry))?;
    let found = world
        .room()
        .inside_sample(at)
        .map_err(|_| Fault::Asset(authored::Fault::Geometry))?;
    if found.cell == last {
        Ok(world)
    } else {
        Err(Fault::Asset(authored::Fault::Geometry))
    }
}

fn uniform_body(radius: types::Radius) -> Result<MovementContent, Fault> {
    if radius.x == core::num::Wrapping(0) || radius.y == core::num::Wrapping(0) {
        return Err(Fault::Asset(authored::Fault::Geometry));
    }
    let poses = map::MAP.iter().map(|row| PoseContent {
        pose: row.key,
        radius,
        cannon_heading: None,
    });
    MovementContent::new(poses.collect()).map_err(Fault::Admission)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    game: Production,
    cursor: Cursor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    game: SavedProduction,
    cursor: Cursor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture<'a> {
    pub art: &'a Art,
    pub sprites: SpriteFrame,
}

impl Run {
    pub fn start(
        source: authored::Room,
        player: player::movement::Samus,
        song: sound::SongState,
        rules: Rules,
    ) -> Result<Self, Fault> {
        let content = Content::from_authored(source)?;
        let state = crate::State {
            movement: Some(player),
            audio: Some(Box::new(start_audio(song))),
            ..crate::State::default()
        };
        let selected = types::set_of([System::Movement, System::Audio]);
        let game =
            Production::admit_world(state, selected, content, rules).map_err(Fault::Admission)?;
        Ok(Self {
            game,
            cursor: clip::START,
        })
    }

    #[must_use]
    pub const fn game(&self) -> &Production {
        &self.game
    }

    pub fn save(&self) -> Result<Saved, canonical::EncodeError> {
        Ok(Saved {
            game: self.game.save()?,
            cursor: self.cursor,
        })
    }

    pub fn restore(saved: &Saved, source: authored::Room, rules: Rules) -> Result<Self, Fault> {
        let content = Content::from_authored(source)?;
        let game = Production::restore(&saved.game, content, rules).map_err(Fault::Admission)?;
        Ok(Self {
            game,
            cursor: saved.cursor,
        })
    }

    pub fn advance(
        &mut self,
        inputs: MovementInputs,
        cadence: FrameCadence,
    ) -> Result<Bus, ProductionFault> {
        let room = Arc::clone(self.game.content().authored.room()?);
        let turn = clip::run(self.cursor, &room.animation);
        let next = turn.after.ok_or(ProductionFault::WrongScope)?;
        let work = turn
            .handed
            .iter()
            .filter_map(|event| match event {
                Event::Show { shows, .. } => shows.cue.map(sound::EffectWork::Offer),
                Event::Spawn(_) | Event::Signal(_) => None,
            })
            .collect::<Vec<_>>();
        let report = self.game.advance(FrameInput {
            movement_audio: MovementAudioWork::Separate {
                movement: Some(MovementFrame {
                    inputs,
                    world: &room.world,
                }),
                audio: Some(AudioFrame {
                    work: &work,
                    cadence,
                }),
            },
            ..FrameInput::default()
        })?;
        self.cursor = next;
        Ok(report)
    }

    pub fn picture(&self) -> Result<Picture<'_>, ProductionFault> {
        let room = self.game.content().authored.room()?;
        let show = room
            .animation
            .showing(self.cursor)
            .ok_or(ProductionFault::WrongScope)?;
        let player = self
            .game
            .world()
            .movement
            .ok_or(ProductionFault::WrongScope)?;
        let at = Pair {
            x: player.position.x.words().pixel.cast_signed(),
            y: player.position.y.words().pixel.cast_signed(),
        };
        let layer = SpriteLayer::Samus;
        let request = SpriteDrawRequest::unclipped(layer, show.figure.clone(), at, Placing::Capped);
        let sprites = sprite::frame(
            room.sprites,
            &data::assets::actors::BASE_COLOURS,
            &SpriteFrameOrder::only(layer),
            &[request],
        )
        .map_err(|_| ProductionFault::WrongScope)?;
        Ok(Picture {
            art: &room.art,
            sprites,
        })
    }
}

fn start_audio(song: sound::SongState) -> sound::State {
    let resident = sound::ResidentMusicReply {
        identity: String::new(),
        original_byte: 0,
    };
    sound::State {
        sender: sound::SenderCheckpoint::new(sound::OfferCurrent::ENABLED),
        groups: enum_map::EnumMap::from_fn(sound::GroupState::idle),
        song,
        music_reply: resident.clone(),
        resident_music_reply: resident,
        reservations: std::collections::BTreeSet::new(),
    }
}

#[cfg(test)]
mod tests;
