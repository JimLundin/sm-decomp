mod projection;
use ::save_files::{
    ContentFlags, Destination, Gear, MapContribution, MoveDirection, PlayerProfile, Progress,
    RestartPoint, RetainedWords, RunSnapshot, Stored, StoredArea, UnnamedParts, blank_maps,
};
use enum_map::{Enum, EnumMap};
pub use projection::Rules;
use types::options::{Language, Settings, SpecialSetting};
use types::save_files::{Binding, Control, OpaqueValue};
use types::supplies::{Ammo, ReserveMode, Selectable, Stock};
use types::{
    Area, Beam, BossKind, ControllerButton, Item, PlayFrames, PlayHours, PlayMinutes, PlaySeconds,
    PlayTime, Set, StationId,
};

use data::room::{EVENTS, EventFlag};
use data::save_files::PACKED_BYTES;

use super::{EncodedRun, Format};
use crate::exact::pad;

const PROFILE: usize = 48;
const PROFILE_BYTES: usize = PROFILE * 2;
const PROGRESS_BYTES: usize = 244;
const PROGRESS: std::ops::Range<usize> = 96..96 + PROGRESS_BYTES;
const MAP: std::ops::Range<usize> = 348..348 + PACKED_BYTES;
const TAIL: usize = MAP.end;
const MAP_AREAS: [Area; data::save_files::MAP_AREAS] = [
    Area::Crateria,
    Area::Brinstar,
    Area::Norfair,
    Area::WreckedShip,
    Area::Maridia,
    Area::Tourian,
];
const AREAS: [Area; 7] = {
    let [crateria, brinstar, norfair, wrecked_ship, maridia, tourian] = MAP_AREAS;
    [
        crateria,
        brinstar,
        norfair,
        wrecked_ship,
        maridia,
        tourian,
        Area::Ceres,
    ]
};
struct FlagWord<K> {
    mask: u16,
    key: K,
}

impl<K> FlagWord<K> {
    const fn new(mask: u16, key: K) -> Self {
        Self { mask, key }
    }
}

const ITEMS: [FlagWord<Item>; 11] = [
    FlagWord::new(1, Item::VariaSuit),
    FlagWord::new(2, Item::SpringBall),
    FlagWord::new(4, Item::MorphBall),
    FlagWord::new(8, Item::ScrewAttack),
    FlagWord::new(0x20, Item::GravitySuit),
    FlagWord::new(0x100, Item::HiJumpBoots),
    FlagWord::new(0x200, Item::SpaceJump),
    FlagWord::new(0x1000, Item::Bombs),
    FlagWord::new(0x2000, Item::SpeedBooster),
    FlagWord::new(0x4000, Item::GrappleBeam),
    FlagWord::new(0x8000, Item::XRayScope),
];
const BEAMS: [FlagWord<Beam>; 5] = [
    FlagWord::new(1, Beam::Wave),
    FlagWord::new(2, Beam::Ice),
    FlagWord::new(4, Beam::Spazer),
    FlagWord::new(8, Beam::Plasma),
    FlagWord::new(0x1000, Beam::Charge),
];
const BOSSES: [FlagWord<BossKind>; 3] = [
    FlagWord::new(1, BossKind::MainBoss),
    FlagWord::new(2, BossKind::MiniBoss),
    FlagWord::new(4, BossKind::Torizo),
];
const WEAPONS: [Option<Selectable>; 6] = [
    None,
    Some(Selectable::Ammo(Ammo::Missiles)),
    Some(Selectable::Ammo(Ammo::SuperMissiles)),
    Some(Selectable::Ammo(Ammo::PowerBombs)),
    Some(Selectable::GrappleBeam),
    Some(Selectable::XRayScope),
];

const RESERVE_MODE: usize = 15;
const SPARE_SUPPLY: usize = 27;

const fn direction(direction: MoveDirection) -> usize {
    match direction {
        MoveDirection::Up => 4,
        MoveDirection::Down => 5,
        MoveDirection::Left => 6,
        MoveDirection::Right => 7,
    }
}

const fn binding(control: Control) -> usize {
    match control {
        Control::Shoot => 8,
        Control::Jump => 9,
        Control::Run => 10,
        Control::ItemCancel => 11,
        Control::ItemSelect => 12,
        Control::AimUp => 14,
        Control::AimDown => 13,
    }
}

struct StockWords {
    current: usize,
    maximum: usize,
}

const ENERGY: StockWords = StockWords {
    current: 16,
    maximum: 17,
};
const RESERVES: StockWords = StockWords {
    current: 26,
    maximum: 25,
};

const fn ammo(kind: Ammo) -> StockWords {
    let current = match kind {
        Ammo::Missiles => 18_usize,
        Ammo::SuperMissiles => 20,
        Ammo::PowerBombs => 22,
    };
    StockWords {
        current,
        maximum: current.wrapping_add(1),
    }
}

const fn low_byte(word: u16) -> u8 {
    let [byte, _] = word.to_le_bytes();
    byte
}

fn word(value: OpaqueValue) -> u16 {
    match value {
        OpaqueValue::Byte(byte) => u16::from(byte),
        OpaqueValue::Word(word) => word,
    }
}

fn bits<K: Enum + Copy>(raw: u16, table: &[FlagWord<K>]) -> Set<K> {
    let mut set = Set::default();
    for flag in table {
        if raw & flag.mask != 0 {
            set.insert(flag.key);
        } else {
            set.remove(flag.key);
        }
    }
    set
}

fn overlay<K: Enum + Copy>(raw: u16, table: &[FlagWord<K>], set: &Set<K>) -> u16 {
    table.iter().fold(raw, |bits, flag| {
        (bits & !flag.mask) | if set.contains(flag.key) { flag.mask } else { 0 }
    })
}

fn unnamed_mask<K>(table: &[FlagWord<K>]) -> u16 {
    !table.iter().fold(0, |named, flag| named | flag.mask)
}

struct BitPosition {
    raw: u32,
    packed: usize,
}

fn bit_positions(mask: u16) -> impl Iterator<Item = BitPosition> {
    (0..u16::BITS)
        .filter(move |&raw| mask.wrapping_shr(raw) & 1 != 0)
        .enumerate()
        .map(|(packed, raw)| BitPosition { raw, packed })
}

impl BitPosition {
    const fn gathered(&self, raw: u16) -> u16 {
        (raw.wrapping_shr(self.raw) & 1) << self.packed
    }

    const fn scattered(&self, packed: u16) -> u16 {
        ((packed >> self.packed) & 1).wrapping_shl(self.raw)
    }
}

fn gather(raw: u16, mask: u16) -> u16 {
    bit_positions(mask).fold(0, |packed, position| packed | position.gathered(raw))
}

fn scatter(packed: u16, mask: u16) -> u16 {
    bit_positions(mask).fold(0, |raw, position| raw | position.scattered(packed))
}

fn unnamed_parts(items: u16, beams: u16) -> UnnamedParts {
    let item_mask = unnamed_mask(&ITEMS);
    UnnamedParts(
        gather(items, item_mask)
            | gather(beams, unnamed_mask(&BEAMS)).wrapping_shl(item_mask.count_ones()),
    )
}

fn gear_pair(gear: &Gear) -> [u16; 2] {
    let item_mask = unnamed_mask(&ITEMS);
    let UnnamedParts(parts) = gear.unnamed;
    [
        overlay(scatter(parts, item_mask), &ITEMS, &gear.items),
        overlay(
            scatter(
                parts.wrapping_shr(item_mask.count_ones()),
                unnamed_mask(&BEAMS),
            ),
            &BEAMS,
            &gear.beams,
        ),
    ]
}

const UNSAVED_BUTTON: ControllerButton = ControllerButton::Start;

fn save_word(button: ControllerButton) -> Option<u16> {
    if button == UNSAVED_BUTTON {
        None
    } else {
        Some(pad::bit(button))
    }
}

const fn button(value: u16) -> Binding {
    match pad::single_button(value) {
        Some(UNSAVED_BUTTON) | None => Binding::Unrecognized(OpaqueValue::Word(value)),
        Some(button) => Binding::Button(button),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unencodable(pub ControllerButton);

fn button_word(binding: Binding) -> Result<u16, Unencodable> {
    match binding {
        Binding::Unrecognized(value) => Ok(word(value)),
        Binding::Button(button) => save_word(button).ok_or(Unencodable(button)),
    }
}

struct BindingWords {
    directions: [u16; 4],
    controls: [u16; 7],
}

fn binding_words(profile: &PlayerProfile) -> Result<BindingWords, Unencodable> {
    let directions = encode_bindings(
        profile
            .directions
            .iter()
            .map(|(way, &key)| BindingWord {
                offset: direction(way),
                key,
            })
            .collect(),
        4,
    )?;
    Ok(BindingWords {
        directions,
        controls: control_words(&profile.controls)?,
    })
}

pub fn writable(profile: &PlayerProfile) -> Result<(), Unencodable> {
    for &binding in profile.directions.values().chain(profile.controls.values()) {
        if binding == Binding::Button(UNSAVED_BUTTON) {
            return Err(Unencodable(UNSAVED_BUTTON));
        }
    }
    Ok(())
}

fn read(raw: &[u16], index: usize) -> u16 {
    raw.get(index).copied().unwrap_or(0)
}

fn byte_at(raw: &[u8], index: usize) -> u8 {
    raw.get(index).copied().unwrap_or(0)
}

fn write<T>(raw: &mut [T], index: usize, value: T) {
    if let Some(out) = raw.get_mut(index) {
        *out = value;
    }
}

const fn special_setting(word: u16) -> SpecialSetting {
    if word == 0 {
        SpecialSetting::Off
    } else {
        SpecialSetting::On
    }
}

fn read_gear(raw: &[u16], offset: usize) -> Gear {
    let items = read(raw, offset);
    let beams = read(raw, offset.wrapping_add(2));
    Gear {
        items: bits(items, &ITEMS),
        beams: bits(beams, &BEAMS),
        unnamed: unnamed_parts(items, beams),
    }
}

fn read_stock(raw: &[u16], words: &StockWords) -> Stock {
    Stock {
        count: read(raw, words.current),
        capacity: read(raw, words.maximum),
    }
}

fn profile_history() -> impl Iterator<Item = usize> {
    (28..34).chain(36..PROFILE)
}
fn weapon(weapon_word: u16) -> Option<Stored<Selectable>> {
    match WEAPONS.get(usize::from(weapon_word)) {
        Some(&value) => value.map(Stored::Known),
        None => Some(Stored::Unrecognized(OpaqueValue::Word(weapon_word))),
    }
}

fn stored_area(value: u16) -> StoredArea {
    match AREAS.get(usize::from(value)) {
        Some(&area) => StoredArea::Known(area),
        None => StoredArea::Unrecognized(OpaqueValue::Word(value)),
    }
}

fn decode_profile(raw: &[u16]) -> PlayerProfile {
    let weapon_word = read(raw, 24);
    PlayerProfile {
        owned: read_gear(raw, 1),
        in_use: read_gear(raw, 0),
        controls: EnumMap::from_fn(|control| button(read(raw, binding(control)))),
        directions: EnumMap::from_fn(|way| button(read(raw, direction(way)))),
        settings: Settings {
            language: if read(raw, 32) == 0 {
                Language::English
            } else {
                Language::Japanese
            },
            moonwalk: special_setting(read(raw, 33)),
            weapon_reset: special_setting(read(raw, 36)),
        },
        energy: read_stock(raw, &ENERGY),
        reserves: read_stock(raw, &RESERVES),
        reserve_mode: reserve_mode(read(raw, RESERVE_MODE)),
        spare_supply_word: read(raw, SPARE_SUPPLY),
        ammunition: EnumMap::from_fn(|kind| read_stock(raw, &ammo(kind))),
        weapon: weapon(weapon_word),
        play_time: clock_at(raw, 28),
        placement_disabled: read(raw, 34),
        startup_word: read(raw, 35),
        retained: RetainedWords(profile_history().map(|i| read(raw, i)).collect()),
    }
}

fn clock_part<Part: TryFrom<u8>>(word: u16, zero: Part) -> Part {
    u8::try_from(word)
        .ok()
        .and_then(|value| Part::try_from(value).ok())
        .unwrap_or(zero)
}

fn clock_at(raw: &[u16], start: usize) -> PlayTime {
    PlayTime {
        frames: clock_part(read(raw, start.wrapping_add(0)), PlayFrames::ZERO),
        seconds: clock_part(read(raw, start.wrapping_add(1)), PlaySeconds::ZERO),
        minutes: clock_part(read(raw, start.wrapping_add(2)), PlayMinutes::ZERO),
        hours: clock_part(read(raw, start.wrapping_add(3)), PlayHours::ZERO),
    }
}

pub fn control_words(
    controls: &types::save_files::ControlBindings,
) -> Result<[u16; 7], Unencodable> {
    encode_bindings(
        controls
            .iter()
            .map(|(control, &key)| BindingWord {
                offset: binding(control),
                key,
            })
            .collect(),
        8,
    )
}

struct BindingWord {
    offset: usize,
    key: Binding,
}

fn encode_bindings<const N: usize>(
    bindings: Vec<BindingWord>,
    base: usize,
) -> Result<[u16; N], Unencodable> {
    let mut values = [0; N];
    for BindingWord { offset, key } in bindings {
        write(&mut values, offset.wrapping_sub(base), button_word(key)?);
    }
    Ok(values)
}

#[must_use]
pub fn gear_words(gear: &Gear) -> [u16; 2] {
    gear_pair(gear)
}

fn copy_prefix(destination: &mut [u16], source: &[u16]) {
    let count = destination.len().min(source.len());
    if let (Some(out), Some(words)) = (destination.get_mut(..count), source.get(..count)) {
        out.copy_from_slice(words);
    }
}

fn write_gear(raw: &mut [u16], offset: usize, gear: &Gear) {
    let [items, beams] = gear_pair(gear);
    write(raw, offset, items);
    write(raw, offset.wrapping_add(2), beams);
}

fn write_stock(raw: &mut [u16], words: &StockWords, values: Stock) {
    write(raw, words.current, values.count);
    write(raw, words.maximum, values.capacity);
}

fn profile_words(profile: &PlayerProfile, bindings: &BindingWords) -> [u16; PROFILE] {
    let mut words = [0; PROFILE];
    write_profile(profile, bindings, &mut words);
    words
}

fn reserve_mode_value(value: Stored<ReserveMode>) -> u16 {
    match value {
        Stored::Unrecognized(opaque) => word(opaque),
        Stored::Known(ReserveMode::NoTank) => 0,
        Stored::Known(ReserveMode::Automatic) => 1,
        Stored::Known(ReserveMode::Manual) => 2,
    }
}
fn weapon_value(value: Option<Stored<Selectable>>) -> u16 {
    match value {
        Some(Stored::Unrecognized(opaque)) => word(opaque),
        None => 0,
        Some(Stored::Known(Selectable::Ammo(Ammo::Missiles))) => 1,
        Some(Stored::Known(Selectable::Ammo(Ammo::SuperMissiles))) => 2,
        Some(Stored::Known(Selectable::Ammo(Ammo::PowerBombs))) => 3,
        Some(Stored::Known(Selectable::GrappleBeam)) => 4,
        Some(Stored::Known(Selectable::XRayScope)) => 5,
    }
}
fn write_profile(profile: &PlayerProfile, bindings: &BindingWords, raw: &mut [u16]) {
    for (index, i) in profile_history().enumerate() {
        write(raw, i, read(profile.retained.words(), index));
    }
    write_gear(raw, 0, &profile.in_use);
    write_gear(raw, 1, &profile.owned);
    copy_prefix(raw.get_mut(4..).unwrap_or_default(), &bindings.directions);

    write(raw, RESERVE_MODE, reserve_mode_value(profile.reserve_mode));
    write(raw, SPARE_SUPPLY, profile.spare_supply_word);
    copy_prefix(raw.get_mut(8..).unwrap_or_default(), &bindings.controls);
    write_stock(raw, &ENERGY, profile.energy);
    write_stock(raw, &RESERVES, profile.reserves);
    for (kind, &values) in &profile.ammunition {
        write_stock(raw, &ammo(kind), values);
    }

    write(raw, 24, weapon_value(profile.weapon));
    encode_play_settings(profile, raw);
}

fn encode_play_settings(profile: &PlayerProfile, raw: &mut [u16]) {
    let clock = profile.play_time;
    let old = clock_at(raw, 28);
    write_clock(raw, 28, clock.frames.get(), old.frames.get());
    write_clock(raw, 29, clock.seconds.get(), old.seconds.get());
    write_clock(raw, 30, clock.minutes.get(), old.minutes.get());
    write_clock(raw, 31, clock.hours.get(), old.hours.get());

    let language = match profile.settings.language {
        Language::English => 0,
        Language::Japanese => 1,
    };
    write_switch(raw, 32, language);
    write_switch(raw, 33, special_word(profile.settings.moonwalk));
    write_switch(raw, 36, special_word(profile.settings.weapon_reset));
    write(raw, 34, profile.placement_disabled);
    write(raw, 35, profile.startup_word);
}

fn write_clock(raw: &mut [u16], index: usize, value: u8, previous: u8) {
    if previous != value {
        write(raw, index, u16::from(value));
    }
}

const fn special_word(setting: SpecialSetting) -> u16 {
    match setting {
        SpecialSetting::Off => 0,
        SpecialSetting::On => 1,
    }
}

fn write_switch(raw: &mut [u16], index: usize, value: u16) {
    if (value != 0) != (read(raw, index) != 0) {
        write(raw, index, value);
    }
}

fn window<T>(raw: &[T], range: std::ops::Range<usize>) -> &[T] {
    match raw.get(range) {
        Some(values) => values,
        None => &[],
    }
}

fn content(bytes: &[u8]) -> ContentFlags {
    ContentFlags(
        (0..=u16::MAX)
            .take(bytes.len().saturating_mul(8))
            .filter(|&index| byte_at(bytes, usize::from(index / 8)) & (1 << (index % 8)) != 0)
            .collect(),
    )
}

fn write_content(bytes: &mut [u8], ContentFlags(flags): &ContentFlags) {
    bytes.fill(0);
    for &index in flags {
        if let Some(byte) = bytes.get_mut(usize::from(index / 8)) {
            *byte |= 1 << (index % 8);
        }
    }
}

struct AreaFlag {
    area: Area,
    slot: u16,
}

impl AreaFlag {
    fn from_bit(flag: u16) -> Option<Self> {
        let &area = AREAS.get(usize::from(flag / 8))?;
        Some(Self {
            area,
            slot: flag % 8,
        })
    }
}

fn area_flag_bytes(ContentFlags(flags): &ContentFlags) -> EnumMap<Area, u8> {
    let placed: Vec<AreaFlag> = flags
        .iter()
        .copied()
        .filter_map(AreaFlag::from_bit)
        .collect();
    EnumMap::<Area, u8>::default().map(|area, empty| area_byte(&placed, area, empty))
}

fn area_byte(placed: &[AreaFlag], area: Area, empty: u8) -> u8 {
    placed
        .iter()
        .filter(|flag| flag.area == area)
        .fold(empty, |byte, flag| byte | (1 << flag.slot))
}

struct ProgressFlagSpans {
    changed_locations: std::ops::Range<usize>,
    items: std::ops::Range<usize>,
    doors: std::ops::Range<usize>,
}

const PROGRESS_FLAGS: ProgressFlagSpans = ProgressFlagSpans {
    changed_locations: 16..80,
    items: 80..144,
    doors: 144..208,
};

fn area_index(area: Area) -> Option<usize> {
    AREAS.iter().position(|&known| known == area)
}

fn area_bosses(raw: &[u8], area: Area, none: Set<BossKind>) -> Set<BossKind> {
    match area_index(area) {
        Some(index) => bits(
            u16::from(byte_at(raw, 8_usize.wrapping_add(index))),
            &BOSSES,
        ),
        None => none,
    }
}

fn area_bytes(raw: &[u8], first: usize) -> Vec<u8> {
    (0..AREAS.len())
        .map(|index| byte_at(raw, first.wrapping_add(index.wrapping_mul(2))))
        .collect()
}

fn progress_history() -> impl Iterator<Item = usize> {
    (0..16).chain(208..216).chain(230..PROGRESS_BYTES)
}
fn historical_byte(raw: &[u8], index: usize) -> u16 {
    let value = byte_at(raw, index);
    if (8..15).contains(&index) {
        return u16::from(value) & unnamed_mask(&BOSSES);
    }
    EVENTS
        .into_iter()
        .filter(|flag| usize::from(flag.bit / 8) == index)
        .fold(u16::from(value), |left, flag| left & !(1 << (flag.bit % 8)))
}
fn decode_progress(raw: &[u8], item_count: u16) -> Progress {
    let events = EVENTS
        .into_iter()
        .filter(|&EventFlag { bit, .. }| byte_at(raw, usize::from(bit / 8)) & (1 << (bit % 8)) != 0)
        .map(|flag| flag.event)
        .collect();
    let bosses =
        EnumMap::<Area, Set<BossKind>>::default().map(|area, none| area_bosses(raw, area, none));
    let maps_collected = AREAS
        .into_iter()
        .enumerate()
        .filter(|&(index, _)| byte_at(raw, 232_usize.wrapping_add(index)) != 0)
        .map(|(_, area)| area)
        .collect();
    let stations = area_bytes(raw, 216);
    let elevators = area_bytes(raw, 217);
    Progress {
        events,
        bosses,
        item_count,
        items: content(window(raw, PROGRESS_FLAGS.items)),
        changed_locations: content(window(raw, PROGRESS_FLAGS.changed_locations)),
        doors: content(window(raw, PROGRESS_FLAGS.doors)),
        stations: content(&stations),
        elevators: content(&elevators),
        maps_collected,
        pass_through: RetainedWords(
            progress_history()
                .map(|index| historical_byte(raw, index))
                .collect(),
        ),
    }
}

fn encode_progress(progress: &Progress, raw: &mut [u8]) {
    for (index, i) in progress_history().enumerate() {
        write(raw, i, low_byte(read(progress.pass_through.words(), index)));
    }
    for EventFlag { bit, event } in EVENTS {
        write_progress_event(progress, raw, bit, event);
    }
    let stations = area_flag_bytes(&progress.stations);
    let elevators = area_flag_bytes(&progress.elevators);
    for (index, area) in AREAS.into_iter().enumerate() {
        let boss = 8_usize.wrapping_add(index);
        write(
            raw,
            boss,
            low_byte(overlay(
                u16::from(byte_at(raw, boss)),
                &BOSSES,
                &progress.bosses[area],
            )),
        );
        write_collected_map(progress, raw, index, area);
        let slot = index.wrapping_mul(2);
        write(raw, 216_usize.wrapping_add(slot), stations[area]);
        write(raw, 217_usize.wrapping_add(slot), elevators[area]);
    }
    write_content(
        raw.get_mut(PROGRESS_FLAGS.changed_locations)
            .unwrap_or_default(),
        &progress.changed_locations,
    );
    write_content(
        raw.get_mut(PROGRESS_FLAGS.items).unwrap_or_default(),
        &progress.items,
    );
    write_content(
        raw.get_mut(PROGRESS_FLAGS.doors).unwrap_or_default(),
        &progress.doors,
    );
}

const fn reserve_mode(value: u16) -> Stored<ReserveMode> {
    match value {
        0 => Stored::Known(ReserveMode::NoTank),
        1 => Stored::Known(ReserveMode::Automatic),
        2 => Stored::Known(ReserveMode::Manual),
        _ => Stored::Unrecognized(OpaqueValue::Word(value)),
    }
}

const fn restart_destination(value: u16) -> Destination {
    match value {
        0 => Destination::Intro,
        5 => Destination::InPlay,
        0x1f => Destination::CeresArrival,
        0x22 => Destination::ZebesFlight,
        _ => Destination::Unrecognized(OpaqueValue::Word(value)),
    }
}

fn write_progress_event(progress: &Progress, raw: &mut [u8], number: u8, event: types::Event) {
    let position = usize::from(number / 8);
    let mask = 1 << (number % 8);
    let set = if progress.events.contains(event) {
        mask
    } else {
        0
    };
    write(raw, position, (byte_at(raw, position) & !mask) | set);
}

fn write_collected_map(progress: &Progress, raw: &mut [u8], index: usize, area: Area) {
    let position = 232_usize.wrapping_add(index);
    if progress.maps_collected.contains(area) != (byte_at(raw, position) != 0) {
        let marked = if progress.maps_collected.contains(area) {
            u8::MAX
        } else {
            0
        };
        write(raw, position, marked);
    }
}

fn unpack_map(map: &mut [u8], indices: &[u8], packed: &mut std::slice::Iter<'_, u8>) {
    for (&index, &value) in indices.iter().zip(packed) {
        write(map, usize::from(index), value);
    }
}

fn pack_map(map: &[u8], indices: &[u8], old: &mut std::slice::Iter<'_, u8>) -> Vec<u8> {
    let mut original = [0; types::save_files::MAP_BYTES];
    let values: Vec<u8> = old.take(indices.len()).copied().collect();
    unpack_map(&mut original, indices, &mut values.iter());
    indices
        .iter()
        .zip(values)
        .map(|(&index, previous)| packed_byte(map, &original, usize::from(index), previous))
        .collect()
}

fn packed_byte(map: &[u8], original: &[u8], position: usize, previous: u8) -> u8 {
    let current = byte_at(map, position);
    if current == byte_at(original, position) {
        previous
    } else {
        current
    }
}

impl Format {
    pub(super) fn decode_run(&self, payload: &EncodedRun) -> RunSnapshot {
        let words = payload.as_slice();
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        let mut maps = blank_maps();
        let map = window(&bytes, MAP);
        let mut packed = map.iter();
        for (area, indices) in MAP_AREAS.into_iter().zip(&self.0.projection) {
            unpack_map(maps[area].as_mut_slice(), indices, &mut packed);
        }
        RunSnapshot {
            profile: decode_profile(window(words, 0..PROFILE)),
            progress: decode_progress(window(&bytes, PROGRESS), read(words, 173)),
            maps,
            history: self
                .rules()
                .positions()
                .enumerate()
                .map(|(i, part)| MapContribution {
                    value: byte_at(map, i),
                    ..part
                })
                .collect(),
            restart: RestartPoint {
                destination: restart_destination(read(words, 170)),
                area: stored_area(read(words, 172)),
                station: StationId(read(words, 171)),
            },
            tail: RetainedWords(
                bytes
                    .get(TAIL..)
                    .into_iter()
                    .flat_map(|tail| tail.chunks(2))
                    .map(|pair| u16::from_le_bytes([byte_at(pair, 0), byte_at(pair, 1)]))
                    .collect(),
            ),
        }
    }

    fn packed_maps(&self, run: &RunSnapshot) -> Vec<u8> {
        let old_values: Vec<u8> = run
            .history
            .iter()
            .map(|entry| entry.value)
            .chain(std::iter::repeat(0))
            .take(self.0.projection.iter().map(Vec::len).sum())
            .collect();
        let mut old = old_values.iter();
        MAP_AREAS
            .into_iter()
            .zip(&self.0.projection)
            .flat_map(|(current_area, indices)| {
                pack_map(run.maps[current_area].as_slice(), indices, &mut old)
            })
            .collect()
    }

    pub(super) fn encode_run(&self, run: &RunSnapshot) -> Result<EncodedRun, Unencodable> {
        let profile = profile_words(&run.profile, &binding_words(&run.profile)?);
        let mut payload = EncodedRun::zeroed();
        let words = payload.as_mut_slice();
        copy_prefix(words, &profile);
        write(words, 170, destination_word(run.restart.destination));
        let StationId(station) = run.restart.station;
        write(words, 171, station);
        write(words, 172, area_word(run.restart.area));
        write(words, 173, run.progress.item_count);
        let mut pairs = [BLANK_WORD; super::PAYLOAD_WORDS];
        for (pair, word) in pairs.iter_mut().zip(words.iter()) {
            *pair = word.to_le_bytes();
        }
        let bytes = pairs.as_flattened_mut();
        encode_progress(&run.progress, bytes.get_mut(PROGRESS).unwrap_or_default());
        let mut packed = self.packed_maps(run);
        let map_bytes = bytes.get_mut(MAP).unwrap_or_default();
        packed.truncate(map_bytes.len());
        if let Some(filled) = map_bytes.get_mut(..packed.len()) {
            filled.copy_from_slice(&packed);
        }
        write_tail(bytes.get_mut(TAIL..).unwrap_or_default(), &run.tail);
        for (word, pair) in words.iter_mut().zip(pairs) {
            *word = u16::from_le_bytes(pair);
        }
        Ok(payload)
    }
}

const BLANK_WORD: [u8; 2] = [0; 2];

fn destination_word(destination: Destination) -> u16 {
    match destination {
        Destination::Intro => 0,
        Destination::InPlay => 5,
        Destination::CeresArrival => 0x1f,
        Destination::ZebesFlight => 0x22,
        Destination::Unrecognized(value) => word(value),
    }
}

fn area_word(area: StoredArea) -> u16 {
    match area {
        StoredArea::Known(Area::Crateria) => 0,
        StoredArea::Known(Area::Brinstar) => 1,
        StoredArea::Known(Area::Norfair) => 2,
        StoredArea::Known(Area::WreckedShip) => 3,
        StoredArea::Known(Area::Maridia) => 4,
        StoredArea::Known(Area::Tourian) => 5,
        StoredArea::Known(Area::Ceres) => 6,
        StoredArea::Unrecognized(value) => word(value),
    }
}

fn write_tail(tail_slot: &mut [u8], retained: &RetainedWords) {
    let bytes: Vec<u8> = retained
        .words()
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    crate::exact::copy_prefix(tail_slot, &bytes);
}

#[must_use]
pub fn profile_from_bytes(bytes: &[u8; PROFILE_BYTES]) -> PlayerProfile {
    let (pairs, _) = bytes.as_chunks::<2>();
    let words: Vec<u16> = pairs.iter().copied().map(u16::from_le_bytes).collect();
    decode_profile(&words)
}

#[must_use]
pub fn progress_from_bytes(bytes: &[u8; PROGRESS_BYTES], item_count: u16) -> Progress {
    decode_progress(bytes, item_count)
}

pub fn profile_bytes(profile: &PlayerProfile) -> Result<[u8; PROFILE_BYTES], Unencodable> {
    let words = profile_words(profile, &binding_words(profile)?);
    let mut bytes = [0; PROFILE_BYTES];
    crate::exact::copy_prefix(&mut bytes, words.map(u16::to_le_bytes).as_flattened());
    Ok(bytes)
}

pub(crate) fn visited_stations(
    ContentFlags(flags): &ContentFlags,
) -> EnumMap<Area, std::collections::BTreeSet<types::StationId>> {
    let mut visited = EnumMap::<Area, std::collections::BTreeSet<types::StationId>>::default();
    for AreaFlag { area, slot } in flags.iter().copied().filter_map(AreaFlag::from_bit) {
        let _ = visited[area].insert(types::StationId(slot));
    }
    visited
}
