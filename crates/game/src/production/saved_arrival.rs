use flow::modes::OpeningMusicState;

use super::played::{self, front_end};
use super::{
    Bus, Content, Context, FrameInput, Identity, Production, ProductionFault, RoomOutput,
    SceneContent, SceneFrame, SceneOutputs, System, Unsupported, systems,
};
use crate::content::encounter::Sources;
use crate::{ModeState, VideoState};
use scenes::arrival::{SavedArrivalBegun, SavedArrivalStation};
use session::progress::{DoorId, Inventory, LocationId, MapStatus, Progress, Remembered};
use types::WholeEnergy;
use types::supplies::{Reserve, Supplies};

#[derive(Clone, Copy, Debug)]
pub struct FirstCut<'a> {
    pub content: &'a played::Content,
    pub rules: &'a played::Rules,
    pub frame: played::Frame<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    pub station: SavedArrivalStation,
    pub room: Box<RoomOutput>,
}

fn arrival_scope(
    opening: &front_end::CheckpointContent,
    cut: &FirstCut<'_>,
    selection: super::Selection,
) -> Result<(), ProductionFault> {
    if opening.format != cut.content.cartridge_format
        || !cut.frame.passing.timing.work_begun.has_begun()
        || !selection.contains(System::Scene)
    {
        Err(ProductionFault::WrongScope)
    } else {
        Ok(())
    }
}

fn started_run(
    cartridge: &front_end::Cartridge,
    effective: &::save_files::RunSnapshot,
) -> Result<(), ProductionFault> {
    if cartridge.state.active.is_none()
        || cartridge.state.pending != ::save_files::PendingAction::Idle
        || cartridge.started() != Some(effective)
    {
        Err(ProductionFault::WrongScope)
    } else {
        Ok(())
    }
}

impl Production {
    pub(super) fn start_saved_arrival(
        &mut self,
        input: FrameInput<'_>,
        cut: FirstCut<'_>,
    ) -> Result<Bus, ProductionFault> {
        let mut candidate = self.state().clone();
        let wrong = ProductionFault::WrongScope;
        let Some(SceneContent::FrontEnd(opening)) = &self.context.content.scene else {
            return Err(wrong);
        };
        arrival_scope(opening, &cut, self.selection())?;
        let screens = awaiting_screens(&mut candidate)?;
        let front_end::Screen::SavedArrival(pending) = screens.screen else {
            return Err(wrong);
        };
        let cartridge = candidate.cartridge.as_ref().ok_or(wrong)?;
        started_run(cartridge, &effective_run(&pending.start))?;
        let arriving = PendingArrival {
            pending,
            staging: screens.enemy_staging,
        };
        let arrival = played_arrival(
            candidate,
            arriving,
            Sources {
                content: cut.content,
                rules: cut.rules,
            },
        )?;
        self.enter_played(arrival, input, cut)
    }

    fn enter_played(
        &mut self,
        arrival: Arrival,
        input: FrameInput<'_>,
        cut: FirstCut<'_>,
    ) -> Result<Bus, ProductionFault> {
        let wrong = ProductionFault::WrongScope;
        let mut arrived = arrival.state;
        let content = Content {
            scene: Some(SceneContent::Played(Box::new(cut.content.clone()))),
            ..self.context.content.clone()
        };
        let rules = super::Rules {
            played: Some(cut.rules.clone()),
            ..self.context.rules.after_opening()
        };
        let selection = self.selection();
        systems::validate(&arrived, selection, &content, &rules).map_err(|_| wrong)?;
        let identity = Identity::new(&content, &rules).map_err(|_| wrong)?;
        let played_input = FrameInput {
            scene: Some(SceneFrame::Played(cut.frame.into())),
            ..input
        };
        let bus = systems::FrameWork::systems(&mut arrived, &content, &rules)
            .advance(selection, played_input)?
            .for_saved_arrival(arrival.station)?;
        self.commit(Self {
            admitted: systems::Admitted::new(arrived, selection, None),
            journey: None,
            context: Box::new(Context {
                content,
                rules,
                identity,
            }),
        });
        Ok(bus)
    }
}

struct Arrival {
    state: Box<crate::State<OpeningMusicState>>,
    station: SavedArrivalStation,
}

fn awaiting_screens(
    candidate: &mut crate::State<OpeningMusicState>,
) -> Result<front_end::Screens<OpeningMusicState>, ProductionFault> {
    let wrong = ProductionFault::WrongScope;
    let Some(ModeState::FrontEnd(front)) = candidate.mode.take() else {
        return Err(wrong);
    };
    let front_end::State::Screens(screens) = front.state else {
        return Err(wrong);
    };
    let flow::modes::OpeningMusicPass::AwaitingPass = screens.opening.pass() else {
        return Err(wrong);
    };
    Ok(screens)
}

fn effective_run(start: &scenes::arrival::SavedStart) -> ::save_files::RunSnapshot {
    let selected = &start.run;
    ::save_files::RunSnapshot {
        profile: ::save_files::PlayerProfile {
            settings: start.settings,
            ..selected.profile.clone()
        },
        progress: selected.progress.clone(),
        maps: selected.maps.clone(),
        restart: selected.restart,
        tail: selected.tail.clone(),
    }
}

struct PendingArrival {
    pending: Box<scenes::arrival::SavedArrival>,
    staging: played::room_video::EnemyStaging,
}

fn played_arrival(
    mut candidate: crate::State<OpeningMusicState>,
    arriving: PendingArrival,
    sources: Sources<'_>,
) -> Result<Arrival, ProductionFault> {
    let wrong = ProductionFault::WrongScope;
    let platform = candidate.video.take().ok_or(wrong)?;
    let mut video = platform.into_platform().ok_or(wrong)?;
    let clock = candidate.frame_clock.as_mut().ok_or(wrong)?;
    let current = crate::exact::encode::colours::read_palette(&video.memory.cgram).ok_or(wrong)?;
    let begun = arriving
        .pending
        .begin(&sources.content.start, current.clone())
        .map_err(|_| wrong)?;
    video.batch.begin_sprite_table(sources.rules.sprites);
    let owned = owners_once_lit(&mut video, &begun).ok_or(wrong)?;
    let station = begun.station;
    let published = begun.state.brightness;
    let saved = played::start::SavedStart {
        entry: begun,
        current,
        hud: owned.hud,
        energy: owned.energy,
        staging: Some(arriving.staging),
    };
    let mut started = played::State::saved_arrival(saved, sources, &owned.progress, clock)
        .map_err(|fault| ProductionFault::Unsupported(Unsupported::Played(fault)))?;
    started.video.record_published_light(published);
    Ok(Arrival {
        state: Box::new(crate::State {
            mode: Some(ModeState::Played(Box::new(started.room))),
            video: Some(VideoState::Room(Box::new(started.video.showing(video)))),
            progress: Some(owned.progress),
            ..candidate
        }),
        station,
    })
}

fn owners_once_lit(
    video: &mut crate::state::video::Video,
    begun: &SavedArrivalBegun,
) -> Option<ArrivalOwners> {
    crate::exact::encode::light::write_for_display(
        video,
        begun.state.brightness,
        rooms::doors::PassagePublication::Publishes,
        crate::exact::encode::display::RoomDisplay::Encode,
    );
    owners(begun)
}

impl Bus {
    fn for_saved_arrival(mut self, station: SavedArrivalStation) -> Result<Self, ProductionFault> {
        let Some(SceneOutputs::Played(room)) = self.scene.take() else {
            return Err(ProductionFault::WrongScope);
        };
        Ok(Self {
            scene: Some(SceneOutputs::SavedArrival(Box::new(Started {
                station,
                room,
            }))),
            ..self
        })
    }
}

struct ArrivalOwners {
    progress: Progress,
    hud: hud::HudState,
    energy: WholeEnergy,
}

fn owners(begun: &SavedArrivalBegun) -> Option<ArrivalOwners> {
    let run = &begun.run.run;
    let progress = saved_progress(run)?;
    let area = begun.station.area;
    let bitmap = run.maps[area].as_slice().try_into().ok()?;
    let explored = crate::content::map_cells(&data::map::MapCells::from_bitmap(bitmap));
    let hud = hud::HudState::before_opening(begun.countdown, &explored);
    Some(ArrivalOwners {
        progress,
        hud,
        energy: WholeEnergy::new(run.profile.energy.count)?,
    })
}

fn saved_progress(run: &::save_files::RunSnapshot) -> Option<Progress> {
    let profile = &run.profile;
    let stored = &run.progress;
    let ::save_files::ContentFlags(items) = &stored.items;
    let ::save_files::ContentFlags(doors) = &stored.doors;
    let ::save_files::Stored::Known(mode) = profile.reserve_mode else {
        return None;
    };
    Some(Progress {
        inventory: Inventory {
            items: profile.owned.items,
            items_switched_on: profile.in_use.items,
            beams: profile.owned.beams,
            beams_switched_on: profile.in_use.beams,
            supplies: Supplies {
                energy_capacity: WholeEnergy::new(profile.energy.capacity)?,
                reserve: Reserve {
                    energy: WholeEnergy::new(profile.reserves.count)?,
                    capacity: WholeEnergy::new(profile.reserves.capacity)?,
                    mode,
                },
                ammunition: profile.ammunition,
            },
        },
        events: stored.events,
        defeated: stored.bosses,
        emptied: Remembered(items.iter().copied().map(LocationId).collect()),
        opened: Remembered(doors.iter().copied().map(DoorId).collect()),
        maps: enum_map::EnumMap::from_fn(|area| {
            if stored.maps_collected.contains(area) {
                MapStatus::Downloaded
            } else {
                MapStatus::Unmapped
            }
        }),
        items_placed: core::num::Wrapping(stored.item_count),
        stations: crate::exact::save_files::visited_stations(&stored.stations),
        ..Progress::default()
    })
}
