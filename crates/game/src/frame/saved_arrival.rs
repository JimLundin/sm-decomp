use std::sync::Arc;

use super::played::{self, front_end};
use super::{
    Borrowed, Bus, Content, Context, FrameInput, Identity, Production, ProductionFault, RoomOutput,
    SceneContent, SceneFrame, SceneOutputs, System, Unsupported, systems,
};
use crate::{ModeState, VideoState};
use scenes::arrival::{SavedArrivalBegun, SavedArrivalStation};
use session::progress::{DoorId, Inventory, LocationId, MapStatus, Progress, Remembered};
use types::supplies::{Reserve, Supplies};
use types::{Pair, WholeEnergy};

#[derive(Clone, Copy, Debug)]
pub struct FirstCut<'a> {
    pub content: &'a Arc<played::Content>,
    pub rules: &'a Arc<played::Rules>,
    pub frame: played::Frame<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    pub station: SavedArrivalStation,
    pub room: Box<RoomOutput>,
}

impl Production {
    pub fn advance(&mut self, input: FrameInput<'_>) -> Result<Bus, ProductionFault> {
        if let Some(SceneFrame::SavedArrival(cut)) = input.borrowed.scene {
            return self.start_saved_arrival(input.borrowed, cut);
        }
        let mut candidate = self.state.clone();
        let Context { content, rules, .. } = self.context.as_ref();
        let bus = systems::FrameWork::systems(&mut candidate, content, rules)
            .advance(self.selection, input.borrowed)?;
        self.state = candidate;
        Ok(bus)
    }

    pub(super) fn start_saved_arrival<'a>(
        &mut self,
        mut input: Borrowed<'a>,
        cut: FirstCut<'a>,
    ) -> Result<Bus, ProductionFault> {
        let mut candidate = self.state.clone();
        let wrong = ProductionFault::WrongScope;
        let Some(SceneContent::FrontEnd(opening)) = &self.context.content.scene else {
            return Err(wrong);
        };
        if opening.format != cut.content.cartridge_format
            || !cut.frame.passing.timing.work_begun.began()
        {
            return Err(wrong);
        }
        if !self.selection[System::Scene] {
            return Err(wrong);
        }
        let Some(ModeState::FrontEnd(front)) = candidate.mode.take() else {
            return Err(wrong);
        };
        let front_end::State::Screens(screens) = front.state else {
            return Err(wrong);
        };
        let front_end::Screen::SavedArrival(pending) = screens.screen else {
            return Err(wrong);
        };
        let cartridge = candidate.cartridge.as_ref().ok_or(wrong)?;
        let (selected, settings) = (&pending.start.run, pending.start.settings);
        let mut effective = selected.clone();
        effective.profile.settings = settings;
        if cartridge.state.active.is_none()
            || cartridge.state.pending != ::save_files::PendingAction::Idle
            || cartridge.started() != Some(&effective)
        {
            return Err(wrong);
        }
        let mut video = candidate
            .video
            .take()
            .and_then(VideoState::into_platform)
            .ok_or(wrong)?;
        let clock = candidate.frame_clock.as_mut().ok_or(wrong)?;
        let current =
            crate::exact::encode::colours::read_palette(&video.memory.cgram).ok_or(wrong)?;
        let begun = pending.begin(&cut.content.start, current.clone());
        crate::exact::encode::light::write(&mut video.committed, begun.state.brightness);
        crate::exact::encode::light::write(&mut video.batch.registers, begun.state.brightness);
        let station = begun.station;
        let (progress, hud, energy) = owners(&begun).ok_or(wrong)?;
        let (state, mut room_video) = played::State::saved_arrival(
            begun,
            (cut.content, &progress),
            current,
            (hud, energy),
            clock,
            Some(screens.enemy_staging),
        )
        .map_err(|fault| ProductionFault::Unsupported(Unsupported::Played(fault)))?;
        room_video.video = video;
        candidate.mode = Some(ModeState::Played(Box::new(state)));
        candidate.video = Some(VideoState::Room(Box::new(room_video)));
        candidate.progress = Some(progress);

        let content = Content {
            scene: Some(SceneContent::Played(Arc::clone(cut.content))),
            ..self.context.content.clone()
        };
        let mut rules = self.context.rules.clone();
        rules.front_end = None;
        rules.played = Some(Arc::clone(cut.rules));
        systems::validate(&candidate, self.selection, &content, &rules).map_err(|_| wrong)?;
        let identity = Identity::new(&content, &rules).map_err(|_| wrong)?;
        input.scene = Some(SceneFrame::Played(cut.frame.into()));
        let mut bus = systems::FrameWork::systems(&mut candidate, &content, &rules)
            .advance(self.selection, input)?;
        let Some(SceneOutputs::Played(room)) = bus.scene.take() else {
            return Err(wrong);
        };
        bus.scene = Some(SceneOutputs::SavedArrival(Box::new(Started {
            station,
            room,
        })));
        self.state = candidate;
        self.context = Arc::new(Context {
            content,
            rules,
            identity,
        });
        Ok(bus)
    }
}

fn owners(begun: &SavedArrivalBegun) -> Option<(Progress, hud::HudState, WholeEnergy)> {
    let run = &begun.run.run;
    let profile = &run.profile;
    let stored = &run.progress;
    let ::save_files::Stored::Known(mode) = profile.reserve_mode else {
        return None;
    };
    let progress = Progress {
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
        emptied: Remembered(stored.items.0.iter().copied().map(LocationId).collect()),
        opened: Remembered(stored.doors.0.iter().copied().map(DoorId).collect()),
        maps: enum_map::EnumMap::from_fn(|area| {
            if stored.maps_collected[area] {
                MapStatus::Downloaded
            } else {
                MapStatus::Unmapped
            }
        }),
        items_placed: core::num::Wrapping(stored.item_count),
        stations: crate::exact::save_files::visited_stations(&stored.stations),
        ..Progress::default()
    };
    let area = begun.station.area;
    let bitmap = run.maps[area].as_slice().try_into().ok()?;
    let data::map::MapCells(rows) = data::map::MapCells::from_bitmap(bitmap);
    let mut explored = hud::MapCellSet::default();
    for (y, row) in (0..).zip(rows) {
        for x in 0..i32::from(data::map::MAP_COLUMNS) {
            explored.set(Pair { x, y }, row & (1u64 << x) != 0);
        }
    }
    let hud = hud::HudState {
        countdown: begun.countdown,
        grid: hud::HudGrid::filled(hud::Tile::new(
            types::Look::default(),
            hud::ColourSet::new(0)?,
        )),
        shown: hud::Shown::default(),
        selection: hud::Selection::None,
        explored,
        mini_map: hud::MiniMapPower::On,
    };
    Some((progress, hud, WholeEnergy::new(profile.energy.count)?))
}
