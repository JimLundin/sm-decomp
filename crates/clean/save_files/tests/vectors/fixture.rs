use super::image::{
    BatteryImage, CheckPair, CompletionMark, EncodedRun, ImageData, ImageSlot, MARK_BYTES,
    PAYLOAD_WORDS, RETAINED_BYTES, RememberedSelection, RetainedBytes, RetainedCartridgeData,
    SPARE_WORDS,
};
use enum_map::{Enum, EnumMap};
use save_files::MoveDirection;
use save_files::{
    CheckValue, ContentFlags, Destination, Gear, NO_PLAY_TIME, PlayerProfile, Progress,
    RestartPoint, RetainedWords, RunSnapshot, StorageRules, Stored, StoredArea, StoredRun,
    UnnamedParts, blank_maps,
};
use types::file_select::Slot;
use types::options::{Language, Settings, SpecialSetting};
use types::save_files::{Binding, Control, ExploredCells, MAP_BYTES, OpaqueValue};
use types::supplies::{Ammo, Selectable, Stock};
use types::{Area, BossKind, Event, Set, StationId};

pub(crate) const COMPLETED: u8 = 3;
pub(crate) const INCOMPLETE: u8 = 4;
pub(crate) const OTHER: u8 = 5;

pub(crate) const ENERGY: usize = 0;
pub(crate) const CAPACITY: usize = 1;
pub(crate) const DESTINATION: usize = 2;
pub(crate) const AREA: usize = 3;
pub(crate) const STATION: usize = 4;
pub(crate) const KEPT_PROFILE: usize = 5;
pub(crate) const PLACEMENT_DISABLED: usize = 6;
pub(crate) const STARTUP_WORD: usize = 7;
pub(crate) const EVENT: usize = 8;
pub(crate) const BOSS: usize = 9;
pub(crate) const ITEM_COUNT: usize = 10;
pub(crate) const MAP: usize = 11;
pub(crate) const TAIL: usize = 12;
const SETTINGS: usize = 13;

const JAPANESE: u16 = 1;
const WEAPON_RESET: u16 = 2;
const MOONWALK: u16 = 4;

pub(crate) const MAP_BYTE: usize = 43;

pub(crate) const INTRO: u16 = 0;
pub(crate) const IN_PLAY: u16 = 6;
pub(crate) const CERES_ARRIVAL: u16 = 7;
pub(crate) const ZEBES_FLIGHT: u16 = 8;
pub(crate) const CRATERIA: u16 = 4;
pub(crate) const CERES: u16 = 9;

const WORD_BITS: usize = 16;
const BOSS_KINDS: usize = 3;

const SLOTS: [Slot; 3] = [Slot::First, Slot::Second, Slot::Third];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fixture {
    Legacy,
    Bindings,
}

fn check_buttons(profile: &PlayerProfile) -> Result<(), types::ControllerButton> {
    if profile
        .controls
        .values()
        .chain(profile.directions.values())
        .any(|binding| *binding == Binding::Button(types::ControllerButton::Start))
    {
        return Err(types::ControllerButton::Start);
    }
    Ok(())
}
fn binding_word(format: Fixture, binding: Binding) -> Result<u16, types::ControllerButton> {
    if format == Fixture::Legacy {
        return Ok(0);
    }
    match binding {
        Binding::Button(types::ControllerButton::X) => Ok(1),
        Binding::Button(types::ControllerButton::Up) => Ok(2),
        Binding::Unrecognized(value) => Ok(opaque_word(value)),
        Binding::Button(other) => Err(other),
    }
}

pub(crate) const fn mark_of(byte: u8) -> CompletionMark {
    CompletionMark([byte; MARK_BYTES])
}

fn first_word(retained: &RetainedWords) -> u16 {
    retained.words().first().copied().unwrap_or(0)
}

fn opaque_word(value: OpaqueValue) -> u16 {
    match value {
        OpaqueValue::Byte(byte) => u16::from(byte),
        OpaqueValue::Word(word) => word,
    }
}

fn destination_code(destination: Destination) -> u16 {
    match destination {
        Destination::Intro => INTRO,
        Destination::InPlay => IN_PLAY,
        Destination::CeresArrival => CERES_ARRIVAL,
        Destination::ZebesFlight => ZEBES_FLIGHT,
        Destination::Unrecognized(value) => opaque_word(value),
    }
}

fn destination_of(code: u16) -> Destination {
    match code {
        INTRO => Destination::Intro,
        IN_PLAY => Destination::InPlay,
        CERES_ARRIVAL => Destination::CeresArrival,
        ZEBES_FLIGHT => Destination::ZebesFlight,
        _ => Destination::Unrecognized(OpaqueValue::Word(code)),
    }
}

fn area_code(area: StoredArea) -> u16 {
    match area {
        StoredArea::Known(Area::Crateria) => CRATERIA,
        StoredArea::Known(other) => {
            assert_eq!(other, Area::Ceres, "the fixture has no code for {other:?}");
            CERES
        }
        StoredArea::Unrecognized(value) => opaque_word(value),
    }
}

fn area_of(code: u16) -> StoredArea {
    match code {
        CRATERIA => StoredArea::Known(Area::Crateria),
        CERES => StoredArea::Known(Area::Ceres),
        _ => StoredArea::Unrecognized(OpaqueValue::Word(code)),
    }
}

fn members_word<K: Enum + Copy>(set: &Set<K>) -> u16 {
    set.members()
        .filter(|&member| member.into_usize() < WORD_BITS)
        .fold(0, |word, member| word | 1 << member.into_usize())
}

fn word_members<K: Enum>(word: u16) -> Set<K> {
    Set::<K>::from_fn(|member| {
        let bit = member.into_usize();
        bit < WORD_BITS && word >> bit & 1 == 1
    })
}

fn defeat_flag(area: Area, kind: BossKind) -> usize {
    area.into_usize()
        .wrapping_mul(BOSS_KINDS)
        .wrapping_add(kind.into_usize())
}

fn defeat_flags(area: Area, kinds: &Set<BossKind>) -> impl Iterator<Item = usize> {
    kinds.members().map(move |kind| defeat_flag(area, kind))
}

fn bosses_word(bosses: &EnumMap<Area, Set<BossKind>>) -> u16 {
    bosses
        .iter()
        .flat_map(|(area, kinds)| defeat_flags(area, kinds))
        .filter(|&flag| flag < WORD_BITS)
        .fold(0, |word, flag| word | 1 << flag)
}

fn word_bosses(word: u16) -> EnumMap<Area, Set<BossKind>> {
    EnumMap::from_fn(|area| {
        Set::from_fn(|kind| {
            let flag = defeat_flag(area, kind);
            flag < WORD_BITS && word >> flag & 1 == 1
        })
    })
}

fn no_gear() -> Gear {
    Gear {
        items: Set::default(),
        beams: Set::default(),
        unnamed: UnnamedParts::NONE,
    }
}

fn settings_word(settings: Settings) -> u16 {
    let language = match settings.language {
        Language::English => 0,
        Language::Japanese => JAPANESE,
    };
    let setting_bit = |setting, mask| match setting {
        SpecialSetting::Off => 0,
        SpecialSetting::On => mask,
    };
    language
        | setting_bit(settings.weapon_reset, WEAPON_RESET)
        | setting_bit(settings.moonwalk, MOONWALK)
}

fn settings_of(word: u16) -> Settings {
    let special = |mask| {
        if word & mask == 0 {
            SpecialSetting::Off
        } else {
            SpecialSetting::On
        }
    };
    Settings {
        language: if word & JAPANESE == 0 {
            Language::English
        } else {
            Language::Japanese
        },
        weapon_reset: special(WEAPON_RESET),
        moonwalk: special(MOONWALK),
    }
}

const NO_SUPPLY: Stock = Stock {
    count: 0,
    capacity: 0,
};

struct PayloadWords {
    energy: u16,
    capacity: u16,
    destination: u16,
    area: u16,
    station: u16,
    kept_profile: u16,
    placement_disabled: u16,
    startup_word: u16,
    event: u16,
    boss: u16,
    item_count: u16,
    map: u16,
    tail: u16,
    settings: u16,
    shoot: u16,
    up: u16,
}

fn payload_words(payload: &EncodedRun) -> PayloadWords {
    let words: &[u16; PAYLOAD_WORDS] = payload
        .as_slice()
        .try_into()
        .expect("a complete save payload");
    unpack(words)
}
fn unpack(words: &[u16; PAYLOAD_WORDS]) -> PayloadWords {
    let &[
        energy,
        capacity,
        destination,
        area,
        station,
        kept_profile,
        placement_disabled,
        startup_word,
        event,
        boss,
        item_count,
        map,
        tail,
        settings,
        shoot,
        up,
        ..,
    ] = words;
    PayloadWords {
        energy,
        capacity,
        destination,
        area,
        station,
        kept_profile,
        placement_disabled,
        startup_word,
        event,
        boss,
        item_count,
        map,
        tail,
        settings,
        shoot,
        up,
    }
}

const UNBOUND: Binding = Binding::Unrecognized(OpaqueValue::Word(0));

const fn unbound_control(_: Control) -> Binding {
    UNBOUND
}

const fn unbound_direction(_: MoveDirection) -> Binding {
    UNBOUND
}

const fn no_supply(_: Ammo) -> Stock {
    NO_SUPPLY
}

fn profile_of(words: &PayloadWords) -> PlayerProfile {
    PlayerProfile {
        owned: no_gear(),
        in_use: no_gear(),
        controls: EnumMap::from_fn(|c| {
            if c == Control::Shoot {
                Binding::Unrecognized(OpaqueValue::Word(words.shoot))
            } else {
                unbound_control(c)
            }
        }),
        directions: EnumMap::from_fn(|d| {
            if d == MoveDirection::Up {
                Binding::Unrecognized(OpaqueValue::Word(words.up))
            } else {
                unbound_direction(d)
            }
        }),
        settings: settings_of(words.settings),
        energy: Stock {
            count: words.energy,
            capacity: words.capacity,
        },
        reserves: NO_SUPPLY,
        reserve_mode: Stored::Unrecognized(OpaqueValue::Word(0)),
        spare_supply_word: 0,
        ammunition: EnumMap::from_fn(no_supply),
        weapon: Some(Stored::Known(Selectable::GrappleBeam)),
        play_time: NO_PLAY_TIME,
        placement_disabled: words.placement_disabled,
        startup_word: words.startup_word,
        retained: RetainedWords(Vec::from([words.kept_profile])),
    }
}

fn progress_of(words: &PayloadWords) -> Progress {
    Progress {
        events: word_members::<Event>(words.event),
        bosses: word_bosses(words.boss),
        item_count: words.item_count,
        items: ContentFlags::default(),
        changed_locations: ContentFlags::default(),
        doors: ContentFlags::default(),
        stations: ContentFlags::default(),
        elevators: ContentFlags::default(),
        maps_collected: Set::default(),
        pass_through: RetainedWords(Vec::new()),
    }
}

pub(crate) fn kept_map_byte(maps: &EnumMap<Area, ExploredCells>) -> u8 {
    maps[Area::Crateria]
        .as_slice()
        .get(MAP_BYTE)
        .copied()
        .expect("a map holds the kept byte")
}

pub(crate) fn map_with(byte: u8) -> ExploredCells {
    ExploredCells::new(
        (0..MAP_BYTES)
            .map(|at| match at {
                MAP_BYTE => byte,
                _ => 0,
            })
            .collect(),
    )
    .expect("a whole map")
}

fn kept_map(area: Area, blank: ExploredCells, byte: u8) -> ExploredCells {
    if area == Area::Crateria {
        map_with(byte)
    } else {
        blank
    }
}

impl StorageRules for Fixture {
    fn cleared(&self) -> StoredRun {
        Self::admit(&EncodedRun::zeroed())
    }
    fn project(&self, run: &RunSnapshot) -> Result<StoredRun, types::ControllerButton> {
        self.encode(run).map(|words| Self::admit(&words))
    }
}
impl Fixture {
    pub(crate) fn admit(words: &EncodedRun) -> StoredRun {
        StoredRun {
            run: Self::decode(words),
            check: CheckValue(words.as_slice().iter().copied().fold(0, u16::wrapping_add)),
        }
    }
    pub(crate) fn encode(self, run: &RunSnapshot) -> Result<EncodedRun, types::ControllerButton> {
        const SHOOT: usize = SETTINGS.strict_add(1);
        const UP: usize = SHOOT.strict_add(1);
        const PREFIX_WORDS: usize = UP.strict_add(1);
        const PADDING_WORDS: usize = PAYLOAD_WORDS.strict_sub(PREFIX_WORDS);
        let profile = &run.profile;
        check_buttons(profile)?;
        let StationId(station) = run.restart.station;
        let shoot = binding_word(self, profile.controls[Control::Shoot])?;
        let up = binding_word(self, profile.directions[MoveDirection::Up])?;
        let prefix = (0..PREFIX_WORDS).map(|offset| match offset {
            ENERGY => run.profile.energy.count,
            CAPACITY => run.profile.energy.capacity,
            DESTINATION => destination_code(run.restart.destination),
            AREA => area_code(run.restart.area),
            STATION => station,
            KEPT_PROFILE => first_word(&run.profile.retained),
            PLACEMENT_DISABLED => run.profile.placement_disabled,
            STARTUP_WORD => run.profile.startup_word,
            EVENT => members_word(&run.progress.events),
            BOSS => bosses_word(&run.progress.bosses),
            ITEM_COUNT => run.progress.item_count,
            MAP => u16::from(kept_map_byte(&run.maps)),
            TAIL => first_word(&run.tail),
            SETTINGS => settings_word(run.profile.settings),
            SHOOT => shoot,
            UP => up,
            _ => 0,
        });
        let words = prefix
            .chain(std::iter::repeat_n(0, PADDING_WORDS))
            .collect();
        Ok(EncodedRun::new(words).expect("a complete save payload"))
    }

    pub(crate) fn decode(payload: &EncodedRun) -> RunSnapshot {
        let words = payload_words(payload);
        let [map_byte, _] = words.map.to_le_bytes();
        let maps = blank_maps().map(|area, blank| kept_map(area, blank, map_byte));
        RunSnapshot {
            history: Vec::new(),
            profile: profile_of(&words),
            progress: progress_of(&words),
            maps,
            restart: RestartPoint {
                destination: destination_of(words.destination),
                area: area_of(words.area),
                station: StationId(words.station),
            },
            tail: RetainedWords(Vec::from([words.tail])),
        }
    }

    pub(crate) fn cartridge(image: &BatteryImage) -> ImageData {
        let mut reader = Reader {
            bytes: image.as_slice().to_vec(),
        };
        let mark = CompletionMark(reader.take(MARK_BYTES).try_into().unwrap());
        let selection = RememberedSelection {
            slot_word: reader.word(),
            check_word: reader.word(),
        };
        let bytes = RetainedBytes::new(reader.take(RETAINED_BYTES));
        let spare_words = [0_u16; SPARE_WORDS].map(|_| reader.word());
        let records = SLOTS.map(|_| reader.record());
        ImageData {
            slots: EnumMap::from_array(records),
            selection,
            mark,
            retained: RetainedCartridgeData {
                bytes: bytes.unwrap(),
                spare_words,
            },
        }
    }

    pub(crate) fn image(cartridge: &ImageData) -> BatteryImage {
        let selection = le_bytes(&[
            cartridge.selection.slot_word,
            cartridge.selection.check_word,
        ]);
        let slots = SLOTS
            .iter()
            .flat_map(|&slot| record_bytes(&cartridge.slots[slot]));
        let CompletionMark(mark) = cartridge.mark;
        let bytes = mark
            .into_iter()
            .chain(selection)
            .chain(cartridge.retained.bytes.as_slice().iter().copied())
            .chain(le_bytes(&cartridge.retained.spare_words))
            .chain(slots)
            .collect();
        BatteryImage::new(bytes).unwrap()
    }
}

fn le_bytes(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn record_bytes(record: &ImageSlot) -> Vec<u8> {
    let checks = [
        record.primary.sum,
        record.primary.complement,
        record.mirror.sum,
        record.mirror.complement,
    ];
    [le_bytes(record.payload.as_slice()), le_bytes(&checks)].concat()
}

struct Reader {
    bytes: Vec<u8>,
}

impl Reader {
    fn take(&mut self, count: usize) -> Vec<u8> {
        let after = self.bytes.get(count..).map(Vec::from);
        assert_ne!(after, None, "the image ends before {count} more bytes");
        let rest = after.expect("the image holds the bytes");
        self.bytes.truncate(count);
        core::mem::replace(&mut self.bytes, rest)
    }

    fn word(&mut self) -> u16 {
        u16::from_le_bytes(self.take(2).try_into().unwrap())
    }

    fn pair(&mut self) -> CheckPair {
        CheckPair {
            sum: self.word(),
            complement: self.word(),
        }
    }

    fn record(&mut self) -> ImageSlot {
        let words = (0..PAYLOAD_WORDS).map(|_| self.word()).collect();
        ImageSlot {
            payload: EncodedRun::new(words).unwrap(),
            primary: self.pair(),
            mirror: self.pair(),
        }
    }
}
