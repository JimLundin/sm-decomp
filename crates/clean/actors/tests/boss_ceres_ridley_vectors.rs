#![cfg(test)]

mod door_fixture;
mod door_vectors;
mod pad_fixture;
mod ridley_fixture;
#[cfg(test)]
mod support;
mod vent_fixture;

use crate::door_vectors::{DoorProgramVector, MovementContactRow, PowerContactRow};
use crate::support::elevator_pad_program::ElevatorPadProgramVector;
use crate::support::fade::FadeStepsVector;
use crate::support::figure_vectors::{
    FigureColourVector, FigureVector, MultipartVector, PuffRow, puff_figures,
};
use crate::support::picture::PictureVector;
use crate::support::population::PopulationVector;
use crate::support::ridley_baby_program::{BabyProgramVector, BabyRoutineName};
use crate::support::ridley_picture_program::{PictureProgramVector, RidleyPhaseName};
use crate::support::shaft::{
    MountedVentVector, OverlayVector, ProjectionVector, ReachVector, RotationVector,
};
use crate::support::shaft_overlay_program::OverlayProgramVector;
use crate::support::source::Source;
use crate::support::station_effect_turn::StationEffectVector;
use crate::support::steam_program::SteamProgramVector;
use crate::support::warning::program::ProgramVector;
use crate::support::warning::{
    self as warning_vectors, EnglishCellRow, ScheduleVector, WarningEffectsRow, WarningLanguage,
    WarningReference, WarningRow,
};
use core::num;
use core::num::Wrapping;

use sound::{CueId, EffectOffer, MusicChange, MusicRequest, MusicTrack, SoundGroup};

const RIDLEY_PLACED_MUSIC: MusicRequest = MusicRequest::stop();
const BODY_FADES_IN_MUSIC: MusicRequest =
    MusicRequest::usual(MusicChange::Track(MusicTrack::STATION_THEME));

use actors::bosses::Boss;
use actors::bosses::ridley::RidleySetup;
use actors::bosses::ridley::baby::{Baby, BabyColours, BabyLook, BabyProgram};
use actors::bosses::ridley::colours::RidleyColours;
use actors::bosses::ridley::fight::RibLook;
use actors::bosses::ridley::fight::WingBeat;
use actors::bosses::ridley::fight::picture::{
    BabyPicture, FightColours, FightFacing, FightFlash, FightParts, FightPictureInputs, FlashHalf,
    RoomLayerOrder, TailIntent, TailPicture,
};
use actors::bosses::ridley::fight::ribs::{FightRibs, RibBeat, RibWait};
use actors::bosses::ridley::fight::wings::{FightWings, WingCount};
use actors::bosses::ridley::flight::Speed;
use actors::bosses::ridley::flight::{Bound, Fight, HoverRuns};
use actors::bosses::ridley::flyby::QuakeRequest;
use actors::bosses::ridley::flyby::{
    FlybyBabyLook, FlybyColourUpdate, FlybyContent, FlybyFrame, FlybyPath, FlybyZoom, GetawayView,
};
use actors::bosses::ridley::getaway::GetawayContent;
use actors::bosses::ridley::getaway::progress::{
    FlybyBabyBeat, FlybyBeats, FlybyProgress, FlybyTurn, FlybyWingBeat, GetawayState, OutOfTheWay,
};
use actors::bosses::ridley::outcome::{CeresDefeat, RidleyOutcome};
use actors::bosses::ridley::phase::{Attack, CoastRuns, FlightPhase, RidleyPassage, RidleyPhase};
use actors::bosses::ridley::picture_program::{PictureProgramKind, RidleyPicture};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::tail::TailCurl;
use actors::bosses::ridley::tail::flight::{
    FlightTail, LagCount, SwingLag, SwingPace, SwingWay, SwishRuns, TAIL_SEGMENTS, TailAngle,
    TailLength, TailMark, TailSegment, TailStretch, TailSwing,
};
use actors::bosses::ridley::wait::{RidleyWait, WakeWait};
use actors::bosses::ridley::waking::{
    BodyColours, EyeColours, FadeSets, ReadyWait, RidleyContent, RoarWait,
};
use actors::bosses::ridley::{CeresRidley, RidleyRun, RidleySolidity, RidleyVisibility};
use actors::door::figure::Figure;
use actors::door::phase::{Phase, Quarter};
use actors::door::{CeresDoor, DoorKind, DoorVariant, RidleyDraw, Solidity, Visibility};
use actors::passage_fade::FadeSteps;
use actors::population::contact::Her;
use actors::population::inputs::GameFrames;
use actors::population::inputs::Inputs;
use actors::population::roster::{
    ActorAction, ActorTurn, ActorsFrame, FlybyRequests, FrameHit, FrameStart, HeadActor,
    HerPresence, PlacedWalls, RoomActor, ShakeUnderWay, ShownColours, StationActor, StationActors,
    StationProgress,
};
use actors::population::rules::Rules;
use actors::population::stage::{
    ColourSet, DoorColours, DoorOwner, Shake, ShakeLayers, ShakeMotion, ShakeStart, Stage,
};
use actors::shaft::lights::{BeaconStep, Lights, LightsInputs};
use actors::shaft::look::AlternatingLook;
use actors::shaft::overlay::{OverlayTurn, place_shaft_overlay};
use actors::shaft::pad::wait::PadWait;
use actors::shaft::pad::{
    Cover, Pad, PadAndCover, PadAndCoverFigures, PadAndCoverStep, PadFigure, PadProgram,
};
use actors::slots::Slot;
use actors::vent::VentTurn;
use actors::vent::program::{VentPicture, VentPrograms};
use actors::vent::puff::{PuffFigure, VentFacing};
use actors::vent::{FirstPuffWait, Vent, VentContent, VentPhase, run_vents};
use actors::warning::WarningTurnMode;
use actors::warning::state::{WarningGlow, WarningState};
use enum_map::{Enum, enum_map};
use render::{Colour, SeenColours};
use serde::Deserialize;
use types::program::Frames;
use types::quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize};
use types::{Hit, Hitbox, Pair, Parts, Picture, PushFrames, Px, Side};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
    door_program: Vec<DoorProgramVector>,
    shaft_overlay: Vec<OverlayVector>,
    shaft_overlay_program: vector_file::NonEmpty<OverlayProgramVector>,
    shaft_rotation: Vec<RotationVector>,
    shaft_reach: Vec<ReachVector>,
    shaft_vent_projection: Vec<ProjectionVector>,
    mounted_vent_turn: Vec<MountedVentVector>,
    fight_picture: Vec<FightPictureVector>,
    fight_ribs: Vec<FightRibsVector>,
    station: Vec<StationVector>,
    station_effect_turn: Vec<StationEffectVector>,
    station_rooms: Vec<RoomsVector>,
    ridley_picture: Vec<PictureVector>,
    ridley_picture_program: vector_file::NonEmpty<PictureProgramVector>,
    ridley_baby_program: vector_file::NonEmpty<BabyProgramVector>,
    figure_contact: Vec<FigureVector>,
    multipart_picture: Vec<MultipartVector>,
    figure_colour: Vec<FigureColourVector>,
    fade_steps: Vec<FadeStepsVector>,
    warning_schedule: Vec<ScheduleVector>,
    warning_reference: WarningReference,
    warning_program: Vec<ProgramVector>,
    population: Vec<PopulationVector>,
    steam_program: Vec<SteamProgramVector>,
    elevator_pad_program: Vec<ElevatorPadProgramVector>,
}

impl VectorFile {
    fn check_tilting_room(&self) {
        assert_eq!(self.shaft_overlay.len(), 10);
        assert_eq!(self.shaft_overlay_program.len(), 7);
        assert_eq!(self.shaft_rotation.len(), 6);
        assert_eq!(self.shaft_reach.len(), 10);
        assert_eq!(self.shaft_vent_projection.len(), 3);
        assert_eq!(self.mounted_vent_turn.len(), 6);
        let _ = vector_file::for_each_case(&self.shaft_overlay, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.shaft_overlay_program, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.shaft_rotation, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.shaft_reach, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.shaft_vent_projection, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.mounted_vent_turn, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
    }

    fn labelled_entries(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.vector
            .iter()
            .map(|v| (v.id.as_str(), v.entries.as_slice()))
            .chain(
                self.shaft_overlay
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.shaft_overlay_program
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.shaft_rotation
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.shaft_reach
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.shaft_vent_projection
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.mounted_vent_turn
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.fight_picture
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.fight_ribs
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.station
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.station_rooms
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.ridley_picture
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.ridley_picture_program
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.ridley_baby_program
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.figure_contact
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.multipart_picture
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.figure_colour
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.fade_steps
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.warning_schedule
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.warning_program
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(self.later_labelled_entries())
    }

    fn later_labelled_entries(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.population
            .iter()
            .map(|v| (v.id.as_str(), v.entries.as_slice()))
            .chain(
                self.steam_program
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.elevator_pad_program
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
            .chain(
                self.station_effect_turn
                    .iter()
                    .map(|v| (v.id.as_str(), v.entries.as_slice())),
            )
    }

    fn later_cases(&self) -> impl Iterator<Item = Option<String>> {
        assert_eq!(self.figure_contact.len(), 3);
        let _ = vector_file::for_each_case(&self.figure_contact, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        assert_eq!(self.multipart_picture.len(), 2);
        let _ = vector_file::for_each_case(&self.multipart_picture, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        assert_eq!(self.figure_colour.len(), 1);
        let _ = vector_file::for_each_case(&self.figure_colour, |vector| {
            vector.source.check(|| vector.check());
        })
        .expect("the vector suite contains cases");
        assert_eq!(self.ridley_picture.len(), 41);
        assert_eq!(self.fade_steps.len(), 7);
        assert_eq!(self.warning_schedule.len(), 5);
        self.ridley_picture
            .iter()
            .map(|vector| vector.source.check(|| vector.check()))
            .chain(
                self.fade_steps
                    .iter()
                    .map(|vector| vector.source.check(|| vector.check())),
            )
            .chain(
                self.warning_schedule
                    .iter()
                    .map(|vector| vector.source.check(|| vector.check())),
            )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(default)]
    placing: PlacementVisit,
    source: Source,
    entries: Vec<String>,
    #[serde(default)]
    rules: RulesRow,
    random: Option<u16>,
    ridley_outcome: Option<RidleyOutcome>,
    door: Option<DoorRow>,
    before: Option<PhaseRow>,
    her: Option<HerField>,
    stage: Option<StageName>,
    shaking: Option<u16>,
    after: Option<After>,
    #[serde(default)]
    ridley_placing: PlacementVisit,
    ridley: Option<RidleyRow>,
    baby: Option<BabyRow>,
    passing: Option<RidleyPassage>,
    content: Option<ContentRow>,
    energy: Option<u16>,
    hits_taken: Option<u16>,
    ridley_after: Option<RidleyAfter>,
    flight_tail: Option<FlightTailRow>,
    flight_tail_after: Option<FlightTailRow>,
    getaway: Option<GetawayRow>,
    finished: Option<u16>,
    picture: Option<PictureRow>,
    length: Option<usize>,
    getaway_after: Option<GetawayRow>,
    effects: Option<GetawayEffectsRow>,
    warning: Option<WarningRow>,
    warning_after: Option<WarningRow>,
    warning_effects: Option<WarningEffectsRow>,
    ordinary: Option<WarningWork>,
    language: Option<WarningLanguage>,
    fade_steps: Option<u8>,
    passage: Option<WarningPassage>,
    art: Option<Vec<Vec<warning_vectors::Art>>>,
    text: Option<Vec<EnglishCellRow>>,
    arrival: Option<[u16; 2]>,
    pad: Option<PadRow>,
    cover: Option<[u16; 2]>,
    her_y: Option<u16>,
    her_fraction: Option<u16>,
    shaft_after: Option<ShaftAfter>,
    lights: Option<LightsRow>,
    lights_after: Option<LightsAfter>,
    #[serde(default)]
    steam_placing: PlacementVisit,
    vent: Option<VentPlaceRow>,
    vents: Option<Vec<VentRow>>,
    camera: Option<[u16; 2]>,
    vents_after: Option<Vec<VentAfter>>,
    puff_figures: Option<Vec<PuffRow>>,
    hit: Option<HitRow>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HerField {
    Door([Px; 2]),
    Hitter(HerRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HerRow {
    position: [u16; 2],
    body: [u16; 2],
    protection: u16,
}

impl Vector {
    const fn names_doors(&self) -> bool {
        self.door.is_some()
            || self.before.is_some()
            || matches!(self.her, Some(HerField::Door(_)))
            || self.stage.is_some()
            || self.shaking.is_some()
            || self.after.is_some()
    }

    const fn names_ridley(&self) -> bool {
        self.names_ridley_own() || matches!(self.her, Some(HerField::Hitter(_)))
    }

    const fn names_ridley_own(&self) -> bool {
        matches!(self.ridley_placing, PlacementVisit::Place)
            || self.ridley.is_some()
            || self.baby.is_some()
            || self.passing.is_some()
            || self.content.is_some()
            || self.energy.is_some()
            || self.hits_taken.is_some()
            || self.ridley_after.is_some()
            || self.flight_tail.is_some()
            || self.flight_tail_after.is_some()
    }

    const fn names_steam(&self) -> bool {
        matches!(self.steam_placing, PlacementVisit::Place)
            || self.vent.is_some()
            || self.vents.is_some()
            || self.camera.is_some()
            || self.vents_after.is_some()
            || self.puff_figures.is_some()
            || self.hit.is_some()
    }

    fn names_tail(&self) -> bool {
        let Some(after) = &self.ridley_after else {
            return false;
        };
        after.curl.is_some()
    }

    const fn names_flight(&self) -> bool {
        self.energy.is_some() || self.hits_taken.is_some()
    }

    fn fight(&self) -> Fight {
        assert_eq!(
            self.names_flight(),
            self.energy.is_some() && self.hits_taken.is_some(),
            "{}: the part-4c-1a vectors alone name her energy and his hits taken",
            self.id
        );
        Fight {
            her_energy: self.energy.unwrap_or(0),
            hits_taken: self.hits_taken.unwrap_or(0),
        }
    }

    fn door_her(&self) -> Option<&[Px; 2]> {
        match &self.her {
            Some(HerField::Door(her)) => Some(her),
            Some(HerField::Hitter(_)) | None => None,
        }
    }

    fn hitter_her(&self) -> Option<Her> {
        match &self.her {
            Some(HerField::Hitter(row)) => Some(Her {
                position: point(row.position),
                body: point(row.body),
                protection: row.protection,
            }),
            Some(HerField::Door(_)) | None => None,
        }
    }

    const fn names_shared(&self) -> bool {
        self.random.is_some() || self.ridley_outcome.is_some()
    }

    fn random(&self) -> u16 {
        self.random.unwrap_or_default()
    }

    const fn names_pad(&self) -> bool {
        !matches!(
            (
                &self.arrival,
                &self.pad,
                &self.cover,
                &self.her_y,
                &self.her_fraction,
                &self.shaft_after
            ),
            (None, None, None, None, None, None)
        )
    }

    const fn names_lights(&self) -> bool {
        self.lights.is_some() || self.lights_after.is_some()
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct PadRow {
    wait: u16,
    position: [u16; 2],
    look: Option<AlternatingLook>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ShaftAfter {
    her_y: u16,
    #[serde(default)]
    her_fraction: u16,
    held: PadHold,
    pad: Option<PadRow>,
    cover: Option<[u16; 2]>,
    drawn: Option<DrawnRow>,
}

#[derive(Default, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DrawnRow {
    pad: Option<PadFigureRow>,
    cover: Option<[u16; 2]>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PadFigureRow {
    look: AlternatingLook,
    position: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LightsRow {
    count: u16,
    fade_steps: Option<u8>,
    stage: Option<StageName>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct LightsAfter {
    step: Option<u16>,
    platform: Option<TurnName>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum TurnName {
    First,
    Second,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    reach: Option<u16>,
    poll: Option<u16>,
    hold: Option<u16>,
    strong_below: Option<u16>,
    small: Option<SizeRow>,
    strong: Option<SizeRow>,
    wait: Option<u16>,
    floor: Option<u16>,
    rhythm: Option<u16>,
    slam: Option<u16>,
    wake: Option<u16>,
    pace: Option<u8>,
    tail_reach: Option<u8>,
    steam_rest: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorRow {
    kind: DoorKind,
    facing: SideName,
    position: [Px; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhaseRow {
    phase: PhaseName,
    step: Option<u8>,
    wait: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct After {
    phase: PhaseName,
    step: Option<u8>,
    wait: u16,
    figure: Option<Figure>,
    visibility: Visibility,
    solidity: Solidity,
    #[serde(default)]
    sound: DoorAudio,
    shake: Option<ShakeRow>,
    movement_contact: Option<MovementContactRow>,
    power_contact: Option<PowerContactRow>,
    colours: Option<ColoursName>,
    over: Option<DoorOwner>,
    #[serde(default = "separate_door_draw")]
    ridley_draw: RidleyDraw,
}

const fn separate_door_draw() -> RidleyDraw {
    RidleyDraw::Separate
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct SizeRow {
    pixels: u16,
    frames: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct ShakeRow {
    pixels: u16,
    frames: u16,
    #[serde(default)]
    layers: LayersName,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy, Default)]
enum LayersName {
    Back,
    #[default]
    Whole,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum SideName {
    Left,
    Right,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum PhaseName {
    Closed,
    Closing,
    Lingering,
    Locked,
    Open,
    Opening,
    Placed,
    Slammed,
    Slamming,
    Standing,
    Starting,
    Unseen,
    Wall,
}

#[derive(Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
enum StageName {
    #[default]
    Calm,
    Escape,
    Getaway,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum ColoursName {
    Calm,
    Escape,
}

fn vector_file() -> VectorFile {
    vector_file::load("boss-ceres-ridley").expect("the vector file must read")
}

fn vectors() -> Vec<Vector> {
    vector_file().vector
}

const fn position([x, y]: [Px; 2]) -> Pair<Px> {
    Pair { x, y }
}

fn wait(frames: u16) -> Frames {
    Frames::new(frames).expect("a wait is at least 1 frame")
}

const fn side(name: SideName) -> Side {
    match name {
        SideName::Left => Side::Left,
        SideName::Right => Side::Right,
    }
}

const fn side_name(side: Side) -> SideName {
    match side {
        Side::Left => SideName::Left,
        Side::Right => SideName::Right,
    }
}

const fn stage(name: StageName) -> Stage {
    match name {
        StageName::Calm => Stage::Calm,
        StageName::Escape => Stage::Escape,
        StageName::Getaway => Stage::Getaway,
    }
}

const QUARTERS: [Quarter; 4] = [
    Quarter::First,
    Quarter::Second,
    Quarter::Third,
    Quarter::Fourth,
];

fn quarter(n: Option<u8>) -> Quarter {
    let number = n.expect("an opening or a closing names its step");
    let Some(quarter) = QUARTERS
        .into_iter()
        .find(|&quarter| step(quarter) == number)
    else {
        panic!("step {number} is not 1 to 4");
    };
    quarter
}

const fn step(quarter: Quarter) -> u8 {
    match quarter {
        Quarter::First => 1,
        Quarter::Second => 2,
        Quarter::Third => 3,
        Quarter::Fourth => 4,
    }
}

fn phase(name: PhaseName, sequence: Option<u8>) -> Phase {
    assert_eq!(
        matches!(
            name,
            PhaseName::Closing | PhaseName::Opening | PhaseName::Slamming
        ),
        sequence.is_some(),
        "a step belongs to Closing, Opening and Slamming only"
    );
    match name {
        PhaseName::Closed => Phase::Closed,
        PhaseName::Closing => Phase::Closing(quarter(sequence)),
        PhaseName::Lingering => Phase::Lingering,
        PhaseName::Locked => Phase::Locked,
        PhaseName::Open => Phase::Open,
        PhaseName::Opening => Phase::Opening(quarter(sequence)),
        PhaseName::Placed => Phase::Placed,
        PhaseName::Slammed => Phase::Slammed,
        PhaseName::Slamming => Phase::Slamming(quarter(sequence)),
        PhaseName::Standing => Phase::Standing,
        PhaseName::Starting => Phase::Starting,
        PhaseName::Unseen => Phase::Unseen,
        PhaseName::Wall => Phase::Wall,
    }
}

fn phase_row(phase: Phase) -> (PhaseName, Option<u8>) {
    match phase {
        Phase::Closed => (PhaseName::Closed, None),
        Phase::Closing(quarter) => (PhaseName::Closing, Some(step(quarter))),
        Phase::Lingering => (PhaseName::Lingering, None),
        Phase::Locked => (PhaseName::Locked, None),
        Phase::Open => (PhaseName::Open, None),
        Phase::Opening(quarter) => (PhaseName::Opening, Some(step(quarter))),
        Phase::Placed => (PhaseName::Placed, None),
        Phase::Slammed => (PhaseName::Slammed, None),
        Phase::Slamming(quarter) => (PhaseName::Slamming, Some(step(quarter))),
        Phase::Standing => (PhaseName::Standing, None),
        Phase::Starting => (PhaseName::Starting, None),
        Phase::Unseen => (PhaseName::Unseen, None),
        Phase::Wall => (PhaseName::Wall, None),
    }
}

const fn shake(row: SizeRow) -> Shake {
    Shake {
        strength: row.pixels,
        length: row.frames,
    }
}

const fn shake_row(start: ShakeStart) -> ShakeRow {
    ShakeRow {
        pixels: start.shake.strength,
        frames: start.shake.length,
        layers: match start.layers {
            ShakeLayers::Back => LayersName::Back,
            ShakeLayers::Whole => LayersName::Whole,
        },
    }
}

const fn colours_name(colours: ColourSet) -> ColoursName {
    match colours {
        ColourSet::Calm => ColoursName::Calm,
        ColourSet::Escape => ColoursName::Escape,
    }
}

fn rules(row: &RulesRow) -> Rules {
    let reference = Rules::default();
    let mut rules = Rules {
        reach: row.reach.unwrap_or(reference.reach),
        strong_below: row.strong_below.unwrap_or(reference.strong_below),
        tail_reach: row.tail_reach.unwrap_or(reference.tail_reach),
        ..reference
    };
    if let Some(frames) = row.poll {
        rules.poll = Some(wait(frames));
    }
    if let Some(frames) = row.hold {
        rules.hold = Some(wait(frames));
    }
    if let Some(start) = row.small {
        rules.small = shake(start);
    }
    if let Some(start) = row.strong {
        rules.strong = shake(start);
    }
    if let Some(frames) = row.wait {
        rules.pad_wait = pad_wait(frames);
    }
    if let Some(y) = row.floor {
        rules.floor = Wrapping(y);
    }
    if let Some(frames) = row.rhythm {
        rules.rhythm = num::NonZeroU16::new(frames).expect("a rhythm is at least 1 frame");
    }
    if let Some(frames) = row.slam {
        rules.slam = Some(wait(frames));
    }
    if let Some(frames) = row.wake {
        rules.wake = WakeWait::new(frames).expect("a wake is 1 to 32,768 frames");
    }
    if let Some(runs) = row.pace {
        rules.pace = num::NonZeroU8::new(runs).expect("a pace is 1 to 255 runs");
    }
    if let Some(runs) = row.steam_rest {
        rules.steam_rest = num::NonZeroU8::new(runs).expect("a rest is 1 to 255 runs");
    }
    rules
}

fn door_variant(kind: DoorKind, facing: SideName) -> DoorVariant {
    match (kind, facing) {
        (DoorKind::Door, direction) => DoorVariant::ordinary(side(direction)),
        (DoorKind::GetawayWall, direction) => DoorVariant::wall(side(direction)),
        (DoorKind::RidleyDoor, SideName::Right) => DoorVariant::RidleyDoor,
        (DoorKind::ShaftDoor, SideName::Left) => DoorVariant::ShaftDoor,
        _ => panic!("the shaft and Ridley doors have fixed facings"),
    }
}

fn door(row: &DoorRow, before: &PhaseRow) -> CeresDoor {
    door_vectors::restored(
        &door_fixture::reference(),
        door_variant(row.kind, row.facing),
        position(row.position),
        (phase(before.phase, before.step), wait(before.wait)),
    )
}

fn after(
    door: CeresDoor,
    sounds: &[EffectOffer],
    shake: Option<ShakeStart>,
    program: &actors::door::DoorProgram,
) -> After {
    let show = door
        .presentation(program)
        .expect("an admitted door presentation");
    let (phase, step) = phase_row(show.phase);
    if let [offer] = sounds {
        let result = support::effects::resolve(*offer, CueId::Door);
        assert_eq!(
            (result.queue, result.allowance.cues()),
            (SoundGroup::Contact, 6)
        );
    } else {
        assert!(sounds.is_empty(), "unexpected additional Door offers");
    }
    After {
        phase,
        step,
        wait: door.cursor.hold.get(),
        figure: door.figure(program),
        visibility: show.visibility,
        solidity: show.solidity,
        sound: if sounds.is_empty() {
            DoorAudio::Quiet
        } else {
            DoorAudio::Opening
        },
        shake: shake.map(shake_row),
        movement_contact: None,
        power_contact: None,
        colours: None,
        over: None,
        ridley_draw: show.ridley_draw(door.kind()),
    }
}

fn door_row(vector: &Vector) -> &DoorRow {
    vector
        .door
        .as_ref()
        .expect("a doors' vector names its door")
}

fn door_stage(vector: &Vector) -> Stage {
    stage(vector.stage.unwrap_or_default())
}

fn placed(vector: &Vector) -> After {
    assert!(vector.before.is_none() && vector.her.is_none() && !vector.names_shared());
    let row = door_row(vector);
    let program = &door_fixture::reference();
    let placement = CeresDoor::place(
        door_variant(row.kind, row.facing),
        position(row.position),
        door_stage(vector),
        program,
    );
    After {
        colours: Some(colours_name(placement.colours.colours)),
        over: Some(placement.colours.over),
        ..after(placement.door, &[], None, program)
    }
}

fn run(vector: &Vector) -> After {
    let before = vector.before.as_ref().expect("a run starts from a before");
    let her = vector.door_her().expect("a run reads where she was");
    let inputs = Inputs {
        her: position(*her),
        stage: door_stage(vector),
        random: vector.random(),
        shake_frames_left: vector.shaking.unwrap_or(0),
        ridley: vector.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated),
    };
    let program = &door_fixture::reference();
    let answer = door(door_row(vector), before)
        .run(&inputs, &rules(&vector.rules), program)
        .unwrap();
    after(answer.door, &answer.sounds, answer.shake, program)
}

fn check_door(vector: &Vector, expected: &After) -> Option<String> {
    assert!(
        !vector.names_pad()
            && !vector.names_lights()
            && !vector.names_ridley()
            && !vector.names_steam()
    );
    let (actual, wanted) = if matches!(vector.placing, PlacementVisit::Place) {
        let expected_after = After {
            over: Some(expected.over.unwrap_or(DoorOwner::Doors)),
            ..*expected
        };
        (placed(vector), expected_after)
    } else {
        (run(vector), *expected)
    };
    if actual == wanted {
        return None;
    }
    Some(format!(
        "{}: expected {wanted:?}, got {actual:?}",
        vector.id
    ))
}

const fn point([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

const fn point_row(point: Pair<Px>) -> [u16; 2] {
    [point.x.0, point.y.0]
}

fn pad_wait(frames: u16) -> PadWait {
    PadWait::new(frames).expect("a pad's wait is 0 to 32,768")
}

const fn look_turn_name(look: AlternatingLook) -> TurnName {
    match look {
        AlternatingLook::First => TurnName::First,
        AlternatingLook::Second => TurnName::Second,
    }
}

fn pad(row: PadRow, program: &PadProgram) -> Pad {
    Pad {
        wait: pad_wait(row.wait),
        position: point(row.position),
        cursor: program.legacy_cursor(row.look).unwrap(),
    }
}

fn pad_row(pad: Pad, program: &PadProgram) -> PadRow {
    PadRow {
        wait: pad.wait.frames(),
        position: point_row(pad.position),
        look: pad.figure(program).map(|figure| figure.look),
    }
}

const fn pad_figure_row(figure: PadFigure) -> PadFigureRow {
    PadFigureRow {
        look: figure.look,
        position: point_row(figure.position),
    }
}

fn drawn_row(figures: PadAndCoverFigures) -> DrawnRow {
    DrawnRow {
        pad: figures.pad.map(pad_figure_row),
        cover: figures.cover.map(point_row),
    }
}

fn pad_and_cover(vector: &Vector, program: &PadProgram) -> PadAndCover {
    PadAndCover {
        pad: vector.pad.map(|row| pad(row, program)),
        cover: vector.cover.map(|position| Cover {
            position: point(position),
        }),
    }
}

fn pad_step(vector: &Vector, program: &PadProgram) -> PadAndCoverStep {
    let rules = rules(&vector.rules);
    if matches!(vector.placing, PlacementVisit::Place) {
        assert!(vector.pad.is_none() && vector.cover.is_none() && vector.her_y.is_none());
        assert!(vector.her_fraction.is_none());
        let arrival = vector.arrival.expect("a placing names the arrival");
        PadAndCover::arrival(point(arrival), &rules)
    } else {
        assert!(vector.arrival.is_none());
        let her_y = vector.her_y.expect("a run reads her height");
        let her_height = types::fixed(Wrapping(her_y), vector.her_fraction.unwrap_or(0));
        pad_and_cover(vector, program).run(her_height, &rules, program)
    }
}

fn check_pad(vector: &Vector, expected: &ShaftAfter) -> Option<String> {
    assert!(
        !vector.names_doors()
            && !vector.names_lights()
            && !vector.names_ridley()
            && !vector.names_steam()
            && !vector.names_shared()
    );
    let program = pad_fixture::reference();
    let step = pad_step(vector, &program);
    let state = step.pad_and_cover;
    let actual = ShaftAfter {
        her_y: step.her_y.pixel().0,
        her_fraction: step.her_y.sub(),
        held: if state.holds_her() {
            PadHold::Holds
        } else {
            PadHold::Free
        },
        pad: state.pad.map(|pad| pad_row(pad, &program)),
        cover: state.cover.map(|cover| point_row(cover.position)),
        drawn: expected.drawn.as_ref().map(|_| drawn_row(step.figures)),
    };
    if actual == *expected {
        return None;
    }
    Some(format!(
        "{}: expected {expected:?}, got {actual:?}",
        vector.id
    ))
}

fn lights_inputs(row: &LightsRow) -> LightsInputs {
    LightsInputs {
        finished_frames: row.count,
        fade_steps_taken: FadeSteps::new(row.fade_steps.unwrap_or(0))
            .expect("a fade takes 0 to 14 steps"),
        stage: stage(row.stage.unwrap_or_default()),
    }
}

fn check_lights(vector: &Vector, expected: &LightsAfter) -> Option<String> {
    assert!(
        !vector.names_doors()
            && !vector.names_pad()
            && !vector.names_ridley()
            && !vector.names_steam()
            && !vector.names_shared()
            && vector.placing != PlacementVisit::Place
    );
    let row = vector
        .lights
        .as_ref()
        .expect("a lights vector names its lights");
    let lights = Lights::step(lights_inputs(row), &rules(&vector.rules));
    let actual = LightsAfter {
        step: lights.beacon.map(BeaconStep::place),
        platform: lights.platform.map(look_turn_name),
    };
    if actual == *expected {
        return None;
    }
    Some(format!(
        "{}: expected {expected:?}, got {actual:?}",
        vector.id
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RidleyRow {
    phase: RidleyPhaseName,
    wait: Option<u16>,
    steps: Option<u16>,
    sets: Option<u16>,
    runs: Option<u8>,
    figure: Option<u8>,
    figure_runs: Option<u8>,
    look: Option<RidleyLookName>,
    position: [u16; 2],
    curl: Option<u8>,
    takeoff_figure: Option<u8>,
    takeoff_runs: Option<u8>,
    fraction: Option<[u8; 2]>,
    speed: Option<[i16; 2]>,
    hover_runs: Option<u8>,
    coast_runs: Option<u8>,
}

impl RidleyRow {
    const fn cells(&self) -> PhaseCells {
        PhaseCells {
            wait: self.wait,
            steps: self.steps,
            sets: self.sets,
            runs: self.runs,
            figure: self.figure,
            figure_runs: self.figure_runs,
            coast_runs: self.coast_runs,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Default, Clone, Copy)]
struct PhaseCells {
    wait: Option<u16>,
    steps: Option<u16>,
    sets: Option<u16>,
    runs: Option<u8>,
    figure: Option<u8>,
    figure_runs: Option<u8>,
    coast_runs: Option<u8>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ContentRow {
    eye_steps: Vec<u16>,
    body_sets: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BabyRow {
    routine: BabyRoutineName,
    step: Option<usize>,
    runs: Option<u16>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct BabyAfter {
    routine: BabyRoutineName,
    step: Option<usize>,
    runs: Option<u16>,
    look: Option<BabyLook>,
    position: Option<[u16; 2]>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
struct RidleyAfter {
    present: Option<RidleyPresence>,
    phase: Option<RidleyPhaseName>,
    wait: Option<u16>,
    steps: Option<u16>,
    sets: Option<u16>,
    runs: Option<u8>,
    figure: Option<u8>,
    figure_runs: Option<u8>,
    look: Option<RidleyLookName>,
    position: Option<[u16; 2]>,
    baby: Option<BabyAfter>,
    visibility: Option<RidleyVisibility>,
    solidity: Option<RidleySolidity>,
    boss: Option<BossMark>,
    music_stops: Option<PlacementMusic>,
    shake_stops: Option<PlacementShake>,
    stage_calm: Option<PlacementStage>,
    room_colours: Option<PlacementColours>,
    cry: Option<BabyAudio>,
    colours: Option<RidleyColoursRow>,
    walls: Option<[SideName; 2]>,
    coast_runs: Option<u8>,
    tangible: Option<ContactBody>,
    moving: Option<Motion>,
    roaring: Option<Roaring>,
    music: Option<BodyFadeMusic>,
    roar: Option<RoarAudio>,
    eye_colours: Option<u16>,
    body_colours: Option<u16>,
    curl: Option<u8>,
    tail: Option<[u16; 2]>,
    hit: Option<HitRow>,
    takeoff_figure: Option<u8>,
    takeoff_runs: Option<u8>,
    fraction: Option<[u8; 2]>,
    speed: Option<[i16; 2]>,
    hover_runs: Option<u8>,
    held: Option<[u16; 2]>,
    whip: Option<TailAudio>,
    bound: Option<BoundName>,
    shake: Option<FlightShakeRow>,
}

impl RidleyAfter {
    fn with_run_observations(self, run: &RidleyRun, content: &RidleyContent) -> Self {
        let ridley = run.ridley;
        Self {
            tangible: Some(if ridley.phase.tangible() {
                ContactBody::Touchable
            } else {
                ContactBody::Untouchable
            }),
            moving: Some(if ridley.phase.moving() {
                Motion::Moving
            } else {
                Motion::Still
            }),
            roaring: Some(if ridley.roaring(content) {
                Roaring::Roaring
            } else {
                Roaring::Quiet
            }),
            music: Some(if run.music.as_ref() == Some(&BODY_FADES_IN_MUSIC) {
                BodyFadeMusic::Theme
            } else {
                BodyFadeMusic::Quiet
            }),
            roar: Some(
                if run.sounds.contains(&EffectOffer::usual(CueId::RidleyRoar)) {
                    RoarAudio::Roars
                } else {
                    RoarAudio::Quiet
                },
            ),
            ..self
        }
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum BoundName {
    Bottom,
    Left,
    Right,
    Top,
}

const fn bound_name(bound: Bound) -> BoundName {
    match bound {
        Bound::Bottom => BoundName::Bottom,
        Bound::Left => BoundName::Left,
        Bound::Right => BoundName::Right,
        Bound::Top => BoundName::Top,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct FlightShakeRow {
    pixels: u16,
    frames: u16,
}

fn flight_shake_row(start: ShakeStart) -> FlightShakeRow {
    assert_eq!(
        (start.layers, start.motion),
        (ShakeLayers::Back, ShakeMotion::Sideways),
        "his flight's shake moves the back layers sideways"
    );
    FlightShakeRow {
        pixels: start.shake.strength,
        frames: start.shake.length,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct HitRow {
    side: SideName,
    push: u8,
    worth: Option<u16>,
}

const fn hit_row(hit: Hit) -> HitRow {
    HitRow {
        side: side_name(hit.side),
        push: hit.push.get(),
        worth: None,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum RidleyLookName {
    Open,
    Rest,
    TakeOff1,
    TakeOff2,
    Wide,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum RidleyColoursRow {
    Baby(BabyColours),
    Backdrop([BackdropPalette; 3]),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum BackdropPalette {
    BackgroundBody,
    BackgroundWalls,
    SpriteWalls,
}

fn saved_figure(
    (program, number): (PictureProgramKind, u8),
    runs: Option<u8>,
    content: &RidleyContent,
) -> RidleyPicture {
    let progress = content
        .picture_program(program)
        .progress_at_figure(usize::from(number), runs.map(u16::from))
        .expect("a saved figure and run name an authored presentation");
    RidleyPicture { program, progress }
}

fn figure_cells(
    ridley: &CeresRidley,
    program: PictureProgramKind,
    content: &RidleyContent,
) -> (Option<u8>, Option<u8>) {
    let Some(picture) = ridley.picture.filter(|picture| picture.program == program) else {
        return (None, None);
    };
    let (figure, runs) = content
        .picture_program(program)
        .figure_runs(picture.progress)
        .unwrap();
    (
        Some(figure.try_into().unwrap()),
        runs.map(|count| count.try_into().unwrap()),
    )
}

fn runs_left(wait: Option<u16>) -> u8 {
    wait.and_then(|runs| u8::try_from(runs).ok())
        .expect("his wait is named, in runs, 0 to 255")
}

fn ridley_phase(row: &RidleyRow) -> RidleyPhase {
    let cells = row.cells();
    match row.phase {
        RidleyPhaseName::Awake => RidleyPhase::Awake,
        RidleyPhaseName::BodyFading => RidleyPhase::BodyFading {
            sets: cells.sets.expect("a body's fade names its sets"),
            runs: cells.runs.expect("a body's fade names its runs"),
        },
        RidleyPhaseName::EyeFading => RidleyPhase::EyeFading {
            steps: cells
                .steps
                .and_then(num::NonZeroU16::new)
                .expect("an eye's fade names its steps, 1 up"),
        },
        RidleyPhaseName::FakeRetreat => RidleyPhase::FakeRetreat,
        RidleyPhaseName::GetawayReady => RidleyPhase::GETAWAY_START,
        RidleyPhaseName::CoastingAbove => RidleyPhase::CoastingAbove(
            cells
                .coast_runs
                .and_then(CoastRuns::new)
                .expect("coast runs are 0 to 63"),
        ),
        RidleyPhaseName::Fireballs => RidleyPhase::Attacking(Attack::Fireballs),
        RidleyPhaseName::TakingOff => RidleyPhase::InFlight(FlightPhase::TakingOff),
        RidleyPhaseName::Holding => RidleyPhase::Holding,
        RidleyPhaseName::Hovering => RidleyPhase::InFlight(FlightPhase::Hovering),
        RidleyPhaseName::Lunge => RidleyPhase::Attacking(Attack::Lunge),
        RidleyPhaseName::ReadyToRoar => RidleyPhase::ReadyToRoar {
            wait: ReadyWait::new(runs_left(cells.wait)).expect("ready's wait is 0 to 4"),
        },
        RidleyPhaseName::Retreating => RidleyPhase::Retreating,
        RidleyPhaseName::Rising => RidleyPhase::InFlight(FlightPhase::Rising),
        RidleyPhaseName::Roaring => RidleyPhase::Roaring {
            wait: RoarWait::new(runs_left(cells.wait)).expect("the roar's wait is 0 to 252"),
        },
        RidleyPhaseName::Slowing => RidleyPhase::InFlight(FlightPhase::Slowing),
        RidleyPhaseName::Swoop => RidleyPhase::Attacking(Attack::Swoop),
        RidleyPhaseName::Waiting => RidleyPhase::Waiting {
            wait: cells
                .wait
                .and_then(RidleyWait::new)
                .expect("his wait is 0 to 32,767"),
        },
    }
}

fn ridley_phase_row(phase: RidleyPhase) -> (RidleyPhaseName, PhaseCells) {
    let none = PhaseCells::default();
    match phase {
        RidleyPhase::Awake => (RidleyPhaseName::Awake, none),
        RidleyPhase::BodyFading { sets, runs } => (
            RidleyPhaseName::BodyFading,
            PhaseCells {
                sets: Some(sets),
                runs: Some(runs),
                ..none
            },
        ),
        RidleyPhase::EyeFading { steps } => (
            RidleyPhaseName::EyeFading,
            PhaseCells {
                steps: Some(steps.get()),
                ..none
            },
        ),
        RidleyPhase::FakeRetreat => (RidleyPhaseName::FakeRetreat, none),
        RidleyPhase::Retreating => (RidleyPhaseName::Retreating, none),
        RidleyPhase::Getaway(GetawayState::GetawayReady(_)) => {
            (RidleyPhaseName::GetawayReady, none)
        }
        RidleyPhase::Getaway(_) => panic!("the flyby has its own result row"),
        RidleyPhase::CoastingAbove(runs) => (
            RidleyPhaseName::CoastingAbove,
            PhaseCells {
                coast_runs: Some(runs.runs()),
                ..none
            },
        ),
        RidleyPhase::Attacking(Attack::Fireballs) => (RidleyPhaseName::Fireballs, none),
        RidleyPhase::Attacking(Attack::Lunge) => (RidleyPhaseName::Lunge, none),
        RidleyPhase::Attacking(Attack::Swoop) => (RidleyPhaseName::Swoop, none),
        RidleyPhase::InFlight(FlightPhase::TakingOff) => (RidleyPhaseName::TakingOff, none),
        RidleyPhase::InFlight(FlightPhase::Hovering) => (RidleyPhaseName::Hovering, none),
        RidleyPhase::InFlight(FlightPhase::Rising) => (RidleyPhaseName::Rising, none),
        RidleyPhase::InFlight(FlightPhase::Slowing) => (RidleyPhaseName::Slowing, none),
        RidleyPhase::Holding => (RidleyPhaseName::Holding, none),
        RidleyPhase::ReadyToRoar { wait } => (
            RidleyPhaseName::ReadyToRoar,
            PhaseCells {
                wait: Some(wait.runs().into()),
                ..none
            },
        ),
        RidleyPhase::Roaring { wait } => (
            RidleyPhaseName::Roaring,
            PhaseCells {
                wait: Some(wait.runs().into()),
                ..none
            },
        ),
        RidleyPhase::Waiting { wait } => (
            RidleyPhaseName::Waiting,
            PhaseCells {
                wait: Some(wait.runs()),
                ..none
            },
        ),
    }
}

const fn ridley_look(name: RidleyLookName) -> RidleyLook {
    match name {
        RidleyLookName::Open => RidleyLook::Open,
        RidleyLookName::Rest => RidleyLook::Rest,
        RidleyLookName::TakeOff1 => RidleyLook::TakeOff1,
        RidleyLookName::TakeOff2 => RidleyLook::TakeOff2,
        RidleyLookName::Wide => RidleyLook::Wide,
    }
}

const fn ridley_look_name(look: RidleyLook) -> RidleyLookName {
    match look {
        RidleyLook::Open => RidleyLookName::Open,
        RidleyLook::Rest => RidleyLookName::Rest,
        RidleyLook::TakeOff1 => RidleyLookName::TakeOff1,
        RidleyLook::TakeOff2 => RidleyLookName::TakeOff2,
        RidleyLook::Wide => RidleyLookName::Wide,
    }
}

const fn taken_off(phase: RidleyPhase) -> bool {
    matches!(
        phase,
        RidleyPhase::InFlight(_)
            | RidleyPhase::Attacking(_)
            | RidleyPhase::FakeRetreat
            | RidleyPhase::Retreating
            | RidleyPhase::CoastingAbove(_)
            | RidleyPhase::GETAWAY_START
    )
}

fn numbered_colour(number: u16) -> Colour {
    Colour::new(number).expect("a set's number is a colour")
}

fn ridley_content(row: &ContentRow) -> RidleyContent {
    let eye_steps = row
        .eye_steps
        .iter()
        .map(|&set| EyeColours(core::array::from_fn(|_| numbered_colour(set))))
        .collect();
    let body_sets = (1..=row.body_sets)
        .map(|set| BodyColours(core::array::from_fn(|_| numbered_colour(set))))
        .collect();
    RidleyContent {
        baby_program: ridley_fixture::baby_program(),
        pictures: ridley_fixture::pictures(),
        baby_sets: enum_map! { _ => SeenColours::BLACK },
        eye_steps: FadeSets::new(eye_steps).expect("the eye has at least one step"),
        body_sets: FadeSets::new(body_sets).expect("the body has at least one set"),
        flyby: flyby_content(1),
        getaway: GetawayContent {
            left_wall: point([12, 34]),
            right_wall: point([210, 56]),
            body_colours: core::array::from_fn(|i| {
                numbered_colour(10_u16.saturating_add(u16::try_from(i).unwrap()))
            }),
            wall_colours: core::array::from_fn(|i| {
                numbered_colour(100_u16.saturating_add(u16::try_from(i).unwrap()))
            }),
        },
    }
}

fn stand_in_content() -> ContentRow {
    ContentRow {
        eye_steps: Vec::from([0]),
        body_sets: 1,
    }
}

fn baby_after(baby: Baby, program: &BabyProgram) -> BabyAfter {
    let show = baby.showing(program);
    let (routine, step) = BabyRoutineName::from_figure(show.map(|shown| shown.figure));
    BabyAfter {
        routine,
        step,
        runs: baby.runs_shown(program),
        look: show.map(|shown| shown.look),
        position: baby.position.map(point_row),
    }
}

fn ridley_after(ridley: CeresRidley, content: &RidleyContent) -> RidleyAfter {
    let (phase, cells) = ridley_phase_row(ridley.phase);
    let (figure, figure_runs) = figure_cells(&ridley, PictureProgramKind::Roar, content);
    RidleyAfter {
        phase: Some(phase),
        wait: cells.wait,
        steps: cells.steps,
        sets: cells.sets,
        runs: cells.runs,
        figure,
        figure_runs,
        look: ridley
            .look(content)
            .filter(|_| !taken_off(ridley.phase))
            .map(ridley_look_name),
        position: Some(point_row(ridley.position)),
        baby: Some(baby_after(ridley.baby, &content.baby_program)),
        visibility: Some(CeresRidley::VISIBILITY),
        solidity: Some(CeresRidley::SOLIDITY),
        ..RidleyAfter::default()
    }
}

fn ridley_placed(vector: &Vector) -> RidleyAfter {
    assert!(
        vector.ridley.is_none()
            && vector.baby.is_none()
            && vector.passing.is_none()
            && vector.content.is_none()
    );
    assert!(
        vector.random.is_none(),
        "the placing reads no random number"
    );
    let Some(placing) =
        CeresRidley::place(vector.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated))
    else {
        return RidleyAfter {
            present: Some(RidleyPresence::Absent),
            boss: Some(BossMark::Unmarked),
            music_stops: Some(PlacementMusic::Unchanged),
            shake_stops: Some(PlacementShake::Continues),
            stage_calm: Some(PlacementStage::Unchanged),
            room_colours: Some(PlacementColours::Unchanged),
            ..RidleyAfter::default()
        };
    };
    RidleyAfter {
        present: Some(RidleyPresence::Present),
        boss: Some(if placing.boss == Boss::CeresRidley {
            BossMark::CeresRidley
        } else {
            BossMark::Unmarked
        }),
        music_stops: Some(if placing.music == RIDLEY_PLACED_MUSIC {
            PlacementMusic::Silence
        } else {
            PlacementMusic::Unchanged
        }),
        shake_stops: Some(PlacementShake::Stops),
        stage_calm: Some(if placing.stage == Stage::Calm {
            PlacementStage::Calm
        } else {
            PlacementStage::Unchanged
        }),
        room_colours: Some(PlacementColours::Applied),
        curl: if vector.names_tail() {
            Some(placing.ridley.curl.get())
        } else {
            None
        },
        ..ridley_after(placing.ridley, &ridley_content(&stand_in_content()))
    }
}

fn curl(vector: &Vector, row: &RidleyRow) -> TailCurl {
    assert_eq!(
        vector.names_tail() || vector.names_flight(),
        row.curl.is_some(),
        "{}: the part-4b and part-4c-1a vectors alone name the curl",
        vector.id
    );
    let Some(curl) = row.curl else {
        return TailCurl::PLACED;
    };
    TailCurl::new(curl).expect("a curl is 8 to 23")
}

fn baby(vector: &Vector, program: &BabyProgram) -> Baby {
    assert_eq!(
        vector.names_flight(),
        vector.baby.is_none(),
        "{}: every form but the part-4c-1a one names the baby",
        vector.id
    );
    let Some(row) = &vector.baby else {
        return Baby::NEW;
    };
    let Some(figure) = row.routine.figure(row.step) else {
        assert!(row.runs.is_none(), "a new baby has no elapsed runs");
        return Baby::NEW;
    };
    Baby::from_legacy(
        figure,
        row.runs.expect("a figure names its runs"),
        None,
        program,
    )
    .expect("runs are 1 to the authored hold")
}

fn ridley(vector: &Vector, content: &RidleyContent) -> CeresRidley {
    let row = vector.ridley.as_ref().expect("a run starts from his state");
    let [fraction_x, fraction_y] = row.fraction.unwrap_or_default();
    let [speed_x, speed_y] = row.speed.unwrap_or_default();
    let phase = ridley_phase(row);
    let cells = row.cells();
    let picture = if matches!(phase, RidleyPhase::Roaring { .. }) {
        Some(saved_figure(
            (
                PictureProgramKind::Roar,
                cells.figure.expect("a roar names its figure"),
            ),
            cells.figure_runs,
            content,
        ))
    } else {
        row.takeoff_figure.map(|number| {
            saved_figure(
                (PictureProgramKind::Takeoff, number),
                row.takeoff_runs,
                content,
            )
        })
    };
    let observed_look = row.look.map(ridley_look);
    let ridley = CeresRidley {
        clock: actors::clock::ActorClock::PLACED,
        phase,
        look: observed_look.filter(|_| picture.is_none()),
        position: point(row.position),
        fraction: Pair {
            x: fraction_x,
            y: fraction_y,
        },
        speed: Pair {
            x: Wrapping(speed_x),
            y: Wrapping(speed_y),
        },
        picture,
        hover_runs: HoverRuns::new(row.hover_runs.unwrap_or(0))
            .expect("his hover's runs are 0 to 123"),
        baby: baby(vector, &content.baby_program),
        curl: curl(vector, row),
        flight_tail: vector.flight_tail.as_ref().map(FlightTailRow::shape),
        wings: FightWings::PLACED,
        ribs: FightRibs::PLACED,
    }
    .restore(content)
    .expect("an admitted Ridley checkpoint");
    assert_eq!(
        ridley.look(content),
        observed_look,
        "{}: starting look",
        vector.id
    );
    let (phase_name, mut phase_cells) = ridley_phase_row(ridley.phase);
    (phase_cells.figure, phase_cells.figure_runs) =
        figure_cells(&ridley, PictureProgramKind::Roar, content);
    assert_eq!(
        (phase_name, phase_cells),
        (row.phase, cells),
        "a phase names only what it carries"
    );
    ridley
}

fn flight_after(run: &RidleyRun, vector: &Vector, content: &RidleyContent) -> RidleyAfter {
    let ridley = run.ridley;
    let (phase, cells) = ridley_phase_row(ridley.phase);
    let tail_damage = match (vector.flight_tail_after.as_ref(), ridley.phase) {
        (
            Some(_),
            RidleyPhase::Retreating | RidleyPhase::CoastingAbove(_) | RidleyPhase::GETAWAY_START,
        ) => Some(actors::bosses::ridley::tail::TAIL_DAMAGE),
        _ => None,
    };
    if tail_damage.is_none()
        && matches!(
            ridley.phase,
            RidleyPhase::FakeRetreat | RidleyPhase::Retreating
        )
    {
        return RidleyAfter {
            phase: Some(phase),
            ..RidleyAfter::default()
        };
    }
    let (figure, figure_runs) = figure_cells(&ridley, PictureProgramKind::Roar, content);
    let (takeoff_figure, takeoff_runs) =
        figure_cells(&ridley, PictureProgramKind::Takeoff, content);
    RidleyAfter {
        phase: Some(phase),
        wait: cells.wait,
        figure,
        figure_runs,
        takeoff_figure,
        takeoff_runs,
        look: ridley.look(content).map(ridley_look_name),
        position: Some(point_row(ridley.position)),
        fraction: Some([ridley.fraction.x, ridley.fraction.y]),
        speed: Some([ridley.speed.x.0, ridley.speed.y.0]),
        hover_runs: Some(ridley.hover_runs.get()),
        curl: Some(ridley.curl.get()),
        held: ridley.baby.position.map(point_row),
        bound: run.bound.map(bound_name),
        shake: run.shake.map(flight_shake_row),
        whip: vector.flight_tail_after.as_ref().map(|_| {
            if run.sounds.contains(&EffectOffer::usual(CueId::TailSwish)) {
                TailAudio::Swish
            } else {
                TailAudio::Quiet
            }
        }),
        hit: run.hit.map(|hit| HitRow {
            worth: tail_damage,
            ..hit_row(hit)
        }),
        coast_runs: cells.coast_runs,
        walls: run.backdrop.map(|backdrop| {
            [
                side_name(backdrop.left_wall.door.facing()),
                side_name(backdrop.right_wall.door.facing()),
            ]
        }),
        colours: run.backdrop.map(|_| {
            RidleyColoursRow::Backdrop([
                BackdropPalette::BackgroundBody,
                BackdropPalette::BackgroundWalls,
                BackdropPalette::SpriteWalls,
            ])
        }),
        ..RidleyAfter::default()
    }
    .with_run_observations(run, content)
}

fn check_backdrop(
    backdrop: actors::bosses::ridley::getaway::GetawayBackdrop,
    content: &GetawayContent,
) {
    for (placement, position) in [
        (backdrop.left_wall, content.left_wall),
        (backdrop.right_wall, content.right_wall),
    ] {
        assert_eq!(placement.door.kind(), DoorKind::GetawayWall);
        assert_eq!(
            placement
                .door
                .presentation(&door_fixture::reference())
                .unwrap()
                .phase,
            Phase::Placed
        );
        assert_eq!(placement.door.cursor.hold, Frames::ONE);
        assert_eq!(placement.door.position, position);
        assert_eq!(placement.colours.over, DoorOwner::Doors);
        assert_eq!(placement.colours.colours, ColourSet::Calm);
    }
}

fn ridley_run(vector: &Vector) -> RidleyAfter {
    assert!(
        vector.ridley_outcome.is_none(),
        "a run reads nothing of his being beaten"
    );
    let stand_in = stand_in_content();
    let content = ridley_content(vector.content.as_ref().unwrap_or(&stand_in));
    let run = ridley(vector, &content).run(
        actors::bosses::ridley::RidleyFrame {
            random: vector.random(),
            her: vector.hitter_her().as_ref(),
            fight: vector.fight(),
            passage: vector.passing.unwrap_or(RidleyPassage::Clear),
            finished: GameFrames(0),
            picture: FightPictureInputs::LEFT_UNHURT,
        },
        RidleySetup {
            content: &content,
            rules: &rules(&vector.rules),
            door_program: &door_fixture::reference(),
        },
    );
    if vector.names_flight() {
        if let Some(expected) = &vector.flight_tail_after {
            check_tail_run(vector, &run, expected);
        }
        if let Some(backdrop) = run.backdrop {
            check_backdrop(backdrop, &content.getaway);
        }
        return flight_after(&run, vector, &content);
    }
    let part_3 = RidleyAfter {
        cry: Some(
            if run.baby_cry == Some(EffectOffer::usual(CueId::CeresBabyCry)) {
                BabyAudio::Cries
            } else {
                BabyAudio::Quiet
            },
        ),
        colours: run.colours.map(RidleyColoursRow::Baby),
        ..ridley_after(run.ridley, &content)
    };
    if vector.content.is_none() {
        return part_3;
    }
    let part_4a = RidleyAfter {
        eye_colours: run
            .eye_colours
            .map(|EyeColours([colour, ..])| colour.bits()),
        body_colours: run
            .body_colours
            .map(|BodyColours([colour, ..])| colour.bits()),
        ..part_3
    }
    .with_run_observations(&run, &content);
    if !vector.names_tail() {
        assert!(vector.hitter_her().is_none(), "the tail's her is part 4b's");
        return part_4a;
    }
    RidleyAfter {
        curl: Some(run.ridley.curl.get()),
        tail: run.ridley.drawing(&content).tail.map(point_row),
        hit: run.hit.map(hit_row),
        ..part_4a
    }
}

fn check_ridley(vector: &Vector, expected: &RidleyAfter) -> Option<String> {
    assert!(
        !vector.names_doors()
            && !vector.names_pad()
            && !vector.names_lights()
            && !vector.names_steam()
    );
    assert_ne!(
        vector.placing,
        PlacementVisit::Place,
        "Ridley's placing is ridley_placing"
    );
    let actual = if matches!(vector.ridley_placing, PlacementVisit::Place) {
        ridley_placed(vector)
    } else {
        ridley_run(vector)
    };
    if actual == *expected {
        return None;
    }
    Some(format!(
        "{}: expected {expected:?}, got {actual:?}",
        vector.id
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlightTailRow {
    pace: u8,
    mark: Option<u16>,
    swish: u8,
    segments: [TailSegmentRow; TAIL_SEGMENTS],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TailSegmentRow {
    angle: u16,
    way: WayRow,
    swing: TailSwing,
    lag: LagRow,
    length: u16,
    stretch: TailStretch,
    offset: [i16; 2],
    place: [u16; 2],
}

#[derive(Clone, Copy, Deserialize)]
enum WayRow {
    Ahead,
    Back,
}

#[derive(Clone, Copy, Deserialize)]
enum PassedRow {
    Passed,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum LagRow {
    Counting(u8),
    Passed(PassedRow),
}

fn swing_pace(pace: u8) -> SwingPace {
    match pace {
        1 => SwingPace::Slow,
        2 => SwingPace::Quick,
        8 => SwingPace::Whip,
        unknown => panic!("unknown swing pace {unknown}"),
    }
}

impl FlightTailRow {
    fn shape(&self) -> FlightTail {
        FlightTail {
            pace: swing_pace(self.pace),
            mark: self
                .mark
                .map(|mark| TailMark::new(TailAngle(mark)).expect("mark in aim arc")),
            swish: SwishRuns::new(self.swish).expect("swish runs 0 to 15"),
            segments: self.segments.each_ref().map(TailSegmentRow::segment),
        }
    }
}

impl TailSegmentRow {
    fn segment(&self) -> TailSegment {
        let [x, y] = self.offset;
        TailSegment {
            angle: TailAngle(self.angle),
            way: match self.way {
                WayRow::Ahead => SwingWay::Ahead,
                WayRow::Back => SwingWay::Back,
            },
            swing: self.swing,
            lag: match self.lag {
                LagRow::Counting(n) => SwingLag::Counting(LagCount::new(n).expect("lag 0 to 30")),
                LagRow::Passed(PassedRow::Passed) => SwingLag::Passed,
            },
            length: TailLength::new(self.length).expect("length at most 24 px"),
            stretch: self.stretch,
            offset: Pair { x, y },
            place: point(self.place),
        }
    }
}

fn check_tail_run(vector: &Vector, run: &RidleyRun, expected: &FlightTailRow) {
    let expected_shape = expected.shape();
    let actual = run.ridley.flight_tail.expect("flight carries its tail");
    assert_eq!(actual.pace, expected_shape.pace, "{} pace", vector.id);
    assert_eq!(actual.mark, expected_shape.mark, "{} mark", vector.id);
    assert_eq!(
        actual.swish, expected_shape.swish,
        "{} swish count",
        vector.id
    );
    for (index, (observed_item, expected_item)) in actual
        .segments
        .into_iter()
        .zip(expected_shape.segments)
        .enumerate()
    {
        assert_eq!(
            observed_item, expected_item,
            "{} segment {index}",
            vector.id
        );
    }
    assert_eq!(
        run.tail_places,
        Some(expected_shape.places()),
        "{} drawing places",
        vector.id
    );
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum VentFacingName {
    Down,
    Left,
    Right,
    Up,
}

const fn vent_facing(name: VentFacingName) -> VentFacing {
    match name {
        VentFacingName::Down => VentFacing::Down,
        VentFacingName::Left => VentFacing::Left,
        VentFacingName::Right => VentFacing::Right,
        VentFacingName::Up => VentFacing::Up,
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum VentPhaseName {
    #[serde(rename = "Waiting")]
    AwaitingFirstPuff,
    Placed,
    Puffing,
    Resting,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VentPlaceRow {
    facing: VentFacingName,
    position: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VentRow {
    facing: VentFacingName,
    position: [u16; 2],
    phase: VentPhaseName,
    wait: Option<u8>,
    figure: Option<u8>,
    runs: Option<u8>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct VentAfter {
    phase: VentPhaseName,
    wait: Option<u8>,
    figure: Option<u8>,
    runs: Option<u8>,
    shown: Visibility,
}

fn first_puff_wait(runs: Option<u8>) -> FirstPuffWait {
    runs.and_then(FirstPuffWait::new)
        .expect("a vent's first puff's wait is named, 1 to 32")
}

fn vent(row: &VentRow, programs: &VentPrograms) -> Vent {
    let facing = vent_facing(row.facing);
    let program = &programs[facing];
    let hold = || {
        row.runs
            .and_then(|runs| Frames::new(u16::from(runs)))
            .unwrap()
    };
    let phase = match row.phase {
        VentPhaseName::AwaitingFirstPuff => VentPhase::AwaitingFirstPuff(first_puff_wait(row.wait)),
        VentPhaseName::Placed => VentPhase::Placed(first_puff_wait(row.wait)),
        VentPhaseName::Puffing => VentPhase::Playing(
            program
                .puff_cursor(usize::from(row.figure.unwrap()), hold())
                .unwrap(),
        ),
        VentPhaseName::Resting => VentPhase::Playing(program.rest_cursor(hold()).unwrap()),
    };
    let vent = Vent {
        facing,
        position: point(row.position),
        phase,
    }
    .restore(programs)
    .unwrap();
    let observed = vent_after(vent, programs);
    assert_eq!(
        (
            observed.phase,
            observed.wait,
            observed.figure,
            observed.runs
        ),
        (row.phase, row.wait, row.figure, row.runs),
        "a vent's phase names only what it carries"
    );
    vent
}

fn vent_after(vent: Vent, programs: &VentPrograms) -> VentAfter {
    let (phase, wait, figure, runs) = match vent.phase {
        VentPhase::AwaitingFirstPuff(wait) => (
            VentPhaseName::AwaitingFirstPuff,
            Some(wait.runs()),
            None,
            None,
        ),
        VentPhase::Placed(wait) => (VentPhaseName::Placed, Some(wait.runs()), None, None),
        VentPhase::Playing(cursor) => match programs[vent.facing].picture(cursor).unwrap() {
            VentPicture::Puff { figure, hold, .. } => (
                VentPhaseName::Puffing,
                None,
                Some(figure.get()),
                Some(u8::try_from(hold.get()).unwrap()),
            ),
            VentPicture::Rest { hold } => (
                VentPhaseName::Resting,
                None,
                None,
                Some(u8::try_from(hold.get()).unwrap()),
            ),
        },
    };
    assert_eq!(
        vent.shown_puff_figure(programs).map(PuffFigure::get),
        figure
    );
    VentAfter {
        phase,
        wait,
        figure,
        runs,
        shown: if vent.shown(programs) {
            Visibility::Shown
        } else {
            Visibility::Hidden
        },
    }
}

fn steam_step(vector: &Vector, content: &VentContent) -> (Vec<Vent>, Option<Hit>) {
    if matches!(vector.steam_placing, PlacementVisit::Place) {
        assert!(
            vector.vents.is_none() && vector.camera.is_none() && vector.her.is_none(),
            "a placed vent's facing, position and wait come from its vent row and the value \
                 its wait is drawn from alone"
        );
        let row = vector.vent.as_ref().expect("a placing names its vent");
        let random = vector.random;
        let placed = Vent::place(
            vent_facing(row.facing),
            point(row.position),
            random.expect("a placed vent's wait, 1 + (r mod 32), needs the r it is drawn from"),
        );
        return (Vec::from([placed]), None);
    }
    assert!(
        vector.vent.is_none() && vector.random.is_none(),
        "a run's vents carry their own counts, so none is drawn from a random number"
    );
    let mut vents: Vec<Vent> = vector
        .vents
        .as_ref()
        .expect("a run names the room's vents")
        .iter()
        .map(|row| vent(row, &content.programs))
        .collect();
    let camera = point(vector.camera.expect("a run names the camera"));
    let hit = run_vents(
        &mut vents,
        camera,
        vector.hitter_her().as_ref(),
        (content, &rules(&vector.rules)),
    );
    (vents, hit)
}

fn check_steam(vector: &Vector, expected: &[VentAfter]) -> Option<String> {
    assert!(
        !vector.names_doors()
            && !vector.names_pad()
            && !vector.names_lights()
            && !vector.names_ridley_own()
            && vector.ridley_outcome.is_none()
            && vector.placing != PlacementVisit::Place
    );
    let content = VentContent {
        figures: puff_figures(vector.puff_figures.as_deref().unwrap_or_default()),
        ..vent_fixture::vent_content()
    };
    let (vents, hit) = steam_step(vector, &content);
    let actual: Vec<VentAfter> = vents
        .into_iter()
        .map(|vent| vent_after(vent, &content.programs))
        .collect();
    let actual_hit = hit.map(hit_row);
    if actual == expected && actual_hit == vector.hit {
        return None;
    }
    Some(format!(
        "{}: expected {expected:?} and hit {:?}, got {actual:?} and hit {actual_hit:?}",
        vector.id, vector.hit
    ))
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum GetawayPhaseRow {
    GetawayReady,
    FlyingPast,
    WarningReady,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct GetawayRow {
    phase: GetawayPhaseRow,
    shown: Option<usize>,
    position: Option<[i16; 2]>,
    turn: Option<u16>,
    baby: Option<usize>,
    wings: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PictureRow {
    shift: [i16; 2],
    zoom: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum PlaneRow {
    Flyby,
    Room,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum BabyLookRow {
    First,
    Middle,
    Third,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum GetawaySoundRow {
    Getaway,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum PushRow {
    OutOfTheWay,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct QuakeRow {
    reach: QuakeReach,
    direction: QuakeDirection,
    pixels: u8,
    frames: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct GetawayEffectsRow {
    stage: Option<StageName>,
    sound: Option<GetawaySoundRow>,
    push: Option<PushRow>,
    quake: Option<QuakeRow>,
    baby_look: Option<BabyLookRow>,
    wing_look: Option<FlybyWingBeat>,
    plane: PlaneRow,
    scroll: [i16; 2],
    origin: [i16; 2],
    matrix: [i32; 4],
    zoom: Option<u16>,
    shade: Option<u16>,
}

const BABY_BEATS: [FlybyBabyBeat; 4] = [
    FlybyBabyBeat::First,
    FlybyBabyBeat::ToThird,
    FlybyBabyBeat::Third,
    FlybyBabyBeat::ToFirst,
];

const fn frame(
    finished: u16,
    random: u16,
    her: Option<&actors::population::contact::Her>,
    fight: Fight,
) -> actors::bosses::ridley::RidleyFrame<'_> {
    actors::bosses::ridley::RidleyFrame {
        random,
        her,
        fight,
        passage: actors::bosses::ridley::phase::RidleyPassage::Clear,
        finished: GameFrames(finished),
        picture: FightPictureInputs::LEFT_UNHURT,
    }
}

fn signed_pair([x, y]: [i16; 2]) -> Pair<i16> {
    Pair { x, y }
}

fn flyby_state(row: &GetawayRow) -> GetawayState {
    match row.phase {
        GetawayPhaseRow::GetawayReady => GetawayState::GetawayReady(flyby_beats(row)),
        GetawayPhaseRow::FlyingPast => GetawayState::FlyingPast(FlybyProgress {
            shown: num::NonZeroUsize::new(row.shown.unwrap()).unwrap(),
            scroll: signed_pair(row.position.unwrap()),
            turn: FlybyTurn(row.turn.unwrap()),
            beats: flyby_beats(row),
        }),
        GetawayPhaseRow::WarningReady => GetawayState::WarningReady,
    }
}

fn flyby_beats(row: &GetawayRow) -> FlybyBeats {
    FlybyBeats {
        baby: BABY_BEATS[row.baby.unwrap()],
        wings: FlybyWingBeat::from_usize(row.wings.unwrap()),
    }
}

fn getaway_row(state: GetawayState) -> GetawayRow {
    let (phase, progress, beats) = match state {
        GetawayState::GetawayReady(beats) => (GetawayPhaseRow::GetawayReady, None, Some(beats)),
        GetawayState::FlyingPast(progress) => (
            GetawayPhaseRow::FlyingPast,
            Some(progress),
            Some(progress.beats),
        ),
        GetawayState::WarningReady => (GetawayPhaseRow::WarningReady, None, None),
    };
    GetawayRow {
        phase,
        shown: progress.map(|p| p.shown.get()),
        position: progress.map(|p| [p.scroll.x, p.scroll.y]),
        turn: progress.map(|p| p.turn.0),
        baby: beats.and_then(|b| BABY_BEATS.iter().position(|&beat| beat == b.baby)),
        wings: beats.map(|b| b.wings.into_usize()),
    }
}

fn flyby_content(length: usize) -> FlybyContent {
    assert!(length >= 1);
    let first = FlybyFrame {
        shift: signed_pair([0, 0]),
        zoom: FlybyZoom::new(256).unwrap(),
    };
    FlybyContent {
        path: FlybyPath {
            first,
            rest: Vec::from_iter(std::iter::repeat_n(first, length.saturating_sub(1))),
        },
        body_shades: core::array::from_fn(|shade| {
            [numbered_colour(u16::try_from(shade).unwrap()); 15]
        }),
        baby_looks: enum_map! {
            FlybyBabyLook::First => Picture::new(11).unwrap(),
            FlybyBabyLook::Middle => Picture::new(12).unwrap(),
            FlybyBabyLook::Third => Picture::new(13).unwrap(),
        },
        wing_looks: enum_map! {
            FlybyWingBeat::First => Picture::new(21).unwrap(),
            FlybyWingBeat::Second => Picture::new(22).unwrap(),
        },
    }
}

fn effects_row(
    effects: actors::bosses::ridley::flyby::GetawayEffects,
    content: &FlybyContent,
) -> GetawayEffectsRow {
    let transform = effects.view.transform();
    let mut row = GetawayEffectsRow {
        stage: effects.stage.map(|stage| match stage {
            Stage::Calm => StageName::Calm,
            Stage::Escape => StageName::Escape,
            Stage::Getaway => StageName::Getaway,
        }),
        sound: effects.sound.map(|offer| {
            let result = support::effects::resolve(offer, CueId::RidleyGetaway);
            assert_eq!(
                (result.queue, result.allowance.cues()),
                (SoundGroup::Ambient, 6)
            );
            GetawaySoundRow::Getaway
        }),
        push: effects.push.map(|OutOfTheWay| PushRow::OutOfTheWay),
        quake: effects.quake.map(
            |QuakeRequest {
                 kind:
                     QuakeKind {
                         reach,
                         direction,
                         size,
                     },
                 duration: QuakeDuration(frames),
             }| QuakeRow {
                reach,
                direction,
                pixels: size.pixels(),
                frames,
            },
        ),
        plane: PlaneRow::Room,
        scroll: [transform.scroll.x, transform.scroll.y],
        origin: [transform.pivot.x, transform.pivot.y],
        matrix: transform.matrix,
        zoom: None,
        shade: None,
        baby_look: None,
        wing_look: None,
    };
    if let GetawayView::Flyby {
        zoom,
        body_colours,
        baby_look,
        wing_look,
        ..
    } = effects.view
    {
        row.plane = PlaneRow::Flyby;
        row.zoom = Some(zoom.units());
        row.shade = Some(
            u16::try_from(
                content
                    .body_shades
                    .iter()
                    .position(|colours| *colours == body_colours)
                    .unwrap(),
            )
            .unwrap(),
        );
        row.baby_look = baby_look.map(|art| {
            let (look, _) = content
                .baby_looks
                .iter()
                .find(|(_, picture)| **picture == art)
                .unwrap();
            match look {
                FlybyBabyLook::First => BabyLookRow::First,
                FlybyBabyLook::Middle => BabyLookRow::Middle,
                FlybyBabyLook::Third => BabyLookRow::Third,
            }
        });
        row.wing_look = wing_look.map(|art| {
            content
                .wing_looks
                .iter()
                .find(|(_, picture)| **picture == art)
                .unwrap()
                .0
        });
    }
    row
}

fn check_getaway(vector: &Vector, expected: &GetawayRow) -> Option<String> {
    let input = vector.getaway.as_ref().unwrap();
    let state = flyby_state(input);
    assert_eq!(&getaway_row(state), input, "{}: flyby input", vector.id);
    let saved = toml::to_string(&state).unwrap();
    let restored = toml::from_str::<GetawayState>(&saved).unwrap();
    assert_eq!(restored, state, "{}: restored flyby", vector.id);
    let mut content = ridley_content(&stand_in_content());
    content.flyby = flyby_content(vector.length.unwrap_or(112));
    let shown = input.shown.unwrap_or(0);
    if let Some(picture) = &vector.picture {
        let frame = FlybyFrame {
            shift: signed_pair(picture.shift),
            zoom: FlybyZoom::new(picture.zoom).unwrap(),
        };
        if shown == 0 {
            content.flyby.path.first = frame;
        } else {
            content.flyby.path.rest[shown.saturating_sub(1)] = frame;
        }
    }
    let mut ridley = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    ridley.phase = RidleyPhase::Getaway(restored);
    let run = ridley.run(
        frame(vector.finished.unwrap(), 0, None, vector.fight()),
        RidleySetup {
            content: &content,
            rules: &Rules::default(),
            door_program: &door_fixture::reference(),
        },
    );
    let RidleyPhase::Getaway(getaway) = run.ridley.phase else {
        panic!("{}: lost the flyby state", vector.id)
    };
    assert_eq!(run.sounds, []);
    assert_eq!((run.hit, run.shake), (None, None));
    assert!(!run.ridley.phase.tangible());
    let drawing = run.ridley.drawing(&content);
    assert_eq!(
        (drawing.ridley, drawing.baby, drawing.tail),
        (None, None, None)
    );
    let actual = getaway_row(getaway);
    let effects = effects_row(run.getaway.unwrap(), &content.flyby);
    let expected_effects = vector.effects.as_ref().unwrap();
    if &actual == expected && &effects == expected_effects {
        return None;
    }
    Some(format!(
        "{}: expected {expected:?}, {expected_effects:?}; got {actual:?}, {effects:?}",
        vector.id
    ))
}

fn check_warning(
    vector: &Vector,
    expected: &WarningRow,
    reference: &WarningReference,
) -> Option<String> {
    let inputs = actors::warning::WarningInputs {
        mode: match (vector.ordinary, vector.passage) {
            (Some(WarningWork::Held), _) => WarningTurnMode::Held,
            (_, Some(WarningPassage::Through)) => WarningTurnMode::PlayingThroughPassage,
            _ => WarningTurnMode::Playing,
        },
        finished: GameFrames(vector.finished.unwrap_or(1)),
        fade_steps: FadeSteps::new(vector.fade_steps.unwrap_or(0))
            .expect("a fade takes 0 to 14 steps"),
        language: vector.language.unwrap_or(WarningLanguage::English).into(),
        foreground: warning_vectors::foreground(),
    };
    let (actual, effects) = warning_vectors::run(
        vector.warning.as_ref().unwrap(),
        inputs,
        vector.art.as_deref(),
        vector.text.as_deref().unwrap_or(&reference.text),
    );
    let expected_effects = vector.warning_effects.as_ref().unwrap();
    if &actual == expected && &effects == expected_effects {
        return None;
    }
    Some(format!(
        "{}: expected {expected:?}, {expected_effects:?}; got {actual:?}, {effects:?}",
        vector.id
    ))
}

fn check(vector: &Vector, reference: &WarningReference) -> Option<String> {
    match (
        &vector.after,
        &vector.shaft_after,
        &vector.lights_after,
        &vector.ridley_after,
        &vector.vents_after,
        &vector.getaway_after,
        &vector.warning_after,
    ) {
        (Some(after), None, None, None, None, None, None) => check_door(vector, after),
        (None, Some(after), None, None, None, None, None) => check_pad(vector, after),
        (None, None, Some(after), None, None, None, None) => check_lights(vector, after),
        (None, None, None, Some(after), None, None, None) => check_ridley(vector, after),
        (None, None, None, None, Some(after), None, None) => check_steam(vector, after),
        (None, None, None, None, None, Some(after), None) => check_getaway(vector, after),
        (None, None, None, None, None, None, Some(after)) => {
            check_warning(vector, after, reference)
        }
        _ => panic!("{}: a vector names exactly one result", vector.id),
    }
}

#[test]
fn takeoff_hit_reads_the_new_tip() {
    let mut ridley = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .expect("unbeaten Ridley is placed")
        .ridley;
    ridley.phase = RidleyPhase::Roaring {
        wait: RoarWait::new(0).expect("the roar is over"),
    };
    ridley.curl = TailCurl::new(23).expect("tight curl");
    let her = Her {
        position: point([246, 174]),
        body: point([5, 12]),
        protection: 0,
    };
    let rules = Rules::default();
    let content = ridley_content(&stand_in_content());
    ridley.picture = Some(saved_figure((PictureProgramKind::Roar, 5), None, &content));
    let fight = Fight {
        her_energy: 54,
        hits_taken: 11,
    };
    let run = ridley.run(
        frame(0, 0xFF00, Some(&her), fight),
        RidleySetup {
            content: &content,
            rules: &rules,
            door_program: &door_fixture::reference(),
        },
    );
    assert_eq!(run.ridley.curl.get(), 8);
    assert_eq!(
        run.tail_places.expect("take-off reports places")[TAIL_SEGMENTS - 1],
        point([228, 174])
    );
    assert_eq!(
        run.hit.map(hit_row),
        Some(HitRow {
            side: side_name(Side::Right),
            push: 5,
            worth: None,
        })
    );
}

#[test]
fn retreat_hands_off_to_the_flyby_on_the_next_run() {
    let vectors = vectors();
    let seed = vectors
        .iter()
        .find(|vector| vector.id == "RT-first-pull")
        .unwrap();
    let content = ridley_content(&stand_in_content());
    let saved = ridley(seed, &content);
    let fight = Fight {
        her_energy: 24,
        hits_taken: 100,
    };
    let rules = Rules::default();
    let program = &door_fixture::reference();
    let turn_content = RidleySetup {
        content: &content,
        rules: &rules,
        door_program: program,
    };
    let fake = saved.run(frame(0, 0xffff, None, fight), turn_content);
    assert_eq!(
        fake.ridley,
        CeresRidley {
            clock: actors::clock::ActorClock { count: 1, shake: 0 },
            phase: RidleyPhase::FakeRetreat,
            ..saved
        }
    );
    assert_eq!(fake.sounds, []);
    assert_eq!(
        (fake.hit, fake.tail_places, fake.backdrop),
        (None, None, None)
    );

    let coast = vectors
        .iter()
        .find(|vector| vector.id == "RT-walls")
        .unwrap();
    let mut coasting = ridley(coast, &content);
    coasting.ribs = saved_ribs((RibBeat::Opening, 1));
    let stopped = coasting.run(frame(7, coast.random(), None, coast.fight()), turn_content);
    let ready = stopped.ridley;
    assert_eq!(ready.phase, RidleyPhase::GETAWAY_START);
    assert!(stopped.getaway.is_none());
    assert_eq!(stopped.rib_reveal, Some(RibLook::PartlyOpen));
    assert_eq!(ready.ribs, saved_ribs((RibBeat::Wide, 20)));
    let backdrop = stopped.backdrop.unwrap();
    let run = ready.run(frame(8, 0xffff, None, fight), turn_content);
    assert_eq!(run.ridley.baby, ready.baby);
    assert_eq!(run.ridley.flight_tail, ready.flight_tail);
    assert_eq!(run.ridley.wings, ready.wings);
    assert_eq!(run.ridley.ribs, ready.ribs);
    assert_eq!(run.rib_reveal, None);
    assert_eq!(run.parts, None);
    assert_eq!(
        ready.picture_order().baby,
        actors::bosses::ridley::fight::picture::BabyPicture::WithRidley
    );
    assert_eq!(
        run.ridley.picture_order().baby,
        actors::bosses::ridley::fight::picture::BabyPicture::Separate
    );
    assert_eq!(run.sounds, []);
    assert_eq!((run.hit, run.tail_places, run.backdrop), (None, None, None));
    let effects = run.getaway.unwrap();
    let getaway = EffectOffer::usual(CueId::RidleyGetaway);
    assert_eq!(effects.sound, Some(getaway));
    assert!(matches!(effects.view, GetawayView::Flyby { .. }));
    let inputs = Inputs {
        stage: effects.stage.unwrap(),
        her: point([0, 0]),
        random: 0,
        shake_frames_left: 0,
        ridley: RidleyOutcome::Undefeated,
    };
    for placement in [backdrop.left_wall, backdrop.right_wall] {
        let turn = placement.door.run(&inputs, &rules, program).unwrap();
        assert_eq!(
            turn.door.presentation(program).unwrap().visibility,
            Visibility::Shown
        );
    }
    let returned = run.ridley.run(frame(12, 0, None, fight), turn_content);
    assert_eq!(
        returned.ridley.phase,
        RidleyPhase::Getaway(GetawayState::WarningReady)
    );
    assert_eq!(returned.getaway.unwrap().view, GetawayView::Room);
    assert!(
        returned
            .ridley
            .run(frame(13, 0, None, fight), turn_content)
            .getaway
            .is_none()
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FightPictureVector {
    id: String,
    source: Source,
    entries: Vec<String>,
    #[serde(default)]
    placed: PlacementVisit,
    #[serde(default)]
    takeoff: PictureTakeoff,
    before: Option<[u8; 2]>,
    after: Option<[u8; 2]>,
    speed: Option<[i16; 2]>,
    bands: Option<Vec<[i16; 3]>>,
    body_before: Option<PictureBody>,
    body_after: Option<PictureBody>,
    facing: Option<PictureFacing>,
    anchor: Option<[u16; 2]>,
    tail: Option<TailPicture>,
    rest: Option<[u16; 2]>,
    angles: Option<[u16; 2]>,
    places: Option<[[u16; 2]; TAIL_SEGMENTS]>,
    tail_case: Option<String>,
    hurt: Option<[u16; 2]>,
    hits: Option<usize>,
    refreshed: Option<u16>,
    looks: Option<PictureLooks>,
    stage: Option<PictureStage>,
    attached: Option<RidleyDraw>,
    order: Option<PictureOrderRow>,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PictureBody {
    anchor: [u16; 2],
    speed: [i16; 2],
    figure: u8,
    runs: u8,
    phase: PictureBodyPhase,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq, Eq)]
enum PictureBodyPhase {
    TakingOff,
    Rising,
}

#[derive(Clone, Copy, Deserialize)]
enum PictureFacing {
    Left,
    Front,
    Right,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum WingSide {
    Left,
    Right,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum PartColours {
    Normal,
    Hurt,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PictureLooks {
    wing: Option<(WingSide, u8)>,
    wing_anchor: Option<[u16; 2]>,
    tail_tip: Option<u8>,
    tail_anchors: Option<[[u16; 2]; TAIL_SEGMENTS]>,
    colours: PartColours,
}

impl From<FightParts> for PictureLooks {
    fn from(parts: FightParts) -> Self {
        Self {
            wing: parts.wing.map(|wing| {
                (
                    match wing.facing {
                        Side::Left => WingSide::Left,
                        Side::Right => WingSide::Right,
                    },
                    wing.beat.get(),
                )
            }),
            wing_anchor: parts.wing.map(|wing| point_row(wing.anchor)),
            tail_tip: parts.tail.map(|tail| tail.tip.get()),
            tail_anchors: parts.tail.map(|tail| tail.anchors.map(point_row)),
            colours: match parts.colours {
                FightColours::Normal => PartColours::Normal,
                FightColours::Hurt => PartColours::Hurt,
            },
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum PictureStage {
    #[serde(rename = "Waiting")]
    BeforeOrdinaryAnimation,
    Fighting,
    Getaway,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
enum OrderOpportunity {
    Before,
    After,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PictureOrderRow {
    opportunity: OrderOpportunity,
    baby: BabyPicture,
    door: RidleyDraw,
}

fn picture_speed([x, y]: [i16; 2]) -> Pair<Speed> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

fn saved_wings([beat, count]: [u8; 2]) -> FightWings {
    FightWings {
        beat: WingBeat::new(beat).unwrap(),
        remaining: WingCount::new(count).unwrap(),
    }
}

impl FightPictureVector {
    fn inputs(&self) -> FightPictureInputs {
        let [remaining, turn] = self.hurt.unwrap_or_default();
        FightPictureInputs {
            facing: match self.facing.unwrap_or(PictureFacing::Front) {
                PictureFacing::Left => FightFacing::Left,
                PictureFacing::Front => FightFacing::Front,
                PictureFacing::Right => FightFacing::Right,
            },
            tail: self.tail.unwrap_or(TailPicture::Shown),
            flash: FightFlash {
                remaining,
                accepted_shots: self.hits.unwrap_or_default(),
                half: match turn {
                    0 | 1 => FlashHalf::First,
                    2 | 3 => FlashHalf::Second,
                    _ => panic!("{}: invalid flash turn", self.id),
                },
            },
        }
    }

    fn check(&self, vectors: &[Vector]) {
        let mut restored =
            CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
                .unwrap()
                .ridley;
        if let Some(before) = self.before {
            restored.wings = saved_wings(before);
        }
        let (wings, parts, refresh) = self.check_run(restored, vectors);
        if let Some(after) = self.after {
            assert_eq!(wings, saved_wings(after), "{}: wing clock", self.id);
        }
        assert_eq!(
            parts.map(PictureLooks::from),
            self.looks,
            "{}: part looks",
            self.id
        );
        assert_eq!(refresh, self.refreshed, "{}: hurt refresh", self.id);
        for &[x, y, pace] in self.bands.iter().flatten() {
            assert_eq!(
                i16::from(FightWings::pace(picture_speed([x, y]))),
                pace,
                "{}: pace at ({x}, {y})",
                self.id
            );
        }
        self.check_order(restored);
    }

    fn check_run(
        &self,
        mut restored: CeresRidley,
        vectors: &[Vector],
    ) -> (FightWings, Option<FightParts>, Option<u16>) {
        let picture = self.inputs();
        if let Some(before) = self.body_before {
            let run = self.run_body(restored, before, vectors);
            self.check_body_after(&run);
            return (run.ridley.wings, run.parts, run.hurt_refresh);
        }
        if self.takeoff == PictureTakeoff::Takeoff {
            restored.phase = RidleyPhase::Roaring {
                wait: RoarWait::new(0).unwrap(),
            };
            let content = ridley_content(&stand_in_content());
            restored.picture = Some(saved_figure((PictureProgramKind::Roar, 5), None, &content));
            restored.speed = picture_speed(self.speed.unwrap());
            let run = picture_turn(restored, picture);
            assert_eq!(
                run.ridley.phase,
                RidleyPhase::InFlight(FlightPhase::TakingOff)
            );
            assert_eq!(run.ridley.speed, restored.speed);
            return (run.ridley.wings, None, run.hurt_refresh);
        }
        if matches!(self.placed, PlacementVisit::Place) {
            assert!(self.before.is_none());
            return (restored.wings, None, None);
        }
        if let Some(speed) = self.speed {
            restored.wings = restored.wings.ran(picture_speed(speed));
        }
        let wings = restored.wings;
        let parts = self.looks.as_ref().map(|_| {
            FightParts::at_anchor(
                wings,
                point(self.anchor.unwrap_or_default()),
                self.tail_intent(),
                picture,
            )
        });
        (wings, parts, picture.flash.refresh())
    }

    fn tail_intent(&self) -> Option<TailIntent> {
        if let Some(place) = self.rest {
            return Some(TailIntent::resting(point(place)));
        }
        self.places
            .zip(self.angles)
            .map(|(places, [penultimate, last])| {
                TailIntent::linked(places.map(point), TailAngle(penultimate), TailAngle(last))
            })
    }

    fn run_body(
        &self,
        mut restored: CeresRidley,
        before: PictureBody,
        vectors: &[Vector],
    ) -> RidleyRun {
        restored.position = point(before.anchor);
        restored.speed = picture_speed(before.speed);
        let content = ridley_content(&stand_in_content());
        restored.picture = Some(saved_figure(
            (PictureProgramKind::Takeoff, before.figure),
            Some(before.runs),
            &content,
        ));
        restored.phase = RidleyPhase::InFlight(match before.phase {
            PictureBodyPhase::TakingOff => FlightPhase::TakingOff,
            PictureBodyPhase::Rising => FlightPhase::Rising,
        });
        if let Some(id) = &self.tail_case {
            let seed = vectors.iter().find(|vector| vector.id == *id).unwrap();
            restored.flight_tail = seed.flight_tail.as_ref().map(FlightTailRow::shape);
            restored.curl = curl(seed, seed.ridley.as_ref().unwrap());
            let her = seed.hitter_her();
            return restored.run(
                actors::bosses::ridley::RidleyFrame {
                    picture: self.inputs(),
                    ..frame(0, seed.random(), her.as_ref(), seed.fight())
                },
                RidleySetup {
                    content: &ridley_content(&stand_in_content()),
                    rules: &Rules::default(),
                    door_program: &door_fixture::reference(),
                },
            );
        }
        picture_turn(restored, self.inputs())
    }

    fn check_body_after(&self, run: &RidleyRun) {
        let after = self.body_after.unwrap();
        let ridley = run.ridley;
        let (figure, runs) = figure_cells(
            &ridley,
            PictureProgramKind::Takeoff,
            &ridley_content(&stand_in_content()),
        );
        assert_eq!(
            (figure, runs),
            (Some(after.figure), Some(after.runs)),
            "{}: take-off figure",
            self.id
        );
        let phase = match after.phase {
            PictureBodyPhase::TakingOff => FlightPhase::TakingOff,
            PictureBodyPhase::Rising => FlightPhase::Rising,
        };
        assert_eq!(
            ridley.phase,
            RidleyPhase::InFlight(phase),
            "{}: phase",
            self.id
        );
        assert_eq!(
            ridley.position,
            point(after.anchor),
            "{}: body anchor",
            self.id
        );
        assert_eq!(
            ridley.speed,
            picture_speed(after.speed),
            "{}: body speed",
            self.id
        );
        if let Some(places) = self.places {
            assert_eq!(
                run.tail_places,
                Some(places.map(point)),
                "{}: moved tail places",
                self.id
            );
            let tail = ridley.flight_tail.unwrap();
            let [.., penultimate, last] = tail.segments;
            assert_eq!(
                Some([penultimate.angle.0, last.angle.0]),
                self.angles,
                "{}: moved tail angles",
                self.id
            );
        }
    }

    fn check_order(&self, mut ridley: CeresRidley) {
        let Some(stage) = self.stage else {
            return;
        };
        ridley.phase = match stage {
            PictureStage::BeforeOrdinaryAnimation => RidleyPhase::Holding,
            PictureStage::Fighting => RidleyPhase::BodyFading { sets: 0, runs: 0 },
            PictureStage::Getaway => RidleyPhase::Getaway(GetawayState::WarningReady),
        };
        let program = &door_fixture::reference();
        let phase = if self.attached.unwrap() == RidleyDraw::WithRidley {
            Phase::Slammed
        } else {
            Phase::Lingering
        };
        let door = door_vectors::restored(
            program,
            DoorVariant::RidleyDoor,
            point([0, 0]),
            (phase, Frames::ONE),
        );
        let order = ridley.picture_order();
        let actual = PictureOrderRow {
            opportunity: match order.opportunity {
                RoomLayerOrder::Before => OrderOpportunity::Before,
                RoomLayerOrder::After => OrderOpportunity::After,
            },
            baby: order.baby,
            door: if door.position_beside_ridley(program).is_some() {
                RidleyDraw::WithRidley
            } else {
                RidleyDraw::Separate
            },
        };
        assert_eq!(Some(actual), self.order, "{}: draw order", self.id);
    }
}

fn picture_turn(ridley: CeresRidley, picture: FightPictureInputs) -> RidleyRun {
    ridley.run(
        actors::bosses::ridley::RidleyFrame {
            picture,
            ..frame(
                0,
                0,
                None,
                Fight {
                    her_energy: 99,
                    hits_taken: 0,
                },
            )
        },
        RidleySetup {
            content: &ridley_content(&stand_in_content()),
            rules: &Rules::default(),
            door_program: &door_fixture::reference(),
        },
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FightRibsVector {
    id: String,
    source: Source,
    entries: Vec<String>,
    row: Option<String>,
    frame: Option<u16>,
    turn: RibTurn,
    before: Option<(RibBeat, u8)>,
    after: (RibBeat, u8),
    reveal: Option<RibLook>,
}

#[derive(Deserialize)]
enum RibTurn {
    Placed,
    Hold,
    Animate,
}

fn saved_ribs((beat, remaining): (RibBeat, u8)) -> FightRibs {
    FightRibs {
        beat,
        remaining: RibWait::new(remaining).unwrap(),
    }
}

impl FightRibsVector {
    fn check(&self) {
        let oracle = matches!(self.source, Source::Oracle);
        assert_eq!(self.row.is_some(), oracle, "{}: source row", self.id);
        assert_eq!(self.frame.is_some(), oracle, "{}: source frame", self.id);
        let mut ridley =
            CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
                .unwrap()
                .ridley;
        if matches!(self.turn, RibTurn::Animate) {
            ridley.phase = RidleyPhase::BodyFading { sets: 0, runs: 0 };
        }
        let (ribs, reveal) = match self.turn {
            RibTurn::Placed => {
                assert!(
                    self.before.is_none(),
                    "{}: placement has no prior clock",
                    self.id
                );
                (ridley.ribs, None)
            }
            RibTurn::Hold | RibTurn::Animate => {
                ridley.ribs = saved_ribs(self.before.unwrap());
                let run = picture_turn(ridley, FightPictureInputs::LEFT_UNHURT);
                (run.ridley.ribs, run.rib_reveal)
            }
        };
        assert_eq!(ribs, saved_ribs(self.after), "{}: clock", self.id);
        assert_eq!(reveal, self.reveal, "{}: reveal", self.id);
    }
}

#[test]
fn ribs_clock_round_trips_and_checks_its_wait() {
    let saved = saved_ribs((RibBeat::Closing, 1));
    let serialized = toml::to_string(&saved).unwrap();
    assert_eq!(toml::from_str::<FightRibs>(&serialized).unwrap(), saved);
    for invalid in [
        "beat = 'Closing'\nremaining = 0",
        "beat = 'Closing'\nremaining = 21",
        "beat = 'Closing'",
        "remaining = 1",
    ] {
        assert!(toml::from_str::<FightRibs>(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn first_ordinary_picture_starts_with_body_fade() {
    let mut ridley = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    ridley.phase = RidleyPhase::Awake;
    let eye = picture_turn(ridley, FightPictureInputs::LEFT_UNHURT);
    assert!(eye.parts.is_none());
    assert_eq!(eye.rib_reveal, None);
    assert_eq!(eye.ridley.ribs, FightRibs::PLACED);
    assert_eq!(eye.ridley.wings, FightWings::PLACED);
    assert_eq!(
        eye.ridley.picture_order().opportunity,
        RoomLayerOrder::Before
    );
    let body = picture_turn(eye.ridley, FightPictureInputs::LEFT_UNHURT);
    assert_eq!(body.rib_reveal, Some(RibLook::Closed));
    assert_eq!(body.ridley.ribs, saved_ribs((RibBeat::Opening, 20)));
    assert_eq!(body.ridley.wings, FightWings::PLACED);
    let parts = body.parts.unwrap();
    assert_eq!(parts.wing.unwrap().anchor, ridley.position);
    assert_eq!(parts.tail, body.ridley.tail().map(TailIntent::resting));
    assert_eq!(
        body.ridley.picture_order().opportunity,
        RoomLayerOrder::After
    );
}

#[test]
fn restored_wings_use_bounded_speed_and_shots_refresh_before_colours() {
    let mut ridley = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    let saved = saved_wings([7, 3]);
    let serialized = toml::to_string(&saved).unwrap();
    ridley.wings = toml::from_str(&serialized).unwrap();
    ridley.phase = RidleyPhase::InFlight(FlightPhase::Rising);
    ridley.position = point([224, 120]);
    ridley.speed = picture_speed([447, 16]);
    let run = picture_turn(
        ridley,
        FightPictureInputs {
            flash: FightFlash {
                remaining: 0,
                accepted_shots: 2,
                half: FlashHalf::Second,
            },
            ..FightPictureInputs::LEFT_UNHURT
        },
    );
    assert_eq!(run.bound, Some(Bound::Right));
    assert_eq!(run.ridley.speed, picture_speed([0, 0]));
    assert_eq!(run.ridley.wings, saved);
    assert_eq!(run.hurt_refresh, Some(14));
    assert_eq!(run.parts.unwrap().colours, FightColours::Hurt);
}

#[test]
fn wing_save_rejects_out_of_range_or_incomplete_clocks() {
    for invalid in [
        "beat = 10\nremaining = 32",
        "beat = 9\nremaining = 33",
        "beat = 9",
        "remaining = 32",
    ] {
        assert!(toml::from_str::<FightWings>(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn warning_tail_and_puff_load_and_save_their_checked_numbers() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Stored {
        glow: WarningGlow,
        length: TailLength,
        puff: PuffFigure,
    }

    let saved = "glow = 15\nlength = 6144\npuff = 7\n";
    let stored = toml::from_str::<Stored>(saved).unwrap();
    assert_eq!(stored.glow.advance(), WarningGlow::FIRST);
    assert_eq!(
        usize::from(stored.glow.get()) + 1,
        actors::warning::state::WARNING_GLOW_LOOKS
    );
    assert_eq!(TailLength::new(0).unwrap().subpixels(), 0);
    assert_eq!(stored.length.subpixels(), 6144);
    assert_eq!(stored.puff.get(), 7);
    assert_eq!(toml::to_string(&stored).unwrap(), saved);
    for (valid, invalid) in [
        ("glow = 15", "glow = 16"),
        ("length = 6144", "length = 6145"),
        ("puff = 7", "puff = 0"),
        ("puff = 7", "puff = 8"),
    ] {
        assert!(toml::from_str::<Stored>(&saved.replace(valid, invalid)).is_err());
    }
}

#[test]
fn restored_fight_advances_the_saved_beat() {
    let mut ridley = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    ridley.phase = RidleyPhase::InFlight(FlightPhase::Rising);
    ridley.position = point([186, 120]);
    ridley.speed = picture_speed([0, -352]);
    ridley.wings = saved_wings([9, 0]);

    let mut restored = ridley;
    let serialized = toml::to_string(&ridley.wings).unwrap();
    restored.wings = toml::from_str(&serialized).unwrap();
    let picture = FightPictureInputs::LEFT_UNHURT;
    let run = picture_turn(restored, picture);
    assert_eq!(run, picture_turn(ridley, picture));
    assert_eq!(run.ridley.wings, saved_wings([0, 32]));
    assert_eq!(run.parts.unwrap().wing.unwrap().beat, run.ridley.wings.beat);
}

#[test]
fn every_vector_passes() {
    let file = vector_file();
    file.check_tilting_room();
    assert_eq!(file.fight_picture.len(), 24);
    let _ = vector_file::for_each_case(&file.fight_picture, |vector| {
        vector.source.check(|| vector.check(&file.vector));
    })
    .expect("the vector suite contains cases");
    assert_eq!(file.fight_ribs.len(), 12);
    let _ = vector_file::for_each_case(&file.fight_ribs, |vector| {
        vector.source.check(|| vector.check());
    })
    .expect("the vector suite contains cases");
    assert_eq!(file.station.len(), 32);
    assert_eq!(file.station_rooms.len(), 4);
    let _ = vector_file::check_cases(
        file.station
            .iter()
            .map(|vector| vector.source.check(|| vector.check()))
            .chain(
                file.station_rooms
                    .iter()
                    .map(|vector| vector.source.check(|| vector.check())),
            )
            .map(|differences| match differences.as_slice() {
                [] => Ok(()),
                problems => Err(problems.join("\n")),
            }),
    )
    .expect("every vector case passes");
    assert_eq!(file.population.len(), 10);
    let _ = vector_file::check_cases(file.population.iter().map(|vector| {
        match vector.source.check(|| vector.check()).as_slice() {
            [] => Ok(()),
            differences => Err(differences.join("\n")),
        }
    }))
    .expect("every vector case passes");
    let _ = vector_file::check_cases(file.later_cases().map(|failure| {
        let Some(problem) = failure else {
            return Ok(());
        };
        Err(problem)
    }))
    .expect("every vector case passes");
    let vectors = &file.vector;
    assert_eq!(vectors.len(), 387);
    assert_eq!(
        vectors
            .iter()
            .filter(|vector| vector.warning_after.is_some())
            .count(),
        31
    );
    assert_eq!(
        vectors
            .iter()
            .filter(|vector| vector.getaway_after.is_some())
            .count(),
        12
    );
    let _ = vector_file::check_cases(vectors.iter().map(|vector| {
        let Some(failure) = vector
            .source
            .check(|| check(vector, &file.warning_reference))
        else {
            return Ok(());
        };
        Err(failure)
    }))
    .expect("every vector case passes");
}

#[test]
fn warning_program_traces_survive_restore() {
    let file = vector_file();
    assert_eq!(file.warning_program.len(), 5);
    let _ = vector_file::for_each_case(&file.warning_program, |vector| {
        vector.source.check(|| vector.check());
    })
    .expect("the vector suite contains cases");
}

#[test]
fn escape_activation_does_not_republish_after_restore() {
    warning_vectors::escape_activation_survives_restore();
}

#[test]
fn every_labelled_vector_names_a_behaviour() {
    for (id, entries) in vector_file().labelled_entries() {
        assert!(!entries.is_empty(), "{id} names no behaviours");
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum ActorName {
    Door,
    Overlay,
    Ridley,
    Vent,
    Warning,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum ShownName {
    Baby,
    Beacon,
    Body,
    Eye,
    GetawayBody,
    GetawaySpriteWalls,
    GetawayWalls,
    Glow,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum MotionName {
    Diagonal,
    Sideways,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StationVector {
    id: String,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "frame")]
    _frame: Option<u32>,
    entries: Vec<String>,
    stage: Option<StageName>,
    ridley_outcome: Option<RidleyOutcome>,
    shaking: Option<u16>,
    random: Option<u16>,
    her: Option<[Px; 2]>,
    runs: Option<StationWork>,
    actors: Vec<ActorRow>,
    after: StationAfter,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActorRow {
    actor: ActorName,
    warning_ready: Option<WarningHandoff>,
    turn: Option<OwnTurnRow>,
    door: Option<DoorRow>,
    before: Option<PhaseRow>,
}

impl ActorRow {
    fn occupant(&self, id: &str) -> StationActor {
        let mut actor = match (&self.door, &self.before) {
            (Some(model), Some(before)) => {
                assert_eq!(self.actor, ActorName::Door);
                StationActor::Room(RoomActor::Door(door(model, before)))
            }
            (None, None) => named_actor(self.actor),
            _ => panic!("{id}: a door states its door and its before"),
        };
        if let StationActor::Head(head) = &mut actor
            && let HeadActor::Ridley(ridley) = head.as_mut()
            && self.warning_ready == Some(WarningHandoff::Ready)
        {
            ridley.phase = RidleyPhase::Getaway(GetawayState::WarningReady);
        }
        actor
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct OwnTurnRow {
    shake: Option<ShakeStartRow>,
    hit: Option<HitRow>,
    stage: Option<StageName>,
    walls: Option<WallPlacement>,
    colours: Option<Vec<ShownName>>,
    flyby: Option<FlybyRow>,
    escape: Option<EscapeStart>,
    burst: Option<RumbleBurstOffer>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct ShakeStartRow {
    pixels: u16,
    frames: u16,
    layers: LayersName,
    motion: MotionName,
    by: Option<usize>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct FlybyRow {
    push: Option<FlybyPush>,
    shake: Option<ShakeStartRow>,
    colours: Option<FlybyColourUpdate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StationAfter {
    turns: Option<Vec<TurnRow>>,
    doors: Option<Vec<DoorLeftRow>>,
    shake: Option<ShakeStartRow>,
    started: Option<Vec<usize>>,
    random: Option<u16>,
    stage: Option<StageName>,
    ridley_outcome: Option<RidleyOutcome>,
    hit: Option<FrameHitRow>,
    blocking: Option<Vec<BoxRow>>,
    actors: Option<Vec<ActorName>>,
    goal: Option<DoorColours>,
    colours: Option<Vec<ShownName>>,
    flyby: Option<FlybyRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoxRow {
    centre: [Px; 2],
    radius: [u16; 2],
}

impl BoxRow {
    fn hitbox(&self) -> Hitbox {
        let [x, y] = self.radius;
        Hitbox {
            centre: position(self.centre),
            radius: Pair {
                x: Wrapping(x),
                y: Wrapping(y),
            },
        }
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct TurnRow {
    at: usize,
    shake: Option<SizeRow>,
    drew: Option<u16>,
    stage: Option<StageName>,
    ridley_outcome: Option<RidleyOutcome>,
    hit: Option<ActorHit>,
    placed: Option<usize>,
    colours: Option<Vec<ShownName>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorLeftRow {
    phase: PhaseName,
    step: Option<u8>,
    wait: u16,
    read: Option<u16>,
    shake: Option<SizeRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameHitRow {
    side: SideName,
    push: u8,
    worth: u16,
    by: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomsVector {
    id: String,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "frame")]
    _frame: Option<u32>,
    entries: Vec<String>,
    stage: Option<StageName>,
    ridley_outcome: Option<RidleyOutcome>,
    actors: Vec<ActorName>,
    next: Option<Vec<ActorName>>,
    placing_stage: Option<StageName>,
    after: RoomsAfter,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomsAfter {
    actors: Vec<ActorName>,
    stage: Option<StageName>,
    ridley_outcome: Option<RidleyOutcome>,
}

fn compare<T: PartialEq + core::fmt::Debug>(
    failures: &mut Vec<String>,
    (id, field): (&str, &str),
    expected: &T,
    actual: &T,
) {
    if expected != actual {
        failures.push(format!(
            "{id}: {field}: expected {expected:?}, got {actual:?}"
        ));
    }
}

fn shown(name: ShownName) -> ShownColours {
    match name {
        ShownName::Baby => ridley_shown(RidleyColours::Baby),
        ShownName::Eye => ridley_shown(RidleyColours::Eye),
        ShownName::Body => ridley_shown(RidleyColours::Body),
        ShownName::GetawayBody => ridley_shown(RidleyColours::GetawayBody),
        ShownName::GetawayWalls => ridley_shown(RidleyColours::GetawayWalls),
        ShownName::GetawaySpriteWalls => ridley_shown(RidleyColours::GetawaySpriteWalls),
        ShownName::Beacon => ShownColours::Beacon,
        ShownName::Glow => ShownColours::Glow,
    }
}

fn ridley_shown(set: RidleyColours) -> ShownColours {
    ShownColours::Ridley(
        set,
        actors::ColourRun {
            over: render::ColourOwner::Tiles,
            colours: Vec::new(),
        },
    )
}

fn touch(row: &HitRow) -> Hit {
    assert_eq!(row.worth, None, "a turn's touch states no worth");
    Hit {
        side: side(row.side),
        push: PushFrames::new(row.push).expect("a push of at most 45 frames"),
    }
}

const fn shake_layers(name: LayersName) -> ShakeLayers {
    match name {
        LayersName::Back => ShakeLayers::Back,
        LayersName::Whole => ShakeLayers::Whole,
    }
}

const fn shake_start(row: ShakeStartRow) -> ShakeStart {
    ShakeStart {
        shake: Shake {
            strength: row.pixels,
            length: row.frames,
        },
        layers: shake_layers(row.layers),
        motion: match row.motion {
            MotionName::Diagonal => ShakeMotion::Diagonal,
            MotionName::Sideways => ShakeMotion::Sideways,
        },
    }
}

fn flyby_requests(row: FlybyRow) -> FlybyRequests {
    FlybyRequests {
        push: if row.push == Some(FlybyPush::Push) {
            Some(OutOfTheWay)
        } else {
            None
        },
        shake: row.shake.map(|shake| QuakeRequest {
            kind: QuakeKind {
                reach: match shake.layers {
                    LayersName::Back => QuakeReach::Back,
                    LayersName::Whole => QuakeReach::Whole,
                },
                size: QuakeSize::new(u8::try_from(shake.pixels).expect("a shake of a few pixels"))
                    .expect("a shake of 1 to 3 px"),
                direction: match shake.motion {
                    MotionName::Diagonal => QuakeDirection::Diagonal,
                    MotionName::Sideways => QuakeDirection::Sideways,
                },
            },
            duration: QuakeDuration(shake.frames),
        }),
        body_colours: row.colours.unwrap_or(FlybyColourUpdate::Keep),
    }
}

fn placed_walls() -> PlacedWalls {
    let wall = |facing, x| {
        CeresDoor::place(
            DoorVariant::wall(facing),
            point([x, 0x80]),
            Stage::Calm,
            &door_fixture::reference(),
        )
        .door
    };
    PlacedWalls {
        left: wall(Side::Left, 0x08),
        right: wall(Side::Right, 0xF8),
    }
}

fn vector_turn(
    at: Slot,
    actor: &StationActor,
    row: &OwnTurnRow,
    drew: impl FnOnce() -> u16,
) -> ActorTurn {
    let mut hit = None;
    let action = match actor {
        StationActor::Head(head) => match head.as_ref() {
            HeadActor::Ridley(_) => {
                assert!(row.escape.is_none() && row.burst.is_none());
                hit = row.hit.as_ref().map(|contact| FrameHit {
                    hit: touch(contact),
                    worth: actors::bosses::ridley::tail::TAIL_DAMAGE,
                    by: at,
                });
                ActorAction::Ridley {
                    shake: row.shake.map(shake_start),
                    stage: row.stage.map(stage),
                    placed: match row.walls {
                        Some(WallPlacement::Place) => Some(placed_walls()),
                        Some(WallPlacement::Unchanged) | None => None,
                    },
                    flyby: row.flyby.map(flyby_requests),
                    sounds: Vec::new(),
                    picture_sound: None,
                    late_room_sound: None,
                }
            }
            HeadActor::Warning { .. } => {
                assert!(
                    row.colours
                        .iter()
                        .flatten()
                        .all(|&name| name == ShownName::Glow)
                );
                ActorAction::Warning {
                    defeat: match row.escape {
                        Some(EscapeStart::Starts) => Some(CeresDefeat::MainBoss),
                        Some(EscapeStart::Unchanged) | None => None,
                    },
                    sound: None,
                }
            }
            HeadActor::Lights | HeadActor::Overlay(_) => {
                assert!(
                    row.colours
                        .iter()
                        .flatten()
                        .all(|&name| name == ShownName::Beacon)
                );
                ActorAction::Overlay {
                    turn: OverlayTurn {
                        figure: None,
                        lights: None,
                        burst: None,
                        start_rotation: None,
                    },
                    drew: match row.burst {
                        Some(RumbleBurstOffer::Bursts) => Some(drew()),
                        Some(RumbleBurstOffer::Quiet) | None => None,
                    },
                }
            }
        },
        StationActor::Room(RoomActor::Vent(_)) => {
            let touch = row.hit.as_ref().map(touch);
            hit = touch.map(|touch_hit| FrameHit {
                hit: touch_hit,
                worth: 0,
                by: at,
            });
            ActorAction::Vent(VentTurn::Unmounted { touch })
        }
        StationActor::Room(RoomActor::Door(_) | RoomActor::MountedVent(_)) => {
            panic!("{at:?} does not take an injected turn")
        }
    };
    ActorTurn {
        at,
        action,
        hit,
        colours: row.colours.iter().flatten().copied().map(shown).collect(),
    }
}

fn any_door() -> RoomActor {
    RoomActor::Door(
        CeresDoor::place(
            DoorVariant::DoorRight,
            point([0, 0]),
            Stage::Calm,
            &door_fixture::reference(),
        )
        .door,
    )
}

fn named_actor(name: ActorName) -> StationActor {
    let ridley = || {
        CeresRidley::place(RidleyOutcome::Undefeated)
            .expect("Ridley is undefeated")
            .ridley
    };
    let head = match name {
        ActorName::Overlay => {
            HeadActor::Overlay(place_shaft_overlay(Stage::Escape, point([0, 0])).overlay)
        }
        ActorName::Ridley => HeadActor::Ridley(ridley()),
        ActorName::Warning => HeadActor::Warning {
            state: WarningState::ready(),
            last: CeresRidley {
                phase: RidleyPhase::Getaway(GetawayState::WarningReady),
                ..ridley()
            },
        },
        ActorName::Vent => {
            return StationActor::Room(RoomActor::Vent(Vent::place(
                VentFacing::Down,
                point([0, 0]),
                0,
            )));
        }
        ActorName::Door => return StationActor::Room(any_door()),
    };
    StationActor::Head(Box::new(head))
}

fn station_actors(roster: impl Iterator<Item = StationActor>) -> StationActors {
    StationActors::new(roster.collect()).expect("a vector states an admitted roster")
}

fn actor_names(actors: &StationActors) -> Vec<ActorName> {
    actors
        .occupied()
        .map(|(_, actor)| match actor {
            StationActor::Head(head) => match **head {
                HeadActor::Lights | HeadActor::Overlay(_) => ActorName::Overlay,
                HeadActor::Ridley(_) => ActorName::Ridley,
                HeadActor::Warning { .. } => ActorName::Warning,
            },
            StationActor::Room(RoomActor::Door(_)) => ActorName::Door,
            StationActor::Room(RoomActor::Vent(_) | RoomActor::MountedVent(_)) => ActorName::Vent,
        })
        .collect()
}

fn slot(ordinal: usize) -> Slot {
    u8::try_from(ordinal)
        .ok()
        .and_then(StationActors::slot)
        .expect("a station slot")
}

const fn size_row(start: ShakeStart) -> SizeRow {
    SizeRow {
        pixels: start.shake.strength,
        frames: start.shake.length,
    }
}

fn turn_row(turn: &ActorTurn) -> TurnRow {
    let colours: Vec<ShownName> = turn.colours.iter().map(shown_name).collect();
    TurnRow {
        at: turn.at.index(),
        shake: turn.shake().map(size_row),
        drew: turn.drew(),
        stage: turn.stage().map(stage_name),
        ridley_outcome: match turn.action {
            ActorAction::Warning {
                defeat: Some(_), ..
            } => Some(RidleyOutcome::Defeated),
            ActorAction::Door { .. }
            | ActorAction::Ridley { .. }
            | ActorAction::Warning { defeat: None, .. }
            | ActorAction::Overlay { .. }
            | ActorAction::Vent(_) => None,
        },
        hit: turn.hit.map(|_| ActorHit::Hit),
        placed: turn.placed().map(|_| 2),
        colours: if colours.is_empty() {
            None
        } else {
            Some(colours)
        },
    }
}

fn shown_name(set: &ShownColours) -> ShownName {
    [
        ShownName::Baby,
        ShownName::Beacon,
        ShownName::Body,
        ShownName::Eye,
        ShownName::GetawayBody,
        ShownName::GetawaySpriteWalls,
        ShownName::GetawayWalls,
        ShownName::Glow,
    ]
    .into_iter()
    .find(|&name| &shown(name) == set)
    .expect("every set has its name")
}

const fn stage_name(stage: Stage) -> StageName {
    match stage {
        Stage::Calm => StageName::Calm,
        Stage::Escape => StageName::Escape,
        Stage::Getaway => StageName::Getaway,
    }
}

fn drawn_random(id: &str, starting: u16, given: u16, after_draw: Option<u16>) -> u16 {
    assert_eq!(
        given, starting,
        "{id}: the step is given the frame's starting random number"
    );
    let Some(after) = after_draw else {
        panic!("{id}: a burst states the number after");
    };
    after
}

impl StationVector {
    fn start(&self) -> FrameStart {
        let mut start = FrameStart {
            her: point([0, 0]),
            presence: HerPresence::InPassage,
            progress: StationProgress {
                stage: stage(self.stage.unwrap_or_default()),
                ridley: self.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated),
            },
            shake_frames_left: self.shaking.unwrap_or(0),
            random: self.random.unwrap_or_default(),
        };
        if let Some(row) = &self.her {
            start.her = position(*row);
            start.presence = HerPresence::InTheRoom;
        }
        start
    }

    fn actors(&self) -> StationActors {
        station_actors(self.actors.iter().map(|row| row.occupant(&self.id)))
    }

    fn run(&self, actors: &mut StationActors, start: &FrameStart) -> Option<ActorsFrame> {
        if self.runs == Some(StationWork::Held) {
            return None;
        }
        let after_draw = self.after.random;
        let quiet = OwnTurnRow::default();
        let frame = actors.take_turns_with(
            start,
            (&Rules::default(), &door_fixture::reference()),
            |at, actor, random| {
                let row = self
                    .actors
                    .get(at.index())
                    .expect("a vector row for the occupied slot");
                let turn = row.turn.as_ref().unwrap_or(&quiet);
                let drew = || drawn_random(&self.id, start.random, random, after_draw);
                Some(vector_turn(at, actor, turn, drew))
            },
        );
        let (candidate, observed_frame) = frame.expect("each fixture provides the non-door result");
        *actors = candidate;
        Some(observed_frame)
    }

    fn check(&self) -> Vec<String> {
        let start = self.start();
        let mut actors = self.actors();
        let asked = actors.blocking(&Rules::default(), &door_fixture::reference());
        let frame = self.run(&mut actors, &start);
        let turns = frame
            .as_ref()
            .map(|observed| observed.turns.as_slice())
            .unwrap_or_default();
        let mut failures = Vec::new();
        let id = self.id.as_str();
        let after = &self.after;
        if let Some(expected) = &after.turns {
            let actual: Vec<TurnRow> = turns.iter().map(turn_row).collect();
            compare(&mut failures, (id, "turns"), expected, &actual);
        }
        if let Some(expected) = &after.doors {
            self.check_doors(&mut failures, expected, (&actors, turns));
        }
        let started: Vec<usize> = turns
            .iter()
            .filter(|turn| turn.shake().is_some())
            .map(|turn| turn.at.index())
            .collect();
        if let Some(expected) = &after.started {
            compare(&mut failures, (id, "started"), expected, &started);
        }
        let blocking: Option<Vec<Hitbox>> = after
            .blocking
            .as_ref()
            .map(|rows| rows.iter().map(BoxRow::hitbox).collect());
        if let Some(expected) = &blocking {
            compare(&mut failures, (id, "blocking asked"), expected, &asked);
        }
        if let (Some(expected), Some(observed)) = (&blocking, &frame) {
            compare(
                &mut failures,
                (id, "blocking"),
                expected,
                &observed.blocking,
            );
        }
        self.check_frame(&mut failures, frame.as_ref(), &start);
        if let Some(expected) = &after.actors {
            compare(
                &mut failures,
                (id, "actors"),
                expected,
                &actor_names(&actors),
            );
        }
        failures
    }

    fn check_doors(
        &self,
        failures: &mut Vec<String>,
        expected: &[DoorLeftRow],
        (actors, turns): (&StationActors, &[ActorTurn]),
    ) {
        let doors: Vec<(Slot, CeresDoor)> = actors
            .occupied()
            .filter_map(|(at, actor)| match actor {
                StationActor::Room(RoomActor::Door(door)) => Some((at, *door)),
                StationActor::Room(RoomActor::Vent(_) | RoomActor::MountedVent(_))
                | StationActor::Head(_) => None,
            })
            .collect();
        let id = self.id.as_str();
        compare(failures, (id, "doors"), &expected.len(), &doors.len());
        for ((at, door), row) in doors.iter().zip(expected) {
            let turn = turns.iter().find(|turn| turn.at == *at);
            let field = format!("door {}", at.ordinal());
            let (phase, step) =
                phase_row(door.presentation(&door_fixture::reference()).unwrap().phase);
            let wait = door.cursor.hold.get();
            compare(
                failures,
                (id, &field),
                &(row.phase, row.step, row.wait),
                &(phase, step, wait),
            );
            let read = row.read.and_then(|_| match turn?.action {
                ActorAction::Door {
                    shake_frames_left, ..
                } => Some(shake_frames_left),
                ActorAction::Ridley { .. }
                | ActorAction::Warning { .. }
                | ActorAction::Overlay { .. }
                | ActorAction::Vent(_) => None,
            });
            compare(failures, (id, &format!("{field} read")), &row.read, &read);
            let shake = turn.and_then(ActorTurn::shake).map(size_row);
            compare(
                failures,
                (id, &format!("{field} shake")),
                &row.shake,
                &shake,
            );
        }
    }

    fn check_progress(&self, failures: &mut Vec<String>, progress: StationProgress, random: u16) {
        let id = self.id.as_str();
        let after = &self.after;
        if let Some(expected) = after.stage {
            compare(failures, (id, "stage"), &stage(expected), &progress.stage);
        }
        if let Some(expected) = after.ridley_outcome {
            compare(
                failures,
                (id, "ridley_outcome"),
                &expected,
                &progress.ridley,
            );
        }
        if let Some(expected) = after.random {
            compare(failures, (id, "random"), &expected, &random);
        }
    }

    fn check_frame(
        &self,
        failures: &mut Vec<String>,
        frame: Option<&ActorsFrame>,
        start: &FrameStart,
    ) {
        let Some(observed) = frame else {
            self.check_progress(failures, start.progress, start.random);
            return;
        };
        self.check_progress(failures, observed.progress, observed.random);
        let id = self.id.as_str();
        let after = &self.after;
        let shake = after.shake.map(|row| ShakeUnderWay {
            start: shake_start(row),
            by: slot(row.by.expect("the shake under way names who started it")),
        });
        compare(failures, (id, "shake"), &shake, &observed.shake);
        let hit = after.hit.as_ref().map(|row| FrameHit {
            hit: Hit {
                side: side(row.side),
                push: PushFrames::new(row.push).expect("a push of at most 45 frames"),
            },
            worth: row.worth,
            by: slot(row.by),
        });
        compare(failures, (id, "hit"), &hit, &observed.hit);
        compare(failures, (id, "goal"), &after.goal, &observed.goal);
        let colours: Vec<ShownColours> = after
            .colours
            .iter()
            .flatten()
            .map(|&name| shown(name))
            .collect();
        compare(
            failures,
            (id, "colours"),
            &colours,
            &observed.colours().cloned().collect(),
        );
        let flyby = after.flyby.map(flyby_requests);
        compare(failures, (id, "flyby"), &flyby, &observed.flyby);
    }
}

impl RoomsVector {
    fn check(&self) -> Vec<String> {
        let mut actors = station_actors(self.actors.iter().copied().map(named_actor));
        let mut progress = StationProgress {
            stage: stage(self.stage.unwrap_or_default()),
            ridley: self.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated),
        };
        actors.leave();
        if let Some(next) = &self.next {
            let placed = station_actors(next.iter().copied().map(named_actor));
            progress = actors.arrive(placed, self.placing_stage.map(stage), progress);
        }
        let mut failures = Vec::new();
        let id = self.id.as_str();
        compare(
            &mut failures,
            (id, "actors"),
            &self.after.actors,
            &actor_names(&actors),
        );
        if let Some(expected) = self.after.stage {
            compare(
                &mut failures,
                (id, "stage"),
                &stage(expected),
                &progress.stage,
            );
        }
        if let Some(expected) = self.after.ridley_outcome {
            compare(
                &mut failures,
                (id, "ridley_outcome"),
                &expected,
                &progress.ridley,
            );
        }
        failures
    }
}

#[test]
fn the_actors_list_saves_and_restores() {
    let actors = StationActors::new(vec![
        named_actor(ActorName::Ridley),
        named_actor(ActorName::Door),
        named_actor(ActorName::Vent),
    ])
    .expect("an admitted roster");
    let saved = toml::to_string(&actors).unwrap();
    assert_eq!(toml::from_str::<StationActors>(&saved).unwrap(), actors);
}

#[test]
fn the_door_program_carries_and_restores_its_presentations() {
    let vectors = vector_file().door_program;
    assert_eq!(vectors.len(), 17);
    for vector in vectors {
        assert!(
            !vector.entries.is_empty(),
            "{}: a vector names its entries",
            vector.id
        );
        vector.source.check(|| vector.check());
    }
}

#[test]
fn restored_station_turns_offer_effects_in_order() {
    let vectors = vector_file().station_effect_turn;
    assert_eq!(vectors.len(), 3);
    let content = ridley_content(&stand_in_content());
    let doors = door_fixture::reference();
    let _ = vector_file::check_cases(
        vectors
            .iter()
            .map(|vector| vector.source.check(|| vector.check(&content, &doors))),
    )
    .expect("every vector case passes");
}

#[test]
fn ridley_picture_program_traces_survive_restore() {
    let vectors = vector_file().ridley_picture_program;
    assert_eq!(vectors.len(), 14);
    let content = ridley_content(&stand_in_content());
    let doors = door_fixture::reference();
    let rules = Rules::default();
    for vector in vectors {
        vector
            .source
            .check(|| vector.check(&content, &doors, &rules));
    }
}

#[test]
fn legacy_figure_observations_round_trip_against_authored_holds() {
    let pictures = ridley_fixture::pictures();
    let program = pictures.program(PictureProgramKind::Roar);
    for (figure, runs) in [(1, Some(1)), (3, Some(96)), (5, None)] {
        let progress = program.progress_at_figure(figure, runs).unwrap();
        assert_eq!(program.figure_runs(progress), Some((figure, runs)));
    }
    for (figure, runs) in [
        (0, Some(1)),
        (1, None),
        (1, Some(0)),
        (1, Some(7)),
        (5, Some(1)),
        (6, None),
    ] {
        assert_eq!(program.progress_at_figure(figure, runs), None);
    }
}

#[test]
fn restored_picture_owns_its_look_and_refuses_a_legacy_look() {
    support::ridley_picture_program::check_look_ownership(ridley_content(&stand_in_content()));
}

#[test]
fn the_held_baby_program_carries_and_restores_its_shows() {
    let vectors = vector_file().ridley_baby_program;
    assert_eq!(vectors.len(), 8);
    let content = ridley_content(&stand_in_content());
    let doors = door_fixture::reference();
    let rules = Rules::default();
    for vector in vectors {
        vector
            .source
            .check(|| vector.check(&content, &doors, &rules));
    }
}

#[test]
fn legacy_baby_observations_support_the_longest_authored_hold() {
    support::ridley_baby_program::check_longest_hold();
}

#[test]
fn steam_program_carries_and_restores_its_shows() {
    let vectors = vector_file().steam_program;
    assert_eq!(vectors.len(), 9);
    for vector in vectors {
        vector.source.check(|| vector.check());
    }
}

#[test]
fn elevator_pad_program_carries_and_restores_its_shows() {
    let vectors = vector_file().elevator_pad_program;
    assert_eq!(vectors.len(), 7);
    for vector in vectors {
        vector.source.check(|| vector.check());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RidleyPresence {
    Absent,
    Present,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum BossMark {
    Unmarked,
    CeresRidley,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlacementMusic {
    Unchanged,
    Silence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlacementShake {
    Continues,
    Stops,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlacementStage {
    Unchanged,
    Calm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlacementColours {
    Unchanged,
    Applied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum BabyAudio {
    Quiet,
    Cries,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ContactBody {
    Untouchable,
    Touchable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Motion {
    Still,
    Moving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Roaring {
    Quiet,
    Roaring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum BodyFadeMusic {
    Quiet,
    Theme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RoarAudio {
    Quiet,
    Roars,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum TailAudio {
    Quiet,
    Swish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
enum PlacementVisit {
    #[default]
    Turn,
    Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PadHold {
    Free,
    Holds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
enum DoorAudio {
    #[default]
    Quiet,
    Opening,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum WarningWork {
    Held,
    Playing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum WarningPassage {
    Clear,
    Through,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
enum PictureTakeoff {
    #[default]
    Ordinary,
    Takeoff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum StationWork {
    Held,
    Runs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum WallPlacement {
    Unchanged,
    Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum EscapeStart {
    Unchanged,
    Starts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RumbleBurstOffer {
    Quiet,
    Bursts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum FlybyPush {
    Unchanged,
    Push,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ActorHit {
    Clear,
    Hit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum WarningHandoff {
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Admission {
    Admitted,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ProgramAdvance {
    Advanced,
    Skipped,
}
