use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use data::assets::landing_site::Graphics;
use data::map::MapCells;
pub use data::room::Area;
use enum_map::EnumMap;
use types::landing_load::{
    Bytes, Colours, Destination, Display, ExploredMap as ModelMap, LandingLoadState, LoadPhase,
    MAP_CELLS, MapAvailability, PreparedMap, RoomEntrance, Selection, UploadContent,
};
use types::{RandomSequence, WholeEnergy};
use world_landing_load::{LandingContent, Opening, Progress, Rules};

use super::zebes::{Flow, LoadDestination};
use crate::commit::{VRAM_CHANNEL, write_words};
use crate::exact::direct_dma::{self, Transfer};
use crate::exact::landing_load;
use crate::state::video::{Registers, Video};
use screens_departure::CarriedDestination;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExploredMap {
    pub cells: MapCells,
    pub available: bool,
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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VideoControl {
    pub auto_read: bool,
    pub interrupts_off: bool,
    pub fast_rom: bool,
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
    Open { accepted: u16, selected: bool },
    Transfer { accepted: u16, selected: bool },
    Drain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Work,
    Content,
    Dma(direct_dma::Fault),
    Carried,
}

impl State {
    #[must_use]
    pub fn new(area: Area, maps: AreaMaps, shadow: ShadowTilemaps) -> Self {
        Self::Pending(Box::new(Carried { area, maps, shadow }))
    }

    pub fn advance(
        &mut self,
        destination: CarriedDestination,
        random: &mut RandomSequence,
        video: &mut Video,
        content: &Graphics,
        work: Work,
    ) -> Result<(), Fault> {
        match work {
            Work::Hold => Ok(()),
            Work::Open { accepted, selected } => {
                self.open(destination, random, video, content, (accepted, selected))
            }
            Work::Transfer { accepted, selected } => {
                let Self::Begun(begun) = self else {
                    return Err(Fault::Work);
                };
                let mut load = begun.load.clone();
                let mut transfer = begun.transfer;
                let bytes = accepted
                    .checked_sub(transfer.accepted)
                    .ok_or(Fault::Dma(direct_dma::Fault::Position))?;
                progress(&mut load, content, bytes)?;
                transfer
                    .advance(&mut video.memory.vram, &content.sprites, accepted, selected)
                    .map_err(Fault::Dma)?;
                project(video, &transfer);
                begun.load = load;
                begun.transfer = transfer;
                Ok(())
            }
            Work::Drain => {
                let Self::Begun(begun) = self else {
                    return Err(Fault::Work);
                };
                let mut load = begun.load.clone();
                if world_landing_load::drain(&mut load) != Progress::Ready {
                    return Err(Fault::Work);
                }
                let mut transfer = begun.transfer;
                transfer.drain(&mut video.memory.vram).map_err(Fault::Dma)?;
                project(video, &transfer);
                begun.load = load;
                begun.transfer = transfer;
                Ok(())
            }
        }
    }

    fn open(
        &mut self,
        destination: CarriedDestination,
        random: &mut RandomSequence,
        video: &mut Video,
        content: &Graphics,
        (accepted, selected): (u16, bool),
    ) -> Result<(), Fault> {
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
            world_landing_load::open(&mut load, &Rules::reference(), &supplied, &stored)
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
        progress(&mut load, content, accepted)?;
        let mut transfer = Transfer::new(
            content.sprite_source,
            landing_load::page(upload.destination),
            u16::try_from(upload.length.0).map_err(|_| Fault::Carried)?,
        );
        transfer
            .validate(&video.memory.vram, &content.sprites, accepted, selected)
            .map_err(Fault::Dma)?;
        let mut live = video.committed;
        let mut next = video.batch.registers;
        landing_load::encode_display(&mut live, &load.display.live).ok_or(Fault::Carried)?;
        landing_load::encode_display(&mut next, &load.display.next).ok_or(Fault::Carried)?;
        live.colour_math.fixed = landing_load::fixed(load.colours.backdrop);
        if landing_load::queued(live.colour_math.fixed, video.batch.fixed_colour)
            != Ok(load.colours.queued)
        {
            return Err(Fault::Carried);
        }

        game_random::advance_random(random);
        video.committed = live;
        video.batch.registers = next;
        video.batch.restart_sprites();
        video.memory.oam.clear_first_position();
        write_words(
            &mut video.memory.vram,
            landing_load::page(hud.destination),
            1,
            content.background.iter().copied(),
        );
        transfer
            .advance(&mut video.memory.vram, &content.sprites, accepted, selected)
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
            Self::Begun(begun) => area(begun.load.selection.area),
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
                        cells: landing_load::cells(&explored.explored)?,
                        available: explored.availability == MapAvailability::Available,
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
            Self::Pending(_) => VideoControl {
                auto_read: false,
                interrupts_off: false,
                fast_rom: false,
            },
            Self::Begun(_) => VideoControl {
                auto_read: true,
                interrupts_off: true,
                fast_rom: true,
            },
        }
    }
}

fn progress(load: &mut LandingLoadState, content: &Graphics, bytes: u16) -> Result<(), Fault> {
    match world_landing_load::accept(load, &model_content(content)?, Bytes(u32::from(bytes))) {
        Ok(Progress::Accepted) => Ok(()),
        Ok(Progress::Ready | Progress::Refused) => Err(Fault::Work),
        Err(world_landing_load::Unsupported) => Err(Fault::Dma(direct_dma::Fault::Source)),
    }
}

fn model_content(content: &Graphics) -> Result<LandingContent, Fault> {
    let tile = |number| types::Picture::new(number).ok_or(Fault::Content);
    let fills = content.fills;
    Ok(LandingContent {
        lengths: EnumMap::from_array([
            landing_load::word_bytes(content.background.len()).ok_or(Fault::Content)?,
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
    destination: CarriedDestination,
    video: &Video,
) -> Result<LandingLoadState, Fault> {
    let fixed = video.committed.colour_math.fixed;
    Ok(LandingLoadState {
        destination: match destination {
            CarriedDestination::LandingSite => Destination::LandingSite,
        },
        phase: LoadPhase::Pending,
        selection: Selection {
            area: crate::production::room_loading::area(carried.area)
                .map_err(|_| Fault::Carried)?,
            entrance: RoomEntrance::CeresShaft,
        },
        explored: explored(&carried.maps.active),
        finished: Vec::new(),
        first_map: prepared(&carried.shadow.bg1).ok_or(Fault::Carried)?,
        second_map: prepared(&carried.shadow.bg2).ok_or(Fault::Carried)?,
        display: Display {
            live: landing_load::decode_display(&video.committed).ok_or(Fault::Carried)?,
            next: landing_load::decode_display(&video.batch.registers).ok_or(Fault::Carried)?,
        },
        colours: Colours {
            backdrop: landing_load::colour(fixed),
            queued: landing_load::queued(fixed, video.batch.fixed_colour)
                .map_err(|landing_load::PartialWrite| Fault::Carried)?,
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
                availability: MapAvailability::Unavailable,
            }
        }
    })
}

fn explored(map: &ExploredMap) -> ModelMap {
    ModelMap {
        explored: landing_load::squares(&map.cells),
        availability: if map.available {
            MapAvailability::Available
        } else {
            MapAvailability::Unavailable
        },
    }
}

fn prepared(words: &[u16]) -> Option<PreparedMap> {
    PreparedMap::new(
        words
            .iter()
            .map(|&word| landing_load::word_cell(word))
            .collect::<Option<_>>()?,
    )
}

fn words(map: &PreparedMap) -> Vec<u16> {
    map.cells()
        .iter()
        .map(|&cell| landing_load::cell_word(cell))
        .collect()
}

const fn area(area: types::Area) -> Area {
    match area {
        types::Area::Crateria => Area::Crateria,
        types::Area::Brinstar => Area::Brinstar,
        types::Area::Norfair => Area::Norfair,
        types::Area::WreckedShip => Area::WreckedShip,
        types::Area::Maridia => Area::Maridia,
        types::Area::Tourian => Area::Tourian,
        types::Area::Ceres => Area::Ceres,
    }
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
    pub health: samus_health::State,
    pub capacity: WholeEnergy,
    pub placement: Placement,
    pub entry_door: Option<data::id::DoorwayId>,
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
        let Flow::Loading(LoadDestination::LandingSite) = self.flow else {
            return Err(Fault::Work);
        };
        let mut random = RandomSequence {
            number: types::RandomNumber(self.random),
        };
        self.loader.advance(
            CarriedDestination::LandingSite,
            &mut random,
            &mut self.video,
            content,
            work,
        )?;
        self.random = random.number.0;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
