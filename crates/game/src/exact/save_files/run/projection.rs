use super::{
    AREAS, BOSSES, MAP_AREAS, area_word, button, button_word, destination_word, gear_pair,
    low_byte, overlay, reserve_mode, reserve_mode_value, restart_destination, special_word,
    stored_area, weapon, weapon_value, write_clock, write_switch,
};
use data::room::EVENTS;
use save_files::{
    CheckValue, ContentFlags, Gear, MapContribution, NO_PLAY_TIME, PlayerProfile, Progress,
    RestartPoint, RetainedWords, RunSnapshot, StorageRules, Stored, StoredArea, StoredRun,
    UnnamedParts, blank_maps,
};
use types::{
    Area, ControllerButton, StationId,
    options::Language,
    save_files::{Binding, OpaqueValue},
    supplies::{ReserveMode, Stock},
};

#[derive(Clone, Copy)]
pub struct Rules<'a> {
    pub cells: &'a [Vec<u8>; data::save_files::MAP_AREAS],
}

#[derive(Default)]
struct Total {
    sum: u16,
}

const RESIDUAL_PROFILE: usize = 18;
const RESIDUAL_PROGRESS: usize = 38;
const RESIDUAL_TAIL: usize = 477;

impl Total {
    const fn include(&mut self, value: u16) {
        self.sum = self.sum.wrapping_add(value);
    }

    const fn contribution(&mut self, index: usize, value: u16) {
        self.include(if index.is_multiple_of(2) {
            value
        } else {
            value.wrapping_shl(8)
        });
    }

    fn flags(&mut self, flags: &mut ContentFlags, limit: u16) {
        let ContentFlags(set) = flags;
        set.retain(|&flag| flag < limit);
        for &flag in set.iter() {
            self.include(1_u16.wrapping_shl(u32::from(flag % 16)));
        }
    }

    fn progress(&mut self, progress: &mut Progress) {
        self.include(progress.item_count);
        self.flags(&mut progress.changed_locations, 512);
        self.flags(&mut progress.items, 512);
        self.flags(&mut progress.doors, 512);
        let ContentFlags(stations) = &mut progress.stations;
        let ContentFlags(elevators) = &mut progress.elevators;
        stations.retain(|&flag| flag < 56);
        elevators.retain(|&flag| flag < 56);
        for &flag in stations.iter() {
            self.include(1 << (flag % 8));
        }
        for &flag in elevators.iter() {
            self.include(256 << (flag % 8));
        }
        for flag in EVENTS
            .into_iter()
            .filter(|flag| progress.events.contains(flag.event))
        {
            self.include(1 << (flag.bit % 16));
        }
        let RetainedWords(old) = &mut progress.pass_through;
        old.resize(RESIDUAL_PROGRESS, 0);
        for (i, area) in AREAS.into_iter().enumerate() {
            self.contribution(i, overlay(0, &BOSSES, &progress.bosses[area]));
            let value = u16::from(progress.maps_collected.contains(area)).wrapping_mul(255);
            write_switch(old, 26_usize.wrapping_add(i), value);
        }
        for (i, &part) in old.iter().enumerate() {
            self.contribution(i, part);
        }
    }

    fn profile(&mut self, mut profile: PlayerProfile) -> Result<PlayerProfile, ControllerButton> {
        for value in [&profile.owned, &profile.in_use]
            .into_iter()
            .flat_map(gear_pair)
        {
            self.include(value);
        }
        for key in profile
            .directions
            .values_mut()
            .chain(profile.controls.values_mut())
        {
            let value = button_word(*key).map_err(|super::Unencodable(key_error)| key_error)?;
            self.include(value);
            *key = button(value);
        }
        for stock in [profile.energy, profile.reserves]
            .iter()
            .chain(profile.ammunition.values())
        {
            self.include(stock.count);
            self.include(stock.capacity);
        }
        let mode = reserve_mode_value(profile.reserve_mode);
        self.include(mode);

        let choice = weapon_value(profile.weapon);
        self.include(choice);

        self.include(profile.placement_disabled);
        self.include(profile.spare_supply_word);
        self.include(profile.startup_word);
        self.history(&mut profile);
        Ok(PlayerProfile {
            reserve_mode: reserve_mode(mode),
            weapon: weapon(choice),
            ..profile
        })
    }

    fn history(&mut self, profile: &mut PlayerProfile) {
        let RetainedWords(old) = &mut profile.retained;
        old.resize(RESIDUAL_PROFILE, 0);
        let clock = profile.play_time;
        let previous = super::clock_at(old, 0);
        write_clock(old, 0, clock.frames.get(), previous.frames.get());
        write_clock(old, 1, clock.seconds.get(), previous.seconds.get());
        write_clock(old, 2, clock.minutes.get(), previous.minutes.get());
        write_clock(old, 3, clock.hours.get(), previous.hours.get());
        let settings = profile.settings;
        write_switch(old, 4, u16::from(settings.language == Language::Japanese));
        write_switch(old, 5, special_word(settings.moonwalk));
        write_switch(old, 6, special_word(settings.weapon_reset));
        for &value in old.iter() {
            self.include(value);
        }
    }

    fn restart(&mut self, restart: RestartPoint) -> RestartPoint {
        let destination = destination_word(restart.destination);
        self.include(destination);

        let StationId(station) = restart.station;
        self.include(station);
        let area = area_word(restart.area);
        self.include(area);
        RestartPoint {
            destination: restart_destination(destination),
            area: stored_area(area),
            ..restart
        }
    }

    fn retained(&mut self, tail: &mut RetainedWords) {
        let RetainedWords(words) = tail;
        words.resize(RESIDUAL_TAIL, 0);
        if let Some(last) = words.last_mut() {
            *last = u16::from(low_byte(*last));
        }
        for &value in tail.words() {
            self.include(value.rotate_left(8));
        }
    }
}

fn projected_cell(
    run: &RunSnapshot,
    old: &types::save_files::ExploredCells,
    index: usize,
    part: MapContribution,
) -> MapContribution {
    let position = usize::from(part.position);
    let current = super::byte_at(run.maps[part.area].as_slice(), position);
    let previous = super::byte_at(old.as_slice(), position);
    let value = match run.history.get(index) {
        Some(retained) if current == previous => retained.value,
        _ => current,
    };
    MapContribution { value, ..part }
}

impl Rules<'_> {
    #[must_use]
    pub fn mount(self, cartridge: save_files::Cartridge) -> save_files::SaveFilesState {
        let run = self.cleared().run;
        save_files::SaveFilesState::power_on(
            cartridge,
            save_files::WorkingRun {
                profile: run.profile,
                maps: run.maps,
            },
        )
    }

    pub(super) fn positions(self) -> impl Iterator<Item = MapContribution> {
        MAP_AREAS
            .into_iter()
            .enumerate()
            .flat_map(move |(index, area)| {
                self.cells
                    .get(index)
                    .into_iter()
                    .flatten()
                    .map(move |&position| MapContribution {
                        area,
                        position,
                        value: 0,
                    })
            })
    }

    fn cells(self, run: &RunSnapshot) -> Vec<MapContribution> {
        let mut old_maps = blank_maps();
        for part in &run.history {
            super::write(
                old_maps[part.area].as_mut_slice(),
                usize::from(part.position),
                part.value,
            );
        }
        self.positions()
            .enumerate()
            .map(|(i, part)| projected_cell(run, &old_maps[part.area], i, part))
            .collect()
    }
}

impl StorageRules for Rules<'_> {
    fn project(&self, run: &RunSnapshot) -> Result<StoredRun, ControllerButton> {
        let mut total = Total::default();
        let mut progress = run.progress.clone();
        let mut tail = run.tail.clone();
        let profile = total.profile(run.profile.clone())?;
        total.progress(&mut progress);
        let restart = total.restart(run.restart);
        total.retained(&mut tail);
        let history = self.cells(run);
        let mut maps = blank_maps();
        for (i, part) in history.iter().enumerate() {
            total.contribution(i, u16::from(part.value));
            super::write(
                maps[part.area].as_mut_slice(),
                usize::from(part.position),
                part.value,
            );
        }
        Ok(StoredRun {
            run: RunSnapshot {
                profile,
                progress,
                restart,
                maps,
                tail,
                history,
            },
            check: CheckValue(total.sum),
        })
    }

    fn cleared(&self) -> StoredRun {
        StoredRun {
            check: CheckValue(0),
            run: RunSnapshot {
                profile: cleared_profile(),
                progress: cleared_progress(),
                maps: blank_maps(),
                restart: RestartPoint {
                    destination: save_files::Destination::Intro,
                    area: StoredArea::Known(Area::Crateria),
                    station: StationId(0),
                },
                history: self.positions().collect(),
                tail: RetainedWords(Vec::from([0; RESIDUAL_TAIL])),
            },
        }
    }
}

fn cleared_profile() -> PlayerProfile {
    let gear = Gear {
        items: types::Set::default(),
        beams: types::Set::default(),
        unnamed: UnnamedParts::NONE,
    };
    let blank = Binding::Unrecognized(OpaqueValue::Word(0));
    PlayerProfile {
        owned: gear,
        in_use: gear,
        controls: enum_map::EnumMap::from_fn(|_| blank),
        directions: enum_map::EnumMap::from_fn(|_| blank),
        settings: types::options::Settings::default(),
        energy: Stock::EMPTY,
        reserves: Stock::EMPTY,
        reserve_mode: Stored::Known(ReserveMode::NoTank),
        spare_supply_word: 0,
        ammunition: enum_map::EnumMap::default(),
        weapon: None,
        play_time: NO_PLAY_TIME,
        placement_disabled: 0,
        startup_word: 0,
        retained: RetainedWords(Vec::from([0; RESIDUAL_PROFILE])),
    }
}
fn cleared_progress() -> Progress {
    Progress {
        events: types::Set::default(),
        bosses: enum_map::EnumMap::default(),
        item_count: 0,
        items: ContentFlags::default(),
        changed_locations: ContentFlags::default(),
        doors: ContentFlags::default(),
        stations: ContentFlags::default(),
        elevators: ContentFlags::default(),
        maps_collected: types::Set::default(),
        pass_through: RetainedWords(Vec::from([0; RESIDUAL_PROGRESS])),
    }
}
