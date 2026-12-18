use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use data::assets::landing_site::Graphics;
use data::map::MapCells;
pub use data::room::Area;
use enum_map::EnumMap;
use rooms::NamedStart;
use rooms::landing_load::{
    Bytes, Colours, Display, ExploredMap as ModelMap, LandingContent, LandingLoadState, LoadPhase,
    MAP_CELLS, MapAvailability, MapSquare, Opening, PreparedMap, Progress, RoomEntrance, Rules,
    Selection, UploadContent,
};
use shared_random::RandomSequence;
use types::WholeEnergy;

use super::zebes::Flow;
use crate::commit::{VRAM_CHANNEL, write_words};
use crate::exact::direct_dma::{self, Transfer, TransferPosition};
use crate::exact::encode::{colours, display, tiles};
use crate::state::video::{Registers, Video};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExploredMap {
    pub cells: MapCells,
    pub available: MapAvailability,
}

impl Default for ExploredMap {
    fn default() -> Self {
        Self {
            cells: MapCells::default(),
            available: MapAvailability::Unmapped,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaMaps {
    pub active: ExploredMap,
    pub crateria: ExploredMap,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ShadowTilemaps {
    pub bg1: Vec<u16>,
    pub bg2: Vec<u16>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    Carried,
    LandingSite,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Pending,
    Sprites(Transfer),
    Ready,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    pub area: Area,
    pub maps: AreaMaps,
    pub shadow: ShadowTilemaps,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Begun {
    pub load: LandingLoadState,
    pub crateria: ExploredMap,
    pub transfer: Transfer,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Pending(Box<Carried>),
    Begun(Box<Begun>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Hold,
    Open(TransferPosition),
    Transfer(TransferPosition),
    Drain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Work,
    Content,
    Dma(direct_dma::Fault),
    Carried,
}

pub(super) struct Loader<'a> {
    pub random: &'a mut RandomSequence,
    pub video: &'a mut Video,
    pub content: &'a Graphics,
}

impl State {
    #[must_use]
    pub fn new(area: Area, maps: AreaMaps, shadow: ShadowTilemaps) -> Self {
        Self::Pending(Box::new(Carried { area, maps, shadow }))
    }

    pub(super) fn advance(
        &mut self,
        destination: NamedStart,
        loader: Loader<'_>,
        work: Work,
    ) -> Result<(), Fault> {
        match work {
            Work::Hold => Ok(()),
            Work::Open(position) => self.open(destination, loader, position),
            Work::Transfer(position) => self.begun()?.transfer(loader, position),
            Work::Drain => self.begun()?.drain(loader.video),
        }
    }

    fn begun(&mut self) -> Result<&mut Begun, Fault> {
        let Self::Begun(begun) = self else {
            return Err(Fault::Work);
        };
        Ok(begun)
    }

    fn open(
        &mut self,
        destination: NamedStart,
        loader: Loader<'_>,
        position: TransferPosition,
    ) -> Result<(), Fault> {
        let Loader {
            random,
            video,
            content,
        } = loader;
        if content.background.len() != 4096 {
            return Err(Fault::Content);
        }
        let supplied = model_content(content)?;
        let (mut load, crateria) = match self {
            Self::Pending(carried) => {
                (pending(carried, destination, video)?, carried.maps.crateria)
            }
            Self::Begun(begun) => (begun.load.clone(), begun.crateria),
        };
        let stored = stored(&crateria);
        let Opening::Began { hud } =
            rooms::landing_load::open(&mut load, &Rules::reference(), &supplied, &stored)
        else {
            return Err(Fault::Work);
        };
        let LoadPhase::Sprites(upload) = load.phase else {
            return Err(Fault::Carried);
        };
        if load.selection.area != types::Area::Crateria
            || hud.content != UploadContent::HudGraphics
            || upload.content != UploadContent::SpriteGraphics
        {
            return Err(Fault::Carried);
        }
        progress(&mut load, content, position.accepted())?;
        let mut transfer = Transfer::new(
            content.sprite_source,
            tiles::upload_page(upload.destination),
            u16::try_from(upload.length.0).map_err(|_| Fault::Carried)?,
        );
        transfer
            .validate(&video.memory.vram, &content.sprites, position)
            .map_err(Fault::Dma)?;
        let mut live = video.committed;
        let mut next = video.batch.registers;
        display::write(&mut live, &load.display.live).ok_or(Fault::Carried)?;
        display::write(&mut next, &load.display.next).ok_or(Fault::Carried)?;
        live.colour_math.fixed = colours::fixed(load.colours.backdrop);
        if colours::queued(live.colour_math.fixed, video.batch.fixed_colour)
            != Ok(load.colours.queued)
        {
            return Err(Fault::Carried);
        }

        shared_random::advance_random(random);
        video.committed = live;
        video.batch.registers = next;
        video.batch.restart_sprites();
        video.memory.oam.clear_first_position();
        write_words(
            &mut video.memory.vram,
            tiles::upload_page(hud.destination),
            1,
            content.background.iter().copied(),
        );
        transfer
            .advance(&mut video.memory.vram, &content.sprites, position)
            .map_err(Fault::Dma)?;
        project(video, &transfer);
        *self = Self::Begun(Box::new(Begun {
            load,
            crateria,
            transfer,
        }));
        Ok(())
    }

    #[must_use]
    pub fn area(&self) -> Area {
        match self {
            Self::Pending(carried) => carried.area,
            Self::Begun(begun) => Area::from(begun.load.selection.area),
        }
    }

    #[must_use]
    pub const fn entrance(&self) -> Entrance {
        match self {
            Self::Begun(begun)
                if matches!(begun.load.selection.entrance, RoomEntrance::LandingSite) =>
            {
                Entrance::LandingSite
            }
            Self::Pending(_) | Self::Begun(_) => Entrance::Carried,
        }
    }

    #[must_use]
    pub fn maps(&self) -> Option<AreaMaps> {
        match self {
            Self::Pending(carried) => Some(carried.maps),
            Self::Begun(begun) => {
                let explored = &begun.load.explored;
                Some(AreaMaps {
                    active: ExploredMap {
                        cells: cells(&explored.explored)?,
                        available: explored.available,
                    },
                    crateria: begun.crateria,
                })
            }
        }
    }

    #[must_use]
    pub fn shadow(&self) -> ShadowTilemaps {
        match self {
            Self::Pending(carried) => carried.shadow.clone(),
            Self::Begun(begun) => ShadowTilemaps {
                bg1: words(&begun.load.first_map),
                bg2: words(&begun.load.second_map),
            },
        }
    }

    pub const fn pending_shadow(&mut self) -> Option<&mut ShadowTilemaps> {
        match self {
            Self::Pending(carried) => Some(&mut carried.shadow),
            Self::Begun(_) => None,
        }
    }

    #[must_use]
    pub const fn holds_maps(&self) -> bool {
        match self {
            Self::Pending(carried) => {
                carried.shadow.bg1.len() == MAP_CELLS && carried.shadow.bg2.len() == MAP_CELLS
            }
            Self::Begun(_) => true,
        }
    }

    #[must_use]
    pub const fn phase(&self) -> Phase {
        match self {
            Self::Pending(_) => Phase::Pending,
            Self::Begun(begun) => match begun.load.phase {
                LoadPhase::Pending => Phase::Pending,
                LoadPhase::Sprites(_) => Phase::Sprites(begun.transfer),
                LoadPhase::Ready => Phase::Ready,
            },
        }
    }

    #[must_use]
    pub const fn control(&self) -> VideoControl {
        match self {
            Self::Pending(_) => VideoControl::Carried,
            Self::Begun(_) => VideoControl::Loading,
        }
    }
}

impl Begun {
    fn transfer(&mut self, loader: Loader<'_>, position: TransferPosition) -> Result<(), Fault> {
        let Loader { video, content, .. } = loader;
        let mut load = self.load.clone();
        let mut transfer = self.transfer;
        let bytes = position
            .accepted()
            .checked_sub(transfer.accepted)
            .ok_or(Fault::Dma(direct_dma::Fault::Position))?;
        progress(&mut load, content, bytes)?;
        transfer
            .advance(&mut video.memory.vram, &content.sprites, position)
            .map_err(Fault::Dma)?;
        project(video, &transfer);
        self.load = load;
        self.transfer = transfer;
        Ok(())
    }

    fn drain(&mut self, video: &mut Video) -> Result<(), Fault> {
        let mut load = self.load.clone();
        if rooms::landing_load::drain(&mut load) != Progress::Ready {
            return Err(Fault::Work);
        }
        let mut transfer = self.transfer;
        transfer.drain(&mut video.memory.vram).map_err(Fault::Dma)?;
        project(video, &transfer);
        self.load = load;
        self.transfer = transfer;
        Ok(())
    }
}

fn progress(load: &mut LandingLoadState, content: &Graphics, bytes: u16) -> Result<(), Fault> {
    match rooms::landing_load::accept(load, &model_content(content)?, Bytes(u32::from(bytes))) {
        Ok(Progress::Accepted) => Ok(()),
        Ok(Progress::Ready | Progress::Refused) => Err(Fault::Work),
        Err(rooms::landing_load::Unsupported) => Err(Fault::Dma(direct_dma::Fault::Source)),
    }
}

fn model_content(content: &Graphics) -> Result<LandingContent, Fault> {
    let tile = |number| types::Picture::new(number).ok_or(Fault::Content);
    let fills = content.fills;
    Ok(LandingContent {
        lengths: EnumMap::from_array([
            tiles::word_bytes(content.background.len()).ok_or(Fault::Content)?,
            Bytes(u32::from(content.sprite_length)),
        ]),
        readable_sprites: Bytes(u32::try_from(content.sprites.len()).map_err(|_| Fault::Content)?),
        fills: EnumMap::from_array([
            tile(fills.top_band)?,
            tile(fills.first_blank)?,
            tile(fills.second_blank)?,
        ]),
    })
}

fn pending(
    carried: &Carried,
    destination: NamedStart,
    video: &Video,
) -> Result<LandingLoadState, Fault> {
    let fixed = video.committed.colour_math.fixed;
    Ok(LandingLoadState {
        destination,
        phase: LoadPhase::Pending,
        selection: Selection {
            area: types::Area::try_from(carried.area).map_err(|_| Fault::Carried)?,
            entrance: RoomEntrance::CeresShaft,
        },
        explored: explored(&carried.maps.active),
        finished: Vec::new(),
        first_map: prepared(&carried.shadow.bg1).ok_or(Fault::Carried)?,
        second_map: prepared(&carried.shadow.bg2).ok_or(Fault::Carried)?,
        display: Display {
            live: display::read(&video.committed).ok_or(Fault::Carried)?,
            next: display::read(&video.batch.registers).ok_or(Fault::Carried)?,
        },
        colours: Colours {
            backdrop: colours::colour(fixed),
            queued: colours::queued(fixed, video.batch.fixed_colour)
                .map_err(|colours::PartialWrite| Fault::Carried)?,
        },
    })
}

fn stored(crateria: &ExploredMap) -> EnumMap<types::Area, ModelMap> {
    EnumMap::from_fn(|area| {
        if area == types::Area::Crateria {
            explored(crateria)
        } else {
            ModelMap {
                explored: BTreeSet::new(),
                available: rooms::landing_load::MapAvailability::Unmapped,
            }
        }
    })
}

fn explored(map: &ExploredMap) -> ModelMap {
    ModelMap {
        explored: squares(&map.cells),
        available: map.available,
    }
}

fn prepared(words: &[u16]) -> Option<PreparedMap> {
    PreparedMap::new(
        words
            .iter()
            .map(|&word| tiles::map_word_cell(word))
            .collect::<Option<_>>()?,
    )
}

fn words(map: &PreparedMap) -> Vec<u16> {
    map.cells()
        .iter()
        .map(|&cell| tiles::map_cell_word(cell))
        .collect()
}

fn project(video: &mut Video, transfer: &Transfer) {
    if let Some(channel) = video.dma.get_mut(VRAM_CHANNEL) {
        transfer.project_channel(channel);
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub flow: Flow,
    pub loader: State,
    pub video: Video,
    pub publication: Registers,
    pub random: u16,
    pub finished: u16,
    pub health: player::health::State,
    pub capacity: WholeEnergy,
    pub placement: Placement,
    pub entry_door: Option<types::DoorwayId>,
    pub affine: [u16; 8],
    pub previous_entrance: u16,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub room: data::id::RoomId,
    pub camera: [u16; 2],
    pub samus: [u16; 2],
}

impl Run {
    pub(in crate::production) fn advance(
        &mut self,
        content: &Graphics,
        work: Work,
    ) -> Result<(), Fault> {
        let Flow::Loading(NamedStart::LandingSite) = self.flow else {
            return Err(Fault::Work);
        };
        let mut random = RandomSequence {
            number: shared_random::RandomNumber(self.random),
        };
        self.loader.advance(
            NamedStart::LandingSite,
            Loader {
                random: &mut random,
                video: &mut self.video,
                content,
            },
            work,
        )?;
        self.random = random.number.0;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

fn squares(cells: &MapCells) -> std::collections::BTreeSet<MapSquare> {
    let mut squares = std::collections::BTreeSet::new();
    for (row, &word) in (0_u32..).zip(&cells.0) {
        let start = row.wrapping_mul(u64::BITS);
        squares.extend(
            (0..u64::BITS)
                .filter(|&column| word.wrapping_shr(column) & 1 != 0)
                .filter_map(|column| u16::try_from(start.wrapping_add(column)).ok())
                .map(MapSquare),
        );
    }
    squares
}

fn cells<'a>(squares: impl IntoIterator<Item = &'a MapSquare>) -> Option<MapCells> {
    let mut cells = MapCells::default();
    for square in squares {
        let index = u32::from(square.0);
        let word = cells
            .0
            .get_mut(usize::try_from(index.checked_div(u64::BITS)?).ok()?)?;
        *word |= 1_u64.wrapping_shl(index.checked_rem(u64::BITS)?);
    }
    Some(cells)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoControl {
    Carried,
    Loading,
}

impl VideoControl {
    #[must_use]
    pub const fn auto_read(self) -> bool {
        matches!(self, Self::Loading)
    }
}
