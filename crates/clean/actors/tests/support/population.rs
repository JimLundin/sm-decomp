use crate::{ActorName, actor_names};
use actors::colour::PaletteOwners;
use actors::population::placing::{PopulationColourSets, PopulationPlacement, RidleyRoomColours};
use actors::population::roster::{HeadActor, RoomActor, StationActor, StationProgress};
use actors::population::stage::{ColourSet, Stage};
use actors::vent::VentMount;
use actors::vent::puff::VentFacing;
use actors::{
    ActorFamily, ColourRun, Population, PopulationAnswer, PopulationEntry, PopulationReply,
    answer_population,
};
use core::num::Wrapping;
use render::{
    ActorOwner, ActorSet, Colour, ColourOwner, OwnerSets, SEEN_COLOURS, SeenColours, SpriteSet,
};
use serde::Deserialize;
use shared_random::RandomNumber;
use types::{Pair, Side};

pub(crate) const HEAD: actors::population::HeadInputs = actors::population::HeadInputs {
    fight: actors::bosses::ridley::flight::Fight {
        samus_energy: 99,
        hits_taken: 0,
    },
    passage: actors::bosses::ridley::phase::RidleyPassage::Clear,
    picture: actors::bosses::ridley::fight::picture::FightPictureInputs::LEFT_UNHURT,
    finished: actors::population::inputs::GameFrames(0),
};

pub(crate) const PALETTE_OWNERS: PaletteOwners = PaletteOwners {
    doors: ActorOwner(0),
    his_door: ActorOwner(1),
    baby: ActorOwner(2),
    ridley: ActorOwner(3),
    ridley_species: ActorOwner(4),
    flyby: ActorOwner(5),
    wall_tiles: ActorOwner(6),
};
pub(crate) fn sprite_sets() -> OwnerSets {
    let ActorOwner(last) = PALETTE_OWNERS.wall_tiles;
    let actors_by_number = (0..=last).map(sprite_assignment).collect();
    OwnerSets {
        beam: SpriteSet::FIRST,
        suit: SpriteSet::FIRST,
        flashing: SpriteSet::FIRST,
        common: SpriteSet::FIRST,
        actors_by_number,
    }
}

fn sprite_assignment(number: u16) -> Option<ActorSet> {
    match ActorOwner(number) {
        owner if owner == PALETTE_OWNERS.his_door => Some(ActorSet::Sprite(SpriteSet::of::<2>())),
        owner if owner == PALETTE_OWNERS.ridley => Some(ActorSet::Sprite(SpriteSet::of::<7>())),
        _ => None,
    }
}

const CALM_BASE: u16 = 0x100;
const ESCAPE_BASE: u16 = 0x200;
const BABY_BASE: u16 = 0x300;
const DOOR_BASE: u16 = 0x400;
const PLACE: u16 = 0x40;

use actors::bosses::ridley::outcome::RidleyOutcome;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PopulationRow {
    id: String,
    entries: Vec<String>,
    stage: StageName,
    ridley_outcome: Option<RidleyOutcome>,
    progress: Option<Vec<ProgressKey>>,
    random: u16,
    population: Vec<EntryRow>,
    after: After,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum StageName {
    Calm,
    Escape,
    Getaway,
}

impl StageName {
    const fn stage(self) -> Stage {
        match self {
            Self::Calm => Stage::Calm,
            Self::Escape => Stage::Escape,
            Self::Getaway => Stage::Getaway,
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum DoorName {
    Door,
    RidleyDoor,
    ShaftDoor,
    GetawayWall,
    Overlay,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum VentName {
    Down,
    Left,
    Right,
    Up,
    ShaftLeft,
    ShaftRight,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryRow {
    door: Option<DoorName>,
    facing: Option<Side>,
    side: Option<Side>,
    vent: Option<VentName>,
    ridley: Option<RidleyEntry>,
}

impl EntryRow {
    fn door_entry(&self, door: DoorName) -> ActorFamily {
        match door {
            DoorName::Door => ActorFamily::Door(self.facing.expect("a door's facing")),
            DoorName::RidleyDoor => ActorFamily::RidleyDoor,
            DoorName::ShaftDoor => ActorFamily::ShaftDoor,
            DoorName::GetawayWall => ActorFamily::GetawayWall(self.side.expect("a wall's side")),
            DoorName::Overlay => ActorFamily::ShaftOverlay,
        }
    }

    fn entry(&self) -> ActorFamily {
        match (self.door, self.vent) {
            (Some(door), _) => self.door_entry(door),
            (None, Some(vent)) => ActorFamily::Vent(vent_mount(vent)),
            (None, None) => {
                assert_eq!(
                    self.ridley,
                    Some(RidleyEntry::Ridley),
                    "an entry names its kind"
                );
                ActorFamily::Ridley
            }
        }
    }
}

const fn vent_mount(vent: VentName) -> VentMount {
    match vent {
        VentName::Down => VentMount::Facing(VentFacing::Down),
        VentName::Left => VentMount::Facing(VentFacing::Left),
        VentName::Right => VentMount::Facing(VentFacing::Right),
        VentName::Up => VentMount::Facing(VentFacing::Up),
        VentName::ShaftLeft => VentMount::ShaftLeft,
        VentName::ShaftRight => VentMount::ShaftRight,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PlacedRow {
    actor: String,
    facing: Option<String>,
    phase: String,
    wait: Option<u16>,
    mounted: Option<VentPlacement>,
    upload: Option<SpriteUpload>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum ColoursName {
    Calm,
    Escape,
    RoomContent,
    Black,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplyRow {
    over: OwnerName,
    colours: ColoursName,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerName {
    Doors,
    HisDoor,
    Baby,
    Ridley,
    RidleySpecies,
    Flyby,
    WallTiles,
}

impl OwnerName {
    pub(crate) const fn owner(self) -> ColourOwner {
        ColourOwner::Actor(match self {
            Self::Doors => PALETTE_OWNERS.doors,
            Self::HisDoor => PALETTE_OWNERS.his_door,
            Self::Baby => PALETTE_OWNERS.baby,
            Self::Ridley => PALETTE_OWNERS.ridley,
            Self::RidleySpecies => PALETTE_OWNERS.ridley_species,
            Self::Flyby => PALETTE_OWNERS.flyby,
            Self::WallTiles => PALETTE_OWNERS.wall_tiles,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    placed: Vec<PlacedRow>,
    stage: Option<StageName>,
    draws: Option<u16>,
    reply: Option<Vec<ReplyRow>>,
    support: PopulationSupport,
    held: Vec<ActorName>,
}

fn colours_from(base: u16, length: u16) -> Vec<Colour> {
    (base..base.saturating_add(length))
        .map(|bits| Colour::new(bits).expect("a colour"))
        .collect()
}

fn seen_set(base: u16) -> SeenColours {
    let length = u16::try_from(SEEN_COLOURS).expect("a set's length");
    SeenColours(colours_from(base, length).try_into().expect("a whole set"))
}

fn door_set(set: ColourSet) -> SeenColours {
    match set {
        ColourSet::Calm => seen_set(CALM_BASE),
        ColourSet::Escape => seen_set(ESCAPE_BASE),
    }
}

pub(crate) fn colour_sets() -> PopulationColourSets {
    PopulationColourSets {
        doors: enum_map::EnumMap::from_fn(door_set),
        ridley_room: RidleyRoomColours {
            baby: seen_set(BABY_BASE),
            his_door: seen_set(DOOR_BASE),
        },
        owners: PALETTE_OWNERS,
    }
}

fn name_of(debug: &str) -> String {
    debug
        .split([' ', '(', '{'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn placed_row(actor: &StationActor, placement: &PopulationPlacement) -> PlacedRow {
    match actor {
        StationActor::Room(RoomActor::Door(door)) => door_row(door),
        &StationActor::Room(RoomActor::Vent(vent)) => vent_row(vent, VentPlacement::Floor),
        StationActor::Room(RoomActor::MountedVent(mounted)) => {
            vent_row(mounted.vent, VentPlacement::Shaft)
        }
        StationActor::Head(head) => head_row(head, placement),
    }
}

fn door_row(door: &actors::door::CeresDoor) -> PlacedRow {
    let program = crate::door_fixture::reference();
    let show = door.presentation(&program).unwrap();
    let wait = if show.phase == actors::door::phase::Phase::Placed {
        Some(door.cursor.hold.get())
    } else {
        None
    };
    PlacedRow {
        actor: format!("{:?}", door.kind()),
        facing: Some(format!("{:?}", door.facing())),
        phase: name_of(&format!("{:?}", show.phase)),
        wait,
        mounted: None,
        upload: None,
    }
}

fn head_row(head: &HeadActor, placement: &PopulationPlacement) -> PlacedRow {
    match head {
        HeadActor::Overlay(overlay) => overlay_row(overlay, placement),
        HeadActor::Ridley(ridley) => {
            assert_eq!(
                &placement
                    .ridley
                    .as_ref()
                    .expect("Ridley placement evidence")
                    .ridley,
                ridley
            );
            PlacedRow {
                actor: "Ridley".to_owned(),
                facing: None,
                phase: name_of(&format!("{:?}", ridley.phase)),
                wait: None,
                mounted: None,
                upload: None,
            }
        }
        HeadActor::Lights | HeadActor::Warning { .. } => PlacedRow {
            actor: name_of(&format!("{head:?}")),
            facing: None,
            phase: String::new(),
            wait: None,
            mounted: None,
            upload: None,
        },
    }
}

fn overlay_row(
    overlay: &actors::shaft::overlay::ShaftOverlay,
    placement: &PopulationPlacement,
) -> PlacedRow {
    let shaft = placement
        .shaft_placement
        .expect("shaft placement gives upload evidence");
    let actors::shaft::overlay::OverlaySpriteUpload::Queued = shaft.upload;
    assert_eq!(&shaft.overlay, overlay);
    PlacedRow {
        actor: "Overlay".to_owned(),
        facing: None,
        phase: name_of(&format!("{:?}", overlay.phase)),
        wait: None,
        mounted: None,
        upload: Some(SpriteUpload::Upload),
    }
}

fn vent_row(vent: actors::vent::Vent, mounted: VentPlacement) -> PlacedRow {
    use actors::vent::VentPhase;
    let wait = match vent.phase {
        VentPhase::Placed(wait) => Some(u16::from(wait.get())),
        VentPhase::AwaitingFirstPuff(_) | VentPhase::Playing(_) => None,
    };
    PlacedRow {
        actor: "Vent".to_owned(),
        facing: Some(format!("{:?}", vent.facing)),
        phase: name_of(&format!("{:?}", vent.phase)),
        wait,
        mounted: Some(mounted),
        upload: None,
    }
}

fn expected_run(row: &ReplyRow, sets: &PopulationColourSets) -> ColourRun<ColourOwner> {
    let colours = match (row.colours, row.over) {
        (ColoursName::Calm, _) => sets.doors[ColourSet::Calm],
        (ColoursName::Escape, _) => sets.doors[ColourSet::Escape],
        (ColoursName::RoomContent, OwnerName::Baby) => sets.ridley_room.baby,
        (ColoursName::RoomContent, owner) => {
            assert_eq!(owner, OwnerName::HisDoor, "no room content for {owner:?}");
            sets.ridley_room.his_door
        }
        (ColoursName::Black, _) => SeenColours::BLACK,
    };
    let SeenColours(seen) = colours;
    ColourRun {
        over: row.over.owner(),
        colours: seen.to_vec(),
    }
}

struct ObservedPlacement {
    support: PopulationSupport,
    placed: Vec<PlacedRow>,
    stage: Stage,
    draws: u16,
    held: Vec<ActorName>,
    colours: Vec<ColourRun<ColourOwner>>,
}

impl ObservedPlacement {
    const fn unsupported(stage: Stage) -> Self {
        Self {
            support: PopulationSupport::Unsupported,
            placed: Vec::new(),
            stage,
            draws: 0,
            held: Vec::new(),
            colours: Vec::new(),
        }
    }

    fn supported(placement: &PopulationPlacement, reply: PopulationReply) -> Self {
        Self {
            support: PopulationSupport::Supported,
            placed: placement
                .actors
                .occupied()
                .map(|occupied| placed_row(occupied.occupant, placement))
                .collect(),
            stage: placement.station.stage,
            draws: reply.draws,
            held: actor_names(&placement.actors),
            colours: reply.colours,
        }
    }
}

#[derive(Deserialize, Copy, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgressKey {
    pub area: types::Area,
    pub boss: types::BossKind,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placement {
    stage: StageName,
    ridley_outcome: Option<RidleyOutcome>,
    progress: Option<Vec<ProgressKey>>,
    random: u16,
    population: Vec<EntryRow>,
    after: After,
}
fn marked(keys: &[ProgressKey]) -> enum_map::EnumMap<types::Area, types::Set<types::BossKind>> {
    enum_map::EnumMap::from_fn(|a| {
        types::Set::from_fn(|b| keys.contains(&ProgressKey { area: a, boss: b }))
    })
}
#[derive(Deserialize)]
#[serde(from = "PopulationRow")]
pub(crate) struct PopulationVector {
    pub id: String,
    pub entries: Vec<String>,
    placement: Placement,
}
impl From<PopulationRow> for PopulationVector {
    fn from(row: PopulationRow) -> Self {
        Self {
            id: row.id,
            entries: row.entries,
            placement: Placement {
                stage: row.stage,
                ridley_outcome: row.ridley_outcome,
                progress: row.progress,
                random: row.random,
                population: row.population,
                after: row.after,
            },
        }
    }
}
impl PopulationVector {
    pub(crate) fn check(&self) -> Vec<String> {
        assert_ne!(self.id.len(), 0);
        assert_ne!(self.entries.len(), 0);
        self.placement
            .check_rules(&self.id, actors::warning::WarningRules::REFERENCE)
    }
}
impl Placement {
    fn population(&self) -> Population {
        let place = Pair {
            x: Wrapping(PLACE),
            y: Wrapping(PLACE),
        };
        Population {
            entries: self
                .population
                .iter()
                .map(|row| PopulationEntry {
                    family: row.entry(),
                    place,
                })
                .collect(),
            random: RandomNumber(self.random),
        }
    }
    pub(crate) fn check_rules(
        &self,
        id: &str,
        rules: actors::warning::WarningRules,
    ) -> Vec<String> {
        let sets = colour_sets();
        let population = self.population();
        let Some(station) = (match (&self.progress, self.ridley_outcome) {
            (None, Some(ridley)) => Some(StationProgress {
                stage: self.stage.stage(),
                ridley,
            }),
            (Some(keys), None) => Some(rules.progress(self.stage.stage(), &marked(keys))),
            _ => None,
        }) else {
            return Vec::from([String::from("expected one progress source")]);
        };
        let placing = answer_population(
            &population,
            station,
            &sets,
            &crate::door_fixture::reference(),
        );
        let observed = match placing {
            Some(PopulationAnswer { placement, reply }) => {
                assert_eq!(placement.station.ridley, station.ridley);
                ObservedPlacement::supported(&placement, reply)
            }
            None => ObservedPlacement::unsupported(station.stage),
        };
        observed.check(id, &self.after, &sets)
    }
}

impl ObservedPlacement {
    fn check(self, id: &str, after: &After, sets: &PopulationColourSets) -> Vec<String> {
        let expected_stage = after
            .stage
            .map(|expected| format!("{:?}", expected.stage()));
        let expected_draws = after.draws.map(|expected| format!("{expected}"));
        let expected_reply = after.reply.as_deref().map(|rows| expected_runs(rows, sets));
        let found_stage = format!("{:?}", self.stage);
        let found_draws = format!("{}", self.draws);
        let found_reply = format!("{:?}", self.colours);
        [
            difference(
                id,
                "support",
                &format!("{:?}", after.support),
                &format!("{:?}", self.support),
            ),
            difference(
                id,
                "placed",
                &format!("{:?}", after.placed),
                &format!("{:?}", self.placed),
            ),
            expected_stage.and_then(|expected| difference(id, "stage", &expected, &found_stage)),
            expected_draws.and_then(|expected| difference(id, "draws", &expected, &found_draws)),
            difference(
                id,
                "held",
                &format!("{:?}", after.held),
                &format!("{:?}", self.held),
            ),
            expected_reply.and_then(|expected| difference(id, "reply", &expected, &found_reply)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

fn expected_runs(rows: &[ReplyRow], sets: &PopulationColourSets) -> String {
    let expected: Vec<ColourRun<ColourOwner>> =
        rows.iter().map(|row| expected_run(row, sets)).collect();
    format!("{expected:?}")
}

fn difference(id: &str, what: &str, expected: &str, found: &str) -> Option<String> {
    if expected == found {
        None
    } else {
        Some(format!("{id}: {what}: expected {expected}, found {found}"))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RidleyEntry {
    Absent,
    Ridley,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum VentPlacement {
    Floor,
    Shaft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum SpriteUpload {
    Unchanged,
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PopulationSupport {
    Supported,
    Unsupported,
}
