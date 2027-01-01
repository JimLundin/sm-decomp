#![cfg(test)]
mod visits;

mod door_fixture;
mod door_vectors;
mod encounter;
mod pad_fixture;
mod ridley_fixture;
#[cfg(test)]
mod support;
mod vent_fixture;

use actors::bosses::ridley::waking::RemainingTurns;
use std::cmp::Ordering;

use crate::door_vectors::{DoorProgramVector, MovementContactRow, PowerContactRow};
use crate::support::elevator_pad_program::{PadProgramVector, SavedPad};
use crate::support::fade::FadeStepsVector;
use crate::support::figure_vectors::{
    FigureColourVector, FigureVector, MultipartVector, PuffRow, puff_figures,
};
use crate::support::picture::PictureVector;
use crate::support::population::PopulationVector;
use crate::support::ridley_baby_program::{
    BabyProgramVector, BabyRoutineName, BabyRoutinePosition, SavedBaby,
};
use crate::support::ridley_picture_program::{
    PictureProgramVector, ROAR_SETTLED, RidleyPhaseName, ShowRow,
};
use crate::support::shaft::{
    MountedVentVector, OverlayVector, ProjectionVector, ReachVector, RotationVector,
};
use crate::support::shaft_overlay_program::OverlayProgramVector;
use crate::support::source::Source;
use crate::support::station_effect_turn::StationEffectVector;
use crate::support::steam_program::SteamProgramVector;
use crate::support::warning::program::ProgramVector;
use crate::support::warning::{
    EnglishCellRow, ScheduleVector, WarningEffectsRow, WarningLanguage, WarningReference,
    WarningRow,
};
use core::num;
use core::num::Wrapping;

use sound::{CueId, EffectOffer, MusicChange, MusicRequest, MusicTrack, SoundGroup};

const RIDLEY_PLACED_MUSIC: MusicRequest = MusicRequest::stop();
const BODY_FADE_THEME: MusicRequest =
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
use actors::bosses::ridley::getaway::progress::{
    FlybyBabyBeat, FlybyBeats, FlybyProgress, FlybyTurn, FlybyWingBeat, GetawayState, Push,
};
use actors::bosses::ridley::getaway::{GetawayBackdrop, GetawayContent};
use actors::bosses::ridley::outcome::{CeresDefeat, RidleyOutcome};
use actors::bosses::ridley::phase::{Attack, FlightPhase, RidleyPassage, RidleyPhase};
use actors::bosses::ridley::picture_program::{FigureRuns, PictureProgramKind};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::tail::TailCurl;
use actors::bosses::ridley::tail::flight::{
    FlightTail, LagCount, SwingLag, SwingPace, SwingWay, SwishRuns, TAIL_SEGMENTS, TailAngle,
    TailLength, TailMark, TailSegment, TailStretch, TailSwing,
};
use actors::bosses::ridley::wait::{RidleyWait, WakeWait};
use actors::bosses::ridley::waking::{Fades, RidleyContent};
use actors::bosses::ridley::{
    CeresRidley, RidleyPlacing, RidleyRun, RidleySolidity, RidleyVisibility,
};
use actors::door::figure::Figure;
use actors::door::phase::{Phase, Quarter};
use actors::door::{
    CeresDoor, DoorKind, DoorProgram, DoorVariant, RidleyDraw, Solidity, Visibility,
};
use actors::passage_fade::FadeSteps;
use actors::population::contact::SamusTarget;
use actors::population::inputs::GameFrames;
use actors::population::inputs::Inputs;
use actors::population::roster::{
    ActorAction, ActorTurn, ActorsFrame, DoorRules, FlybyRequests, FrameHit, FrameStart, HeadActor,
    PlacedWalls, RoomActor, SamusPresence, ShakeUnderWay, ShownColours, StationActor,
    StationActors, StationProgress, StationTurn,
};
use actors::population::rules::Rules;
use actors::population::stage::{
    ColourSet, DoorColours, DoorOwner, Shake, ShakeLayers, ShakeMotion, ShakeStart, Stage,
};
use actors::shaft::lights::{Lights, LightsInputs};
use actors::shaft::look::AlternatingLook;
use actors::shaft::overlay::{OverlayTurn, place_shaft_overlay};
use actors::shaft::pad::wait::PadWait;
use actors::shaft::pad::{
    Cover, PadAndCover, PadCoverFigures, PadCoverStep, PadFigure, PadProgram,
};
use actors::slots::Slot;
use actors::vent::VentTurn;
use actors::vent::program::{VentPicture, VentPrograms};
use actors::vent::puff::{PuffFigure, VentFacing};
use actors::vent::{FirstPuffWait, RanVents, Vent, VentContent, VentPhase, VentSetup, run_vents};
use actors::warning::WarningTurnMode;
use actors::warning::state::WarningState;
use enum_map::{Enum, EnumMap};
use render::{Colour, SeenColours};
use serde::Deserialize;
use types::program::Frames;
use types::quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize};
use types::{Hit, Hitbox, Pair, Parts, Picture, PushFrames, Px, Side};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    encounter_restore: Vec<encounter::Restore>,
    encounter_rejections: Vec<encounter::Rejections>,
    encounter_restore_rejections: Vec<encounter::BadRestore>,
    encounter_progress: Vec<encounter::Progress>,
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
    elevator_pad_program: Vec<PadProgramVector>,
}

impl VectorFile {
    fn check_tilting_room(&self) {
        assert_eq!(self.shaft_overlay.len(), 10);
        assert_eq!(self.shaft_overlay_program.len(), 7);
        assert_eq!(self.shaft_rotation.len(), 6);
        assert_eq!(self.shaft_reach.len(), 10);
        assert_eq!(self.shaft_vent_projection.len(), 3);
        assert_eq!(self.mounted_vent_turn.len(), 6);
        let _ = vector_file::for_each_case(&self.shaft_overlay, OverlayVector::check)
            .expect("the vector suite contains cases");
        let _ =
            vector_file::for_each_case(&self.shaft_overlay_program, OverlayProgramVector::check)
                .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.shaft_rotation, RotationVector::check)
            .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.shaft_reach, ReachVector::check)
            .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.shaft_vent_projection, ProjectionVector::check)
            .expect("the vector suite contains cases");
        let _ = vector_file::for_each_case(&self.mounted_vent_turn, MountedVentVector::check)
            .expect("the vector suite contains cases");
    }

    fn later_cases(&self) -> Vec<Option<String>> {
        assert_eq!(self.figure_contact.len(), 3);
        let _ = vector_file::for_each_case(&self.figure_contact, FigureVector::check)
            .expect("the vector suite contains cases");
        assert_eq!(self.multipart_picture.len(), 2);
        let _ = vector_file::for_each_case(&self.multipart_picture, MultipartVector::check)
            .expect("the vector suite contains cases");
        assert_eq!(self.figure_colour.len(), 1);
        let _ = vector_file::for_each_case(&self.figure_colour, FigureColourVector::check)
            .expect("the vector suite contains cases");
        assert_eq!(self.ridley_picture.len(), 41);
        assert_eq!(self.fade_steps.len(), 7);
        assert_eq!(self.warning_schedule.len(), 5);
        self.ridley_picture
            .iter()
            .map(PictureVector::check)
            .chain(self.fade_steps.iter().map(FadeStepsVector::check))
            .chain(self.warning_schedule.iter().map(ScheduleVector::check))
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    source: Option<String>,
    door_visits: Option<visits::Case>,
    placement: Option<support::population::Placement>,
    encounter: Option<encounter::Sequence>,
    id: String,
    placing: Option<PlacementVisit>,
    entries: Vec<String>,
    #[serde(default)]
    rules: RulesRow,
    random: Option<u16>,
    ridley_outcome: Option<RidleyOutcome>,
    door: Option<DoorRow>,
    before: Option<PhaseRow>,
    samus: Option<SamusField>,
    stage: Option<Stage>,
    shaking: Option<u16>,
    after: Option<After>,
    ridley_placing: Option<PlacementVisit>,
    ridley: Option<RidleyRow>,
    baby: Option<SavedBaby>,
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
    art: Option<Vec<Vec<support::warning::Art>>>,
    text: Option<Vec<EnglishCellRow>>,
    arrival: Option<[u16; 2]>,
    pad: Option<SavedPad>,
    cover: Option<[u16; 2]>,
    samus_y: Option<u16>,
    samus_fraction: Option<u16>,
    shaft_after: Option<ShaftAfter>,
    lights: Option<LightsRow>,
    lights_after: Option<LightsAfter>,
    steam_placing: Option<PlacementVisit>,
    vent: Option<VentPlaceRow>,
    vents: Option<Vec<VentRow>>,
    camera: Option<[u16; 2]>,
    vents_after: Option<Vec<VentAfter>>,
    puff_figures: Option<Vec<PuffRow>>,
    hit: Option<HitRow>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum SamusField {
    Door([Px; 2]),
    Hitter(SamusRow),
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct SamusRow {
    position: [u16; 2],
    body: [u16; 2],
    protection: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expectation {
    Door,
    Pad,
    Light,
    Actor,
    Ridley,
    Steam,
    Shared,
}

impl Vector {
    fn expectations_among(&self, kinds: &[Expectation]) -> Vec<Expectation> {
        self.room_expectations()
            .into_iter()
            .chain(self.boss_expectations())
            .flatten()
            .filter(|kind| kinds.contains(kind))
            .collect()
    }

    const fn room_expectations(&self) -> [Option<Expectation>; 4] {
        [
            if self.has_door_expectations() {
                Some(Expectation::Door)
            } else {
                None
            },
            if self.has_pad_expectations() {
                Some(Expectation::Pad)
            } else {
                None
            },
            if self.has_light_expectations() {
                Some(Expectation::Light)
            } else {
                None
            },
            if self.has_actor_expectations() {
                Some(Expectation::Actor)
            } else {
                None
            },
        ]
    }

    const fn boss_expectations(&self) -> [Option<Expectation>; 3] {
        [
            if self.has_ridley_expectations() {
                Some(Expectation::Ridley)
            } else {
                None
            },
            if self.has_steam_expectations() {
                Some(Expectation::Steam)
            } else {
                None
            },
            if self.has_shared_expectations() {
                Some(Expectation::Shared)
            } else {
                None
            },
        ]
    }

    const fn has_door_expectations(&self) -> bool {
        self.door.is_some()
            || self.before.is_some()
            || matches!(self.samus, Some(SamusField::Door(_)))
            || self.stage.is_some()
            || self.shaking.is_some()
            || self.after.is_some()
    }

    const fn has_ridley_expectations(&self) -> bool {
        self.has_actor_expectations() || matches!(self.samus, Some(SamusField::Hitter(_)))
    }

    const fn has_actor_expectations(&self) -> bool {
        matches!(self.ridley_placing, Some(PlacementVisit::Place))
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

    const fn has_steam_expectations(&self) -> bool {
        matches!(self.steam_placing, Some(PlacementVisit::Place))
            || self.vent.is_some()
            || self.vents.is_some()
            || self.camera.is_some()
            || self.vents_after.is_some()
            || self.puff_figures.is_some()
            || self.hit.is_some()
    }

    fn has_tail_expectation(&self) -> bool {
        self.ridley_after
            .as_ref()
            .and_then(|after| after.curl)
            .is_some()
    }

    const fn has_flight_fields(&self) -> bool {
        self.energy.is_some() || self.hits_taken.is_some()
    }

    fn fight(&self) -> Fight {
        assert_eq!(
            self.has_flight_fields(),
            self.energy.is_some() && self.hits_taken.is_some(),
            "{}: the part-4c-1a vectors alone name her energy and his hits taken",
            self.id
        );
        Fight {
            samus_energy: self.energy.unwrap_or(0),
            hits_taken: self.hits_taken.unwrap_or(0),
        }
    }

    fn door_samus(&self) -> Option<&[Px; 2]> {
        match &self.samus {
            Some(SamusField::Door(samus)) => Some(samus),
            Some(SamusField::Hitter(_)) | None => None,
        }
    }

    fn hitter_samus(&self) -> Option<SamusTarget> {
        match &self.samus {
            Some(SamusField::Hitter(row)) => Some(SamusTarget {
                position: point(row.position),
                body: point(row.body),
                protection: row.protection,
            }),
            Some(SamusField::Door(_)) | None => None,
        }
    }

    const fn has_shared_expectations(&self) -> bool {
        self.random.is_some() || self.ridley_outcome.is_some()
    }

    fn random(&self) -> u16 {
        self.random.unwrap_or_default()
    }

    const fn has_pad_expectations(&self) -> bool {
        !matches!(
            (
                &self.arrival,
                &self.pad,
                &self.cover,
                &self.samus_y,
                &self.samus_fraction,
                &self.shaft_after
            ),
            (None, None, None, None, None, None)
        )
    }

    const fn has_light_expectations(&self) -> bool {
        self.lights.is_some() || self.lights_after.is_some()
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ShaftAfter {
    samus_y: u16,
    #[serde(default)]
    samus_fraction: u16,
    held: PadHold,
    pad: Option<SavedPad>,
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
    stage: Option<Stage>,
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
    trigger: Option<actors::population::encounter::WarningTrigger>,
    slot: Option<u8>,
    replacement_timing: Option<actors::population::encounter::WarningTimingChoice>,
    successor: Option<String>,
    music: Option<actors::population::encounter::WarningMusic>,
    countdown_seconds: Option<encounter::SecondsRow>,
    progress_key: Option<support::population::ProgressKey>,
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
    facing: Side,
    position: [Px; 2],
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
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
    sound: DoorAudio,
    shake: Option<ShakeRow>,
    movement_contact: Option<MovementContactRow>,
    power_contact: Option<PowerContactRow>,
    colours: Option<ColoursName>,
    over: Option<DoorOwner>,
    ridley_draw: RidleyDraw,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct SizeRow {
    pixels: QuakeSize,
    frames: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct ShakeRow {
    pixels: QuakeSize,
    frames: u16,
    layers: LayersName,
}

#[derive(Deserialize, Debug, PartialEq, Eq, Clone, Copy)]
enum LayersName {
    Back,
    Whole,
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

fn quarter(n: Option<u8>) -> Quarter {
    let number = n.expect("an opening or a closing names its step");
    let quarter = match number {
        1 => Some(Quarter::First),
        2 => Some(Quarter::Second),
        3 => Some(Quarter::Third),
        4 => Some(Quarter::Fourth),
        _ => None,
    };
    assert_ne!(quarter, None, "step {number} is not 1 to 4");
    quarter.unwrap()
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

fn phase_row(shown: Phase, wait: u16) -> PhaseRow {
    let row = |phase, step| PhaseRow { phase, step, wait };
    match shown {
        Phase::Closed => row(PhaseName::Closed, None),
        Phase::Closing(quarter) => row(PhaseName::Closing, Some(step(quarter))),
        Phase::Lingering => row(PhaseName::Lingering, None),
        Phase::Locked => row(PhaseName::Locked, None),
        Phase::Open => row(PhaseName::Open, None),
        Phase::Opening(quarter) => row(PhaseName::Opening, Some(step(quarter))),
        Phase::Placed => row(PhaseName::Placed, None),
        Phase::Slammed => row(PhaseName::Slammed, None),
        Phase::Slamming(quarter) => row(PhaseName::Slamming, Some(step(quarter))),
        Phase::Standing => row(PhaseName::Standing, None),
        Phase::Starting => row(PhaseName::Starting, None),
        Phase::Unseen => row(PhaseName::Unseen, None),
        Phase::Wall => row(PhaseName::Wall, None),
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

#[test]
fn door_rules_reject_each_invalid_shake_before_selection() {
    for setting in ["small", "strong"] {
        for pixels in [0, 4, 256] {
            let input = format!("{setting} = {{ pixels = {pixels}, frames = 4 }}");
            assert!(toml::from_str::<RulesRow>(&input).is_err(), "{input}");
        }
    }
}

fn rules(row: &RulesRow) -> Rules {
    let reference = Rules::default();
    let Rules {
        reach,
        small,
        strong,
        floor,
        pad_wait: reference_wait,
        ..
    } = reference;
    Rules {
        reach: row.reach.unwrap_or(reach),
        strong_below: row.strong_below.unwrap_or(reference.strong_below),
        tail_reach: row.tail_reach.unwrap_or(reference.tail_reach),
        poll: row.poll.map(wait).or(reference.poll),
        hold: row.hold.map(wait).or(reference.hold),
        small: row.small.map(shake).unwrap_or(small),
        strong: row.strong.map(shake).unwrap_or(strong),
        pad_wait: row.wait.map(pad_wait).unwrap_or(reference_wait),
        floor: row.floor.map(Wrapping).unwrap_or(floor),
        rhythm: match row.rhythm {
            Some(frames) => num::NonZeroU16::new(frames).expect("a rhythm is at least 1 frame"),
            None => reference.rhythm,
        },
        slam: row.slam.map(wait).or(reference.slam),
        wake: match row.wake {
            Some(frames) => WakeWait::new(frames).expect("a wake is 1 to 32,768 frames"),
            None => reference.wake,
        },
        pace: match row.pace {
            Some(runs) => num::NonZeroU8::new(runs).expect("a pace is 1 to 255 runs"),
            None => reference.pace,
        },
        steam_rest: match row.steam_rest {
            Some(runs) => num::NonZeroU8::new(runs).expect("a rest is 1 to 255 runs"),
            None => reference.steam_rest,
        },
        ..reference
    }
}

fn door_variant(kind: DoorKind, facing: Side) -> DoorVariant {
    match (kind, facing) {
        (DoorKind::Door, direction) => Some(DoorVariant::ordinary(direction)),
        (DoorKind::GetawayWall, direction) => Some(DoorVariant::wall(direction)),
        (DoorKind::RidleyDoor, Side::Right) => Some(DoorVariant::RidleyDoor),
        (DoorKind::ShaftDoor, Side::Left) => Some(DoorVariant::ShaftDoor),
        _ => None,
    }
    .expect("the shaft and Ridley doors have fixed facings")
}

fn door(row: &DoorRow, before: &PhaseRow) -> CeresDoor {
    door_vectors::restored(
        &door_fixture::reference(),
        door_vectors::DoorRestore {
            variant: door_variant(row.kind, row.facing),
            position: position(row.position),
            phase: phase(before.phase, before.step),
            hold: wait(before.wait),
        },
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
    match sounds {
        &[offer] => {
            let result = support::effects::resolve(offer, CueId::Door);
            assert_eq!(
                (result.queue, result.allowance.cues()),
                (SoundGroup::Contact, 6)
            );
        }
        _ => assert_eq!(sounds.len(), 0, "unexpected additional Door offers"),
    }
    let PhaseRow { phase, step, wait } = phase_row(show.phase, door.cursor.hold.get());
    After {
        phase,
        step,
        wait,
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
    vector.stage.unwrap_or(Stage::Calm)
}

fn placed(vector: &Vector) -> After {
    assert_eq!(vector.before, None, "a door vector names no phase");
    assert_eq!(vector.samus, None, "a door vector names no Samus");
    assert_eq!(vector.random, None, "a door vector names no random number");
    assert_eq!(
        vector.ridley_outcome, None,
        "a door vector names no Ridley outcome"
    );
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
    let &samus = vector.door_samus().expect("a run reads where she was");
    let inputs = Inputs {
        samus: position(samus),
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

fn check_door(vector: &Vector, &expected: &After) -> Option<String> {
    assert_eq!(
        vector.expectations_among(&[
            Expectation::Pad,
            Expectation::Light,
            Expectation::Ridley,
            Expectation::Steam,
        ]),
        []
    );
    match vector.placing {
        Some(PlacementVisit::Place) => {
            let expected_after = After {
                over: Some(expected.over.unwrap_or(DoorOwner::Doors)),
                ..expected
            };
            door_mismatch(vector, placed(vector), expected_after)
        }
        None | Some(PlacementVisit::Turn) => door_mismatch(vector, run(vector), expected),
    }
}

fn door_mismatch(vector: &Vector, actual: After, wanted: After) -> Option<String> {
    if actual == wanted {
        None
    } else {
        Some(format!(
            "{}: expected {wanted:?}, got {actual:?}",
            vector.id
        ))
    }
}

const ROOM_ORIGIN: Pair<Px> = point([0, 0]);

const fn point([x, y]: [u16; 2]) -> Pair<Px> {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

const fn point_row(
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }: Pair<Px>,
) -> [u16; 2] {
    [x, y]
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

const fn pad_figure_row(figure: PadFigure) -> PadFigureRow {
    PadFigureRow {
        look: figure.look,
        position: point_row(figure.position),
    }
}

fn drawn_row(figures: PadCoverFigures) -> DrawnRow {
    DrawnRow {
        pad: figures.pad.map(pad_figure_row),
        cover: figures.cover.map(point_row),
    }
}

fn restore_elevator(vector: &Vector, program: &PadProgram) -> PadAndCover {
    PadAndCover {
        pad: vector.pad.as_ref().map(|row| row.restore(program)),
        cover: vector.cover.map(|position| Cover {
            position: point(position),
        }),
    }
}

fn pad_step(vector: &Vector, program: &PadProgram) -> PadCoverStep {
    let rules = rules(&vector.rules);
    if matches!(vector.placing, Some(PlacementVisit::Place)) {
        assert_eq!(vector.pad, None, "a placing names no saved pad");
        assert_eq!(vector.cover, None, "a placing names no cover");
        assert_eq!(vector.samus_y, None, "a placing names no height");
        assert_eq!(
            vector.samus_fraction, None,
            "vector.samus_fraction must be None"
        );
        let arrival = vector.arrival.expect("a placing names the arrival");
        PadAndCover::arrival(point(arrival), &rules)
    } else {
        assert_eq!(vector.arrival, None, "vector.arrival must be None");
        let samus_y = vector.samus_y.expect("a run reads her height");
        let samus_height = types::fixed(Wrapping(samus_y), vector.samus_fraction.unwrap_or(0));
        restore_elevator(vector, program).run(samus_height, &rules, program)
    }
}

fn check_pad(vector: &Vector, expected: &ShaftAfter) -> Option<String> {
    assert_eq!(
        vector.expectations_among(&[
            Expectation::Door,
            Expectation::Light,
            Expectation::Ridley,
            Expectation::Steam,
            Expectation::Shared,
        ]),
        []
    );
    let program = pad_fixture::reference();
    let step = pad_step(vector, &program);
    let state = step.pad_cover;
    let Wrapping(samus_y) = step.samus_y.pixel();
    let actual = ShaftAfter {
        samus_y,
        samus_fraction: step.samus_y.sub(),
        held: if state.is_holding_samus() {
            PadHold::Holds
        } else {
            PadHold::Free
        },
        pad: state.pad.map(|pad| SavedPad::observed(pad, &program)),
        cover: state.cover.map(|cover| point_row(cover.position)),
        drawn: expected.drawn.as_ref().map(|_| drawn_row(step.figures)),
    };
    if &actual == expected {
        None
    } else {
        Some(format!(
            "{}: expected {expected:?}, got {actual:?}",
            vector.id
        ))
    }
}

fn beacon() -> render::colour_effects::ColourEffect<render::ColourBand> {
    render::colour_effects::ColourEffect::samples(
        render::ColourBand::within_set(render::ActorOwner(7), 9, 6).unwrap(),
        std::iter::repeat_n(Vec::from([Colour::BLACK; 6]), 8),
        render::colour_effects::Ending::Repeat,
    )
    .unwrap()
}

fn lights_inputs<'a>(
    row: &LightsRow,
    beacon: &'a render::colour_effects::ColourEffect<render::ColourBand>,
) -> LightsInputs<'a> {
    LightsInputs {
        beacon,
        finished_frames: row.count,
        fade_steps_taken: FadeSteps::new(row.fade_steps.unwrap_or(0))
            .expect("a fade takes 0 to 14 steps"),
        stage: row.stage.unwrap_or(Stage::Calm),
    }
}

fn check_lights(vector: &Vector, expected: &LightsAfter) -> Option<String> {
    assert_eq!(
        vector.expectations_among(&[
            Expectation::Door,
            Expectation::Pad,
            Expectation::Ridley,
            Expectation::Steam,
            Expectation::Shared,
        ]),
        []
    );
    assert_ne!(vector.placing, Some(PlacementVisit::Place));
    let row = vector
        .lights
        .as_ref()
        .expect("a lights vector names its lights");
    let lights = Lights::step(lights_inputs(row, &beacon()), &rules(&vector.rules));
    let actual = LightsAfter {
        step: lights
            .beacon
            .map(|types::program::StepIndex(step)| u16::try_from(step).unwrap()),
        platform: lights.platform.map(look_turn_name),
    };
    if &actual == expected {
        None
    } else {
        Some(format!(
            "{}: expected {expected:?}, got {actual:?}",
            vector.id
        ))
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct RidleyRow {
    phase: RidleyPhaseName,
    wait: Option<u16>,
    steps: Option<u16>,
    sets: Option<u16>,
    runs: Option<u8>,
    show: Option<ShowRow>,
    look: Option<RidleyLookName>,
    position: [u16; 2],
    curl: Option<u8>,
    fraction: Option<[u8; 2]>,
    speed: Option<[i16; 2]>,
    hover_runs: Option<u8>,
    coast_runs: Option<u8>,
}

impl RidleyRow {
    fn fraction_pair(&self) -> Pair<u8> {
        let [x, y] = self.fraction.unwrap_or_default();
        Pair { x, y }
    }

    const fn cells(&self) -> PhaseCells {
        PhaseCells {
            wait: self.wait,
            steps: self.steps,
            sets: self.sets,
            runs: self.runs,
            figure: None,
            figure_runs: None,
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

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ContentRow {
    eye_steps: Vec<u16>,
    body_sets: u16,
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
    walls: Option<[Side; 2]>,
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
            tangible: Some(if ridley.phase.is_tangible() {
                ContactBody::Touchable
            } else {
                ContactBody::Untouchable
            }),
            moving: Some(if ridley.phase.is_moving() {
                Motion::Moving
            } else {
                Motion::Still
            }),
            roaring: Some(if ridley.is_roaring(content) {
                Roaring::Roaring
            } else {
                Roaring::Quiet
            }),
            music: Some(if run.music.as_ref() == Some(&BODY_FADE_THEME) {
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
    pixels: QuakeSize,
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
    side: Side,
    push: u8,
    worth: Option<u16>,
}

const fn hit_row(hit: Hit) -> HitRow {
    HitRow {
        side: hit.side,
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

#[derive(Clone, Copy)]
struct ObservedFigure {
    index: u8,
    runs: Option<u8>,
}

fn observed_figure(
    ridley: &CeresRidley,
    program: PictureProgramKind,
    content: &RidleyContent,
) -> Option<ObservedFigure> {
    let picture = ridley
        .picture
        .filter(|picture| picture.program == program)?;
    let FigureRuns { figure, runs } = content
        .picture_program(program)
        .figure_runs(picture.progress)
        .unwrap();
    Some(ObservedFigure {
        index: figure.try_into().unwrap(),
        runs: runs.map(|count| count.try_into().unwrap()),
    })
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
                .and_then(RemainingTurns::new)
                .expect("coast runs are 0 to 63"),
        ),
        RidleyPhaseName::Fireballs => RidleyPhase::Attacking(Attack::Fireballs),
        RidleyPhaseName::TakingOff => RidleyPhase::InFlight(FlightPhase::TakingOff),
        RidleyPhaseName::Holding => RidleyPhase::Holding,
        RidleyPhaseName::Hovering => RidleyPhase::InFlight(FlightPhase::Hovering),
        RidleyPhaseName::Lunge => RidleyPhase::Attacking(Attack::Lunge),
        RidleyPhaseName::ReadyToRoar => RidleyPhase::ReadyToRoar {
            wait: RemainingTurns::new(runs_left(cells.wait)).expect("ready's wait is 0 to 4"),
        },
        RidleyPhaseName::Retreating => RidleyPhase::Retreating,
        RidleyPhaseName::Rising => RidleyPhase::InFlight(FlightPhase::Rising),
        RidleyPhaseName::Roaring => RidleyPhase::Roaring {
            wait: RemainingTurns::new(runs_left(cells.wait)).expect("the roar's wait is 0 to 252"),
        },
        RidleyPhaseName::Slowing => RidleyPhase::InFlight(FlightPhase::Slowing),
        RidleyPhaseName::Swoop => RidleyPhase::Attacking(Attack::Swoop),
        RidleyPhaseName::Waiting => waiting_phase(&cells),
    }
}

fn waiting_phase(cells: &PhaseCells) -> RidleyPhase {
    RidleyPhase::Waiting {
        wait: cells
            .wait
            .and_then(RidleyWait::new)
            .expect("his wait is 0 to 32,767"),
    }
}

struct RidleyPhaseRow {
    phase: RidleyPhaseName,
    cells: PhaseCells,
}

fn ridley_phase_row(phase: RidleyPhase) -> RidleyPhaseRow {
    RidleyPhaseRow {
        phase: ridley_phase_name(phase),
        cells: ridley_phase_cells(phase),
    }
}

fn ridley_phase_name(phase: RidleyPhase) -> RidleyPhaseName {
    room_phase_name(phase).expect("the flyby has its own result row")
}

fn room_phase_name(phase: RidleyPhase) -> Option<RidleyPhaseName> {
    match phase {
        RidleyPhase::Awake => Some(RidleyPhaseName::Awake),
        RidleyPhase::BodyFading { .. } => Some(RidleyPhaseName::BodyFading),
        RidleyPhase::EyeFading { .. } => Some(RidleyPhaseName::EyeFading),
        RidleyPhase::FakeRetreat => Some(RidleyPhaseName::FakeRetreat),
        RidleyPhase::Retreating => Some(RidleyPhaseName::Retreating),
        RidleyPhase::Getaway(GetawayState::GetawayReady(_)) => Some(RidleyPhaseName::GetawayReady),
        RidleyPhase::Getaway(_) => None,
        RidleyPhase::CoastingAbove(_) => Some(RidleyPhaseName::CoastingAbove),
        RidleyPhase::Attacking(Attack::Fireballs) => Some(RidleyPhaseName::Fireballs),
        RidleyPhase::Attacking(Attack::Lunge) => Some(RidleyPhaseName::Lunge),
        RidleyPhase::Attacking(Attack::Swoop) => Some(RidleyPhaseName::Swoop),
        RidleyPhase::InFlight(FlightPhase::TakingOff) => Some(RidleyPhaseName::TakingOff),
        RidleyPhase::InFlight(FlightPhase::Hovering) => Some(RidleyPhaseName::Hovering),
        RidleyPhase::InFlight(FlightPhase::Rising) => Some(RidleyPhaseName::Rising),
        RidleyPhase::InFlight(FlightPhase::Slowing) => Some(RidleyPhaseName::Slowing),
        RidleyPhase::Holding => Some(RidleyPhaseName::Holding),
        RidleyPhase::ReadyToRoar { .. } => Some(RidleyPhaseName::ReadyToRoar),
        RidleyPhase::Roaring { .. } => Some(RidleyPhaseName::Roaring),
        RidleyPhase::Waiting { .. } => Some(RidleyPhaseName::Waiting),
    }
}

fn ridley_phase_cells(phase: RidleyPhase) -> PhaseCells {
    let none = PhaseCells::default();
    match phase {
        RidleyPhase::BodyFading { sets, runs } => PhaseCells {
            sets: Some(sets),
            runs: Some(runs),
            ..none
        },
        RidleyPhase::EyeFading { steps } => PhaseCells {
            steps: Some(steps.get()),
            ..none
        },
        RidleyPhase::CoastingAbove(runs) => PhaseCells {
            coast_runs: Some(runs.runs()),
            ..none
        },
        RidleyPhase::ReadyToRoar { wait } => PhaseCells {
            wait: Some(wait.runs().into()),
            ..none
        },
        RidleyPhase::Roaring { wait } => PhaseCells {
            wait: Some(wait.runs().into()),
            ..none
        },
        RidleyPhase::Waiting { wait } => PhaseCells {
            wait: Some(wait.runs()),
            ..none
        },
        RidleyPhase::Attacking(_)
        | RidleyPhase::Awake
        | RidleyPhase::Retreating
        | RidleyPhase::Getaway(_)
        | RidleyPhase::FakeRetreat
        | RidleyPhase::Holding
        | RidleyPhase::InFlight(_) => none,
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

const fn has_taken_off(phase: RidleyPhase) -> bool {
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

fn getaway_body_colour(i: usize) -> Colour {
    numbered_colour(10_u16.saturating_add(u16::try_from(i).unwrap()))
}

fn getaway_wall_colour(i: usize) -> Colour {
    numbered_colour(100_u16.saturating_add(u16::try_from(i).unwrap()))
}

fn numbered_colour(number: u16) -> Colour {
    Colour::new(number).expect("a set's number is a colour")
}

const fn black_baby_set(_: BabyColours) -> SeenColours {
    SeenColours::BLACK
}

fn ridley_content(row: &ContentRow) -> RidleyContent {
    let eye_steps = row
        .eye_steps
        .iter()
        .map(|&set| std::array::repeat(numbered_colour(set)))
        .collect::<Vec<_>>();
    let body_sets = (1..=row.body_sets)
        .map(|set| std::array::repeat(numbered_colour(set)))
        .collect::<Vec<_>>();
    RidleyContent {
        baby_program: ridley_fixture::baby_program(),
        pictures: ridley_fixture::pictures(),
        baby_sets: EnumMap::from_fn(black_baby_set),
        fades: Fades::new(
            support::population::PALETTE_OWNERS.ridley,
            &eye_steps,
            &body_sets,
        )
        .unwrap(),
        flyby: flyby_content(flyby_path("stand-in flyby", 1, 0, None)),
        getaway: GetawayContent {
            left_wall: point([12, 34]),
            right_wall: point([210, 56]),
            body_colours: core::array::from_fn(getaway_body_colour),
            wall_colours: core::array::from_fn(getaway_wall_colour),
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
    let BabyRoutinePosition { routine, step } =
        BabyRoutinePosition::from_figure(show.map(|shown| shown.figure));
    BabyAfter {
        routine,
        step,
        runs: baby.runs_shown(program),
        look: show.map(|shown| shown.look),
        position: baby.position.map(point_row),
    }
}

fn ridley_after(ridley: CeresRidley, content: &RidleyContent) -> RidleyAfter {
    let RidleyPhaseRow { phase, cells } = ridley_phase_row(ridley.phase);
    let roar = observed_figure(&ridley, PictureProgramKind::Roar, content);
    RidleyAfter {
        phase: Some(phase),
        wait: cells.wait,
        steps: cells.steps,
        sets: cells.sets,
        runs: cells.runs,
        figure: roar.map(|shown| shown.index),
        figure_runs: roar.and_then(|shown| shown.runs),
        look: ridley
            .look(content)
            .filter(|_| !has_taken_off(ridley.phase))
            .map(ridley_look_name),
        position: Some(point_row(ridley.position)),
        baby: Some(baby_after(ridley.baby, &content.baby_program)),
        visibility: Some(CeresRidley::VISIBILITY),
        solidity: Some(CeresRidley::SOLIDITY),
        ..RidleyAfter::default()
    }
}

fn ridley_placed(vector: &Vector) -> RidleyAfter {
    assert_eq!(vector.ridley, None);
    assert_eq!(vector.baby, None);
    assert_eq!(vector.passing, None);
    assert_eq!(vector.content, None);
    assert_eq!(vector.random, None, "the placing reads no random number");
    match CeresRidley::place(vector.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated)) {
        Some(placing) => present_ridley_after(vector, &placing),
        None => RidleyAfter {
            present: Some(RidleyPresence::Absent),
            boss: Some(BossMark::Unmarked),
            music_stops: Some(PlacementMusic::Unchanged),
            shake_stops: Some(PlacementShake::Continues),
            stage_calm: Some(PlacementStage::Unchanged),
            room_colours: Some(PlacementColours::Unchanged),
            ..RidleyAfter::default()
        },
    }
}

fn present_ridley_after(vector: &Vector, placing: &RidleyPlacing) -> RidleyAfter {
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
        curl: if vector.has_tail_expectation() {
            Some(placing.ridley.curl.get())
        } else {
            None
        },
        ..ridley_after(placing.ridley, &ridley_content(&stand_in_content()))
    }
}

fn curl(vector: &Vector, row: &RidleyRow) -> TailCurl {
    assert_eq!(
        vector.has_tail_expectation() || vector.has_flight_fields(),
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
        vector.has_flight_fields(),
        vector.baby.is_none(),
        "{}: every form but the part-4c-1a one names the baby",
        vector.id
    );
    let Some(row) = &vector.baby else {
        return Baby::NEW;
    };
    row.admitted(program)
}

fn ridley(vector: &Vector, content: &RidleyContent) -> CeresRidley {
    let row = vector.ridley.as_ref().expect("a run starts from his state");
    let phase = ridley_phase(row);
    let picture = row.show.as_ref().map(|show| show.picture(content));
    let observed_look = row.look.map(ridley_look);
    let ridley = CeresRidley {
        clock: actors::clock::ActorClock::PLACED,
        phase,
        look: observed_look.filter(|_| picture.is_none()),
        position: point(row.position),
        fraction: row.fraction_pair(),
        speed: picture_speed(row.speed.unwrap_or_default()),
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
    let observed = ridley_phase_row(ridley.phase);
    assert_eq!(
        (observed.phase, observed.cells),
        (row.phase, row.cells()),
        "a phase names only what it carries"
    );
    ridley
}

fn flight_after(run: &RidleyRun, vector: &Vector, content: &RidleyContent) -> RidleyAfter {
    let RidleyPhaseRow { phase, .. } = ridley_phase_row(run.ridley.phase);
    let tail_damage = flight_tail_damage(vector, run.ridley.phase);
    match (tail_damage, run.ridley.phase) {
        (None, RidleyPhase::FakeRetreat | RidleyPhase::Retreating) => RidleyAfter {
            phase: Some(phase),
            ..RidleyAfter::default()
        },
        _ => flight_observed(run, vector, content, tail_damage),
    }
}

fn flight_tail_damage(vector: &Vector, phase: RidleyPhase) -> Option<u16> {
    match (vector.flight_tail_after.as_ref(), phase) {
        (
            Some(_),
            RidleyPhase::Retreating | RidleyPhase::CoastingAbove(_) | RidleyPhase::GETAWAY_START,
        ) => Some(actors::bosses::ridley::tail::TAIL_DAMAGE),
        _ => None,
    }
}

const BACKDROP_PALETTES: [BackdropPalette; 3] = [
    BackdropPalette::BackgroundBody,
    BackdropPalette::BackgroundWalls,
    BackdropPalette::SpriteWalls,
];

fn flight_observed(
    run: &RidleyRun,
    vector: &Vector,
    content: &RidleyContent,
    tail_damage: Option<u16>,
) -> RidleyAfter {
    let ridley = run.ridley;
    let RidleyPhaseRow { phase, cells } = ridley_phase_row(ridley.phase);
    let roar = observed_figure(&ridley, PictureProgramKind::Roar, content);
    let takeoff = observed_figure(&ridley, PictureProgramKind::Takeoff, content);
    RidleyAfter {
        phase: Some(phase),
        wait: cells.wait,
        figure: roar.map(|shown| shown.index),
        figure_runs: roar.and_then(|shown| shown.runs),
        takeoff_figure: takeoff.map(|shown| shown.index),
        takeoff_runs: takeoff.and_then(|shown| shown.runs),
        look: ridley.look(content).map(ridley_look_name),
        position: Some(point_row(ridley.position)),
        fraction: Some([ridley.fraction.x, ridley.fraction.y]),
        speed: Some(speed_row(ridley.speed)),
        hover_runs: Some(ridley.hover_runs.get()),
        curl: Some(ridley.curl.get()),
        held: ridley.baby.position.map(point_row),
        bound: run.bound.map(bound_name),
        shake: run.shake.map(flight_shake_row),
        whip: vector.flight_tail_after.as_ref().map(|_| tail_audio(run)),
        hit: run.hit.map(|hit| HitRow {
            worth: tail_damage,
            ..hit_row(hit)
        }),
        coast_runs: cells.coast_runs,
        walls: run.backdrop.map(backdrop_facings),
        colours: run
            .backdrop
            .map(|_| RidleyColoursRow::Backdrop(BACKDROP_PALETTES)),
        ..RidleyAfter::default()
    }
    .with_run_observations(run, content)
}

fn tail_audio(run: &RidleyRun) -> TailAudio {
    if run.sounds.contains(&EffectOffer::usual(CueId::TailSwish)) {
        TailAudio::Swish
    } else {
        TailAudio::Quiet
    }
}

fn backdrop_facings(backdrop: actors::bosses::ridley::getaway::GetawayBackdrop) -> [Side; 2] {
    [
        backdrop.left_wall.door.facing(),
        backdrop.right_wall.door.facing(),
    ]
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
    assert_eq!(
        vector.ridley_outcome, None,
        "a run reads nothing of his being beaten"
    );
    let stand_in = stand_in_content();
    let content = ridley_content(vector.content.as_ref().unwrap_or(&stand_in));
    let run = run_ridley_vector(vector, &content);
    if vector.has_flight_fields() {
        checked_flight_after(&run, vector, &content)
    } else {
        baby_run_after(&run, vector, &content)
    }
}

fn run_ridley_vector(vector: &Vector, content: &RidleyContent) -> RidleyRun {
    ridley(vector, content).run(
        actors::bosses::ridley::RidleyFrame {
            random: vector.random(),
            samus: vector.hitter_samus(),
            fight: vector.fight(),
            passage: vector.passing.unwrap_or(RidleyPassage::Clear),
            finished: GameFrames(0),
            picture: FightPictureInputs::LEFT_UNHURT,
        },
        RidleySetup {
            content,
            rules: rules(&vector.rules),
            door_program: &door_fixture::reference(),
        },
    )
}

fn checked_flight_after(run: &RidleyRun, vector: &Vector, content: &RidleyContent) -> RidleyAfter {
    if let Some(expected) = &vector.flight_tail_after {
        check_tail_run(vector, run, expected);
    }
    if let Some(backdrop) = run.backdrop {
        check_backdrop(backdrop, &content.getaway);
    }
    flight_after(run, vector, content)
}

fn baby_run_after(run: &RidleyRun, vector: &Vector, content: &RidleyContent) -> RidleyAfter {
    let part_3 = RidleyAfter {
        cry: Some(
            if run.baby_cry == Some(EffectOffer::usual(CueId::CeresBabyCry)) {
                BabyAudio::Cries
            } else {
                BabyAudio::Quiet
            },
        ),
        colours: run.colours.map(RidleyColoursRow::Baby),
        ..ridley_after(run.ridley, content)
    };
    match vector.content {
        None => part_3,
        Some(_) => content_run_after(run, vector, content, part_3),
    }
}

fn content_run_after(
    run: &RidleyRun,
    vector: &Vector,
    content: &RidleyContent,
    part_3: RidleyAfter,
) -> RidleyAfter {
    let laid = run.colour_runs(content, support::population::PALETTE_OWNERS);
    let fade = |set, slot: usize| {
        laid.iter()
            .find(|row| row.set == set)
            .map(|row| row.run.colours.get(slot).unwrap().bits())
    };
    let part_4a = RidleyAfter {
        eye_colours: fade(RidleyColours::Eye, 11),
        body_colours: fade(RidleyColours::Body, 0),
        ..part_3
    }
    .with_run_observations(run, content);
    if vector.has_tail_expectation() {
        RidleyAfter {
            curl: Some(run.ridley.curl.get()),
            tail: run.ridley.drawing(content).tail.map(point_row),
            hit: run.hit.map(hit_row),
            ..part_4a
        }
    } else {
        assert_eq!(vector.hitter_samus(), None, "the tail's her is part 4b's");
        part_4a
    }
}

fn check_ridley(vector: &Vector, expected: &RidleyAfter) -> Option<String> {
    assert_eq!(
        vector.expectations_among(&[
            Expectation::Door,
            Expectation::Pad,
            Expectation::Light,
            Expectation::Steam,
        ]),
        []
    );
    assert_ne!(
        vector.placing,
        Some(PlacementVisit::Place),
        "Ridley's placing is ridley_placing"
    );
    let actual = if matches!(vector.ridley_placing, Some(PlacementVisit::Place)) {
        ridley_placed(vector)
    } else {
        ridley_run(vector)
    };
    if &actual == expected {
        None
    } else {
        Some(format!(
            "{}: expected {expected:?}, got {actual:?}",
            vector.id
        ))
    }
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
    let known = match pace {
        1 => Some(SwingPace::Slow),
        2 => Some(SwingPace::Quick),
        8 => Some(SwingPace::Whip),
        _ => None,
    };
    assert_ne!(known, None, "unknown swing pace {pace}");
    known.unwrap()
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
    AwaitingFirstPuff,
    Placed,
    Puffing,
    Resting,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct VentPlaceRow {
    facing: VentFacingName,
    position: [u16; 2],
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct VentRow {
    facing: VentFacing,
    position: [u16; 2],
    phase: VentPhaseName,
    row: Option<usize>,
    hold: Frames,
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
    let facing = row.facing;
    let program = programs.for_facing(facing);
    let wait = || first_puff_wait(u8::try_from(row.hold.get()).ok());
    let phase = match (row.phase, row.row) {
        (VentPhaseName::AwaitingFirstPuff, None) => Some(VentPhase::AwaitingFirstPuff(wait())),
        (VentPhaseName::Placed, None) => Some(VentPhase::Placed(wait())),
        (VentPhaseName::Puffing, Some(index)) => Some(VentPhase::Playing(
            program.puff_cursor(index, row.hold).unwrap(),
        )),
        (VentPhaseName::Resting, None) => {
            Some(VentPhase::Playing(program.rest_cursor(row.hold).unwrap()))
        }
        _ => None,
    }
    .expect("only a visible vent names its show row");
    Vent {
        facing,
        position: point(row.position),
        phase,
    }
    .restore(programs)
    .unwrap()
}

fn vent_after(vent: Vent, programs: &VentPrograms) -> VentAfter {
    let phase = vent_phase_after(vent, programs);
    let after = VentAfter {
        shown: if vent.is_shown(programs) {
            Visibility::Shown
        } else {
            Visibility::Hidden
        },
        ..phase
    };
    assert_eq!(
        vent.shown_puff_figure(programs).map(PuffFigure::get),
        after.figure
    );
    after
}

fn vent_phase_after(vent: Vent, programs: &VentPrograms) -> VentAfter {
    let observe = |phase, wait, figure, runs| VentAfter {
        phase,
        wait,
        figure,
        runs,
        shown: Visibility::Hidden,
    };
    match vent.phase {
        VentPhase::AwaitingFirstPuff(wait) => observe(
            VentPhaseName::AwaitingFirstPuff,
            Some(wait.runs()),
            None,
            None,
        ),
        VentPhase::Placed(wait) => observe(VentPhaseName::Placed, Some(wait.runs()), None, None),
        VentPhase::Playing(cursor) => {
            match programs.for_facing(vent.facing).picture(cursor).unwrap() {
                VentPicture::Puff { figure, hold, .. } => observe(
                    VentPhaseName::Puffing,
                    None,
                    Some(figure.get()),
                    Some(u8::try_from(hold.get()).unwrap()),
                ),
                VentPicture::Rest { hold } => observe(
                    VentPhaseName::Resting,
                    None,
                    None,
                    Some(u8::try_from(hold.get()).unwrap()),
                ),
            }
        }
    }
}

struct SteamStep {
    vents: Vec<Vent>,
    hit: Option<Hit>,
}

fn steam_step(vector: &Vector, content: &VentContent) -> SteamStep {
    if matches!(vector.steam_placing, Some(PlacementVisit::Place)) {
        placed_steam(vector)
    } else {
        running_steam(vector, content)
    }
}

fn placed_steam(vector: &Vector) -> SteamStep {
    assert_eq!(
        (&vector.vents, vector.camera, &vector.samus),
        (&None, None, &None),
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
    SteamStep {
        vents: Vec::from([placed]),
        hit: None,
    }
}

fn running_steam(vector: &Vector, content: &VentContent) -> SteamStep {
    assert_eq!(
        (&vector.vent, vector.random),
        (&None, None),
        "a run's vents carry their own counts, so none is drawn from a random number"
    );
    let room_vents: Vec<Vent> = vector
        .vents
        .as_ref()
        .expect("a run names the room's vents")
        .iter()
        .map(|row| vent(row, &content.programs))
        .collect();
    let camera = point(vector.camera.expect("a run names the camera"));
    let RanVents { vents, hit } = run_vents(
        room_vents,
        camera,
        vector.hitter_samus().as_ref(),
        VentSetup {
            content,
            rules: rules(&vector.rules),
        },
    );
    SteamStep { vents, hit }
}

fn check_steam(vector: &Vector, expected: &[VentAfter]) -> Option<String> {
    assert_eq!(
        vector.expectations_among(&[
            Expectation::Door,
            Expectation::Pad,
            Expectation::Light,
            Expectation::Actor,
        ]),
        []
    );
    assert_eq!(vector.ridley_outcome, None);
    assert_ne!(vector.placing, Some(PlacementVisit::Place));
    let content = VentContent {
        figures: puff_figures(vector.puff_figures.as_deref().unwrap_or_default()),
        ..vent_fixture::vent_content()
    };
    let SteamStep { vents, hit } = steam_step(vector, &content);
    let actual: Vec<VentAfter> = vents
        .into_iter()
        .map(|vent| vent_after(vent, &content.programs))
        .collect();
    let actual_hit = hit.map(hit_row);
    if actual == expected && actual_hit == vector.hit {
        None
    } else {
        Some(format!(
            "{}: expected {expected:?} and hit {:?}, got {actual:?} and hit {actual_hit:?}",
            vector.id, vector.hit
        ))
    }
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
    Aside,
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
    stage: Option<Stage>,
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
    samus: Option<actors::population::contact::SamusTarget>,
    fight: Fight,
) -> actors::bosses::ridley::RidleyFrame {
    actors::bosses::ridley::RidleyFrame {
        random,
        samus,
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
        baby: BABY_BEATS
            .get(row.baby.unwrap())
            .copied()
            .expect("a listed baby beat"),
        wings: FlybyWingBeat::from_usize(row.wings.unwrap()),
    }
}

impl GetawayRow {
    const fn at(phase: GetawayPhaseRow) -> Self {
        Self {
            phase,
            shown: None,
            position: None,
            turn: None,
            baby: None,
            wings: None,
        }
    }

    fn with_beats(self, beats: FlybyBeats) -> Self {
        Self {
            baby: BABY_BEATS.iter().position(|&beat| beat == beats.baby),
            wings: Some(beats.wings.into_usize()),
            ..self
        }
    }
}

fn getaway_row(state: GetawayState) -> GetawayRow {
    match state {
        GetawayState::GetawayReady(beats) => {
            GetawayRow::at(GetawayPhaseRow::GetawayReady).with_beats(beats)
        }
        GetawayState::FlyingPast(
            progress @ FlybyProgress {
                turn: FlybyTurn(turn),
                ..
            },
        ) => GetawayRow {
            shown: Some(progress.shown.get()),
            position: Some([progress.scroll.x, progress.scroll.y]),
            turn: Some(turn),
            ..GetawayRow::at(GetawayPhaseRow::FlyingPast).with_beats(progress.beats)
        },
        GetawayState::WarningReady => GetawayRow::at(GetawayPhaseRow::WarningReady),
    }
}

fn flyby_path(
    id: &str,
    length: usize,
    shown: usize,
    picture_override: Option<&PictureRow>,
) -> FlybyPath {
    assert_ne!(length, 0, "{id}: the flyby path requires a first frame");
    let ordinary = FlybyFrame {
        shift: signed_pair([0, 0]),
        zoom: FlybyZoom::new(256).unwrap(),
    };
    let frame = match picture_override {
        Some(picture) => {
            let shift = signed_pair(picture.shift);
            let zoom = FlybyZoom::new(picture.zoom);
            assert_ne!(
                zoom, None,
                "{id}: invalid picture override zoom {}",
                picture.zoom
            );
            let frame = FlybyFrame {
                shift,
                zoom: zoom.unwrap(),
            };
            assert_eq!(
                shown.cmp(&length),
                Ordering::Less,
                "{id}: picture override shown {shown} is outside flyby length {length}"
            );
            frame
        }
        None => ordinary,
    };
    FlybyPath {
        first: if shown == 0 { frame } else { ordinary },
        rest: (1..length)
            .map(|index| if index == shown { frame } else { ordinary })
            .collect(),
    }
}

fn flyby_content(path: FlybyPath) -> FlybyContent {
    FlybyContent {
        path,
        body_shades: core::array::from_fn(flyby_shade),
        baby_looks: EnumMap::from_fn(baby_look_art),
        wing_looks: EnumMap::from_fn(wing_beat_art),
    }
}

fn baby_look_art(look: FlybyBabyLook) -> Picture {
    match look {
        FlybyBabyLook::First => Picture::new(11).unwrap(),
        FlybyBabyLook::Middle => Picture::new(12).unwrap(),
        FlybyBabyLook::Third => Picture::new(13).unwrap(),
    }
}

fn wing_beat_art(beat: FlybyWingBeat) -> Picture {
    match beat {
        FlybyWingBeat::First => Picture::new(21).unwrap(),
        FlybyWingBeat::Second => Picture::new(22).unwrap(),
    }
}

fn flyby_shade(shade: usize) -> [Colour; 15] {
    let colour = numbered_colour(u16::try_from(shade).unwrap());
    std::array::repeat(colour)
}

fn getaway_sound(offer: EffectOffer) -> GetawaySoundRow {
    let result = support::effects::resolve(offer, CueId::RidleyGetaway);
    assert_eq!(
        (result.queue, result.allowance.cues()),
        (SoundGroup::Ambient, 6)
    );
    GetawaySoundRow::Getaway
}

fn flyby_baby_look(content: &FlybyContent, art: Picture) -> BabyLookRow {
    let (look, _) = content
        .baby_looks
        .iter()
        .find(|&(_, &picture)| picture == art)
        .unwrap();
    match look {
        FlybyBabyLook::First => BabyLookRow::First,
        FlybyBabyLook::Middle => BabyLookRow::Middle,
        FlybyBabyLook::Third => BabyLookRow::Third,
    }
}

fn flyby_wing_look(content: &FlybyContent, art: Picture) -> FlybyWingBeat {
    let (look, _) = content
        .wing_looks
        .iter()
        .find(|&(_, &picture)| picture == art)
        .unwrap();
    look
}

fn effects_row(
    effects: actors::bosses::ridley::flyby::GetawayEffects,
    content: &FlybyContent,
) -> GetawayEffectsRow {
    let transform = effects.view.transform();
    let room = GetawayEffectsRow {
        stage: effects.stage,
        sound: effects.sound.map(getaway_sound),
        push: effects
            .push
            .map(|actors::bosses::ridley::getaway::progress::Push::Aside| PushRow::Aside),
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
    flyby_effects_row(room, effects.view, content)
}

fn flyby_effects_row(
    room: GetawayEffectsRow,
    view: GetawayView,
    content: &FlybyContent,
) -> GetawayEffectsRow {
    match view {
        GetawayView::Room => room,
        GetawayView::Flyby {
            zoom,
            body_colours,
            baby_look,
            wing_look,
            ..
        } => {
            let shade_index = content
                .body_shades
                .iter()
                .position(|colours| colours == &body_colours)
                .unwrap();
            let shade = u16::try_from(shade_index).unwrap();
            GetawayEffectsRow {
                plane: PlaneRow::Flyby,
                zoom: Some(zoom.units()),
                shade: Some(shade),
                baby_look: baby_look.map(|art| flyby_baby_look(content, art)),
                wing_look: wing_look.map(|art| flyby_wing_look(content, art)),
                ..room
            }
        }
    }
}

fn restore_getaway(vector: &Vector, input: &GetawayRow) -> GetawayState {
    let state = flyby_state(input);
    assert_eq!(&getaway_row(state), input, "{}: flyby input", vector.id);
    let saved = toml::to_string(&state).unwrap();
    let restored = toml::from_str::<GetawayState>(&saved).unwrap();
    assert_eq!(restored, state, "{}: restored flyby", vector.id);
    restored
}

fn run_getaway(vector: &Vector, restored: GetawayState, content: &RidleyContent) -> RidleyRun {
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    let ridley = CeresRidley {
        phase: RidleyPhase::Getaway(restored),
        ..placed
    };
    ridley.run(
        frame(vector.finished.unwrap(), 0, None, vector.fight()),
        RidleySetup {
            content,
            rules: Rules::default(),
            door_program: &door_fixture::reference(),
        },
    )
}

fn check_getaway(vector: &Vector, expected: &GetawayRow) -> Option<String> {
    let input = vector.getaway.as_ref().unwrap();
    let restored = restore_getaway(vector, input);
    let reference = ridley_content(&stand_in_content());
    let path = flyby_path(
        &vector.id,
        vector.length.unwrap_or(112),
        input.shown.unwrap_or(0),
        vector.picture.as_ref(),
    );
    let content = RidleyContent {
        flyby: flyby_content(path),
        ..reference
    };
    let run = run_getaway(vector, restored, &content);
    let held = getaway_of(run.ridley.phase);
    assert_ne!(held, None, "{}: lost the flyby state", vector.id);
    let getaway = held.expect("the flyby state");
    assert_eq!(run.sounds, []);
    let tangible = Some(run.ridley.phase).filter(|phase| phase.is_tangible());
    assert_eq!((run.hit, run.shake, tangible), (None, None, None));
    let drawing = run.ridley.drawing(&content);
    assert_eq!(
        (drawing.ridley, drawing.baby, drawing.tail),
        (None, None, None)
    );
    let actual = getaway_row(getaway);
    let effects = effects_row(run.getaway.unwrap(), &content.flyby);
    let expected_effects = vector.effects.as_ref().unwrap();
    if &actual == expected && &effects == expected_effects {
        None
    } else {
        Some(format!(
            "{}: expected {expected:?}, {expected_effects:?}; got {actual:?}, {effects:?}",
            vector.id
        ))
    }
}

const fn getaway_of(phase: RidleyPhase) -> Option<GetawayState> {
    let RidleyPhase::Getaway(getaway) = phase else {
        return None;
    };
    Some(getaway)
}

fn warning_inputs(vector: &Vector) -> actors::warning::WarningInputs {
    actors::warning::WarningInputs {
        mode: match (vector.ordinary, vector.passage) {
            (Some(WarningWork::Held), _) => WarningTurnMode::Held,
            (_, Some(WarningPassage::Through)) => WarningTurnMode::PlayingThroughPassage,
            _ => WarningTurnMode::Playing,
        },
        finished: GameFrames(vector.finished.unwrap_or(1)),
        fade_steps: FadeSteps::new(vector.fade_steps.unwrap_or(0))
            .expect("a fade takes 0 to 14 steps"),
        language: vector
            .language
            .unwrap_or(WarningLanguage::English)
            .language(),
        foreground: support::warning::foreground(),
    }
}

fn check_warning(
    vector: &Vector,
    expected: &WarningRow,
    reference: &WarningReference,
) -> Option<String> {
    let observation = observe_warning(vector, reference);
    let mut expected_effects = vector.warning_effects.clone().unwrap();
    expected_effects.expand_reference();
    let actual = observation.state;
    let effects = observation.effects;
    if &actual == expected && effects == expected_effects {
        None
    } else {
        Some(format!(
            "{}: expected {expected:?}, {expected_effects:?}; got {actual:?}, {effects:?}",
            vector.id
        ))
    }
}
impl RulesRow {
    fn choices(&self) -> encounter::Choices {
        encounter::Choices {
            trigger: self.trigger,
            slot: self.slot,
            replacement_timing: self.replacement_timing,
            successor: self.successor.clone(),
            music: self.music,
            countdown_seconds: self.countdown_seconds,
            progress_key: self.progress_key,
        }
    }
}
fn observe_warning(
    vector: &Vector,
    reference: &WarningReference,
) -> support::warning::WarningTurnObservation {
    let inputs = warning_inputs(vector);
    let fallback = support::warning::fallback_art();
    support::warning::WarningTurn {
        inputs,
        rules: vector.rules.choices().rules(),
    }
    .run(
        vector.warning.as_ref().unwrap(),
        vector.art.as_deref().unwrap_or(&fallback),
        match &vector.text {
            Some(text) => text,
            None => &reference.text,
        },
    )
}

fn case_result(failure: Option<String>) -> Result<(), String> {
    match failure {
        Some(problem) => Err(problem),
        None => Ok(()),
    }
}

fn check(vector: &Vector, reference: &WarningReference) -> Option<String> {
    let results = named_results(vector, reference);
    assert_eq!(
        results.len(),
        1,
        "{}: a vector names exactly one result",
        vector.id
    );
    results
        .into_iter()
        .next()
        .expect("a vector names exactly one result")
}

fn named_results(vector: &Vector, reference: &WarningReference) -> Vec<Option<String>> {
    [
        vector.placement.as_ref().map(|p| {
            differences_result(&p.check_rules(&vector.id, vector.rules.choices().rules())).err()
        }),
        vector
            .encounter
            .as_ref()
            .map(|e| e.check(&vector.rules.choices(), reference)),
        vector.after.as_ref().map(|after| check_door(vector, after)),
        vector
            .shaft_after
            .as_ref()
            .map(|after| check_pad(vector, after)),
        vector
            .lights_after
            .as_ref()
            .map(|after| check_lights(vector, after)),
        vector
            .ridley_after
            .as_ref()
            .map(|after| check_ridley(vector, after)),
        vector
            .vents_after
            .as_ref()
            .map(|after| check_steam(vector, after)),
        vector
            .getaway_after
            .as_ref()
            .map(|after| check_getaway(vector, after)),
        vector
            .warning_after
            .as_ref()
            .map(|after| check_warning(vector, after, reference)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn settled_roar() -> CeresRidley {
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .expect("unbeaten Ridley is placed")
        .ridley;
    CeresRidley {
        phase: RidleyPhase::Roaring {
            wait: RemainingTurns::new(0).expect("the roar is over"),
        },
        curl: TailCurl::new(23).expect("tight curl"),
        picture: Some(ROAR_SETTLED),
        ..placed
    }
}

#[test]
fn takeoff_hit_reads_the_new_tip() {
    let ridley = settled_roar();
    let samus = SamusTarget {
        position: point([246, 174]),
        body: point([5, 12]),
        protection: 0,
    };
    let rules = Rules::default();
    let content = ridley_content(&stand_in_content());
    let fight = Fight {
        samus_energy: 54,
        hits_taken: 11,
    };
    let run = ridley.run(
        frame(0, 0xFF00, Some(samus), fight),
        RidleySetup {
            content: &content,
            rules,
            door_program: &door_fixture::reference(),
        },
    );
    assert_eq!(run.ridley.curl.get(), 8);
    assert_eq!(
        run.tail_places
            .expect("take-off reports places")
            .last()
            .copied(),
        Some(point([228, 174]))
    );
    assert_eq!(
        run.hit.map(hit_row),
        Some(HitRow {
            side: Side::Right,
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
        samus_energy: 24,
        hits_taken: 100,
    };
    let rules = Rules::default();
    let program = &door_fixture::reference();
    let turn_content = RidleySetup {
        content: &content,
        rules,
        door_program: program,
    };
    check_fake_retreat(saved, fight, turn_content);
    let coast = vectors
        .iter()
        .find(|vector| vector.id == "RT-walls")
        .unwrap();
    let stopped = coast_to_getaway(coast, &content, turn_content);
    let ready = stopped.ridley;
    let backdrop = stopped.backdrop.unwrap();
    let run = ready.run(frame(8, 0xffff, None, fight), turn_content);
    check_handed_parts(&run, &ready);
    let effects = run.getaway.unwrap();
    let getaway = EffectOffer::usual(CueId::RidleyGetaway);
    assert_eq!(effects.sound, Some(getaway));
    assert_ne!(effects.view, GetawayView::Room);
    check_getaway_walls(effects.stage.unwrap(), backdrop, &rules, program);
    check_warning_return(run.ridley, fight, turn_content);
}

fn check_fake_retreat(saved: CeresRidley, fight: Fight, turn_content: RidleySetup) {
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
}

fn coast_to_getaway(
    coast: &Vector,
    content: &RidleyContent,
    turn_content: RidleySetup,
) -> RidleyRun {
    let before_coast = ridley(coast, content);
    let coasting = CeresRidley {
        ribs: FightRibs {
            beat: RibBeat::Opening,
            remaining: RibWait::new(1).unwrap(),
        },
        ..before_coast
    };
    let stopped = coasting.run(frame(7, coast.random(), None, coast.fight()), turn_content);
    let ready = stopped.ridley;
    assert_eq!(ready.phase, RidleyPhase::GETAWAY_START);
    assert_eq!(stopped.getaway, None, "stopped.getaway must be None");
    assert_eq!(stopped.rib_reveal, Some(RibLook::PartlyOpen));
    assert_eq!(
        ready.ribs,
        saved_ribs(RibClockRow {
            beat: RibBeat::Wide,
            remaining: 20,
        })
    );
    stopped
}

fn check_handed_parts(run: &RidleyRun, ready: &CeresRidley) {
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
}

fn check_getaway_walls(
    stage: Stage,
    backdrop: GetawayBackdrop,
    rules: &Rules,
    program: &DoorProgram,
) {
    let inputs = Inputs {
        stage,
        samus: point([0, 0]),
        random: 0,
        shake_frames_left: 0,
        ridley: RidleyOutcome::Undefeated,
    };
    for placement in [backdrop.left_wall, backdrop.right_wall] {
        let turn = placement.door.run(&inputs, rules, program).unwrap();
        assert_eq!(
            turn.door.presentation(program).unwrap().visibility,
            Visibility::Shown
        );
    }
}

fn check_warning_return(ridley: CeresRidley, fight: Fight, turn_content: RidleySetup) {
    let returned = ridley.run(frame(12, 0, None, fight), turn_content);
    assert_eq!(
        returned.ridley.phase,
        RidleyPhase::Getaway(GetawayState::WarningReady)
    );
    assert_eq!(returned.getaway.unwrap().view, GetawayView::Room);
    assert_eq!(
        returned
            .ridley
            .run(frame(13, 0, None, fight), turn_content)
            .getaway,
        None,
        "the warning holds no getaway"
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FightPictureVector {
    id: String,
    entries: Vec<String>,
    placed: Option<PlacementVisit>,
    takeoff: Option<PictureTakeoff>,
    before: Option<[u8; 2]>,
    after: Option<[u8; 2]>,
    speed: Option<[i16; 2]>,
    bands: Option<Vec<[i16; 3]>>,
    body_before: Option<SavedPictureBody>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedPictureBody {
    anchor: [u16; 2],
    speed: [i16; 2],
    show: ShowRow,
    phase: PictureBodyPhase,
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
struct WingLookRow {
    side: WingSide,
    beat: u8,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PictureLooks {
    wing: Option<WingLookRow>,
    wing_anchor: Option<[u16; 2]>,
    tail_tip: Option<u8>,
    tail_anchors: Option<[[u16; 2]; TAIL_SEGMENTS]>,
    colours: PartColours,
}

impl From<FightParts> for PictureLooks {
    fn from(parts: FightParts) -> Self {
        Self {
            wing: parts.wing.map(|wing| WingLookRow {
                side: match wing.facing {
                    Side::Left => WingSide::Left,
                    Side::Right => WingSide::Right,
                },
                beat: wing.beat.get(),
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

const fn flight_phase(phase: PictureBodyPhase) -> FlightPhase {
    match phase {
        PictureBodyPhase::TakingOff => FlightPhase::TakingOff,
        PictureBodyPhase::Rising => FlightPhase::Rising,
    }
}

const fn speed_row(
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }: Pair<Speed>,
) -> [i16; 2] {
    [x, y]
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

struct FightPictureResult {
    wings: FightWings,
    parts: Option<FightParts>,
    refresh: Option<u16>,
}

impl FightPictureVector {
    fn inputs(&self) -> FightPictureInputs {
        let [remaining, turn] = self.hurt.unwrap_or_default();
        let half = match turn {
            0 | 1 => Some(FlashHalf::First),
            2 | 3 => Some(FlashHalf::Second),
            _ => None,
        };
        assert_ne!(half, None, "{}: invalid flash turn", self.id);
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
                half: half.unwrap(),
            },
        }
    }

    fn check(&self, vectors: &[Vector]) {
        let placed = CeresRidley::place(RidleyOutcome::Undefeated)
            .unwrap()
            .ridley;
        let CeresRidley {
            wings: placed_wings,
            ..
        } = placed;
        let restored = CeresRidley {
            wings: self.before.map(saved_wings).unwrap_or(placed_wings),
            ..placed
        };
        let FightPictureResult {
            wings,
            parts,
            refresh,
        } = self.check_run(restored, vectors);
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

    fn check_takeoff(&self, restored: CeresRidley) -> FightPictureResult {
        let roaring = CeresRidley {
            phase: RidleyPhase::Roaring {
                wait: RemainingTurns::new(0).unwrap(),
            },
            picture: Some(ROAR_SETTLED),
            speed: picture_speed(self.speed.unwrap()),
            ..restored
        };
        let run = picture_turn(roaring, self.inputs());
        assert_eq!(
            run.ridley.phase,
            RidleyPhase::InFlight(FlightPhase::TakingOff)
        );
        assert_eq!(run.ridley.speed, roaring.speed);
        FightPictureResult {
            wings: run.ridley.wings,
            parts: None,
            refresh: run.hurt_refresh,
        }
    }

    fn check_run(&self, restored: CeresRidley, vectors: &[Vector]) -> FightPictureResult {
        let picture = self.inputs();
        match (&self.body_before, self.takeoff, self.placed) {
            (Some(before), _, _) => self.check_body_run(restored, before, vectors),
            (None, Some(PictureTakeoff::Takeoff), _) => self.check_takeoff(restored),
            (None, None | Some(PictureTakeoff::Ordinary), Some(PlacementVisit::Place)) => {
                self.check_placed_run(restored)
            }
            (None, None | Some(PictureTakeoff::Ordinary), None | Some(PlacementVisit::Turn)) => {
                self.check_still_run(restored, picture)
            }
        }
    }

    fn check_body_run(
        &self,
        restored: CeresRidley,
        before: &SavedPictureBody,
        vectors: &[Vector],
    ) -> FightPictureResult {
        let run = self.run_body(restored, before, vectors);
        self.check_body_after(&run);
        FightPictureResult {
            wings: run.ridley.wings,
            parts: run.parts,
            refresh: run.hurt_refresh,
        }
    }

    fn check_placed_run(&self, restored: CeresRidley) -> FightPictureResult {
        assert_eq!(self.before, None, "self.before must be None");
        FightPictureResult {
            wings: restored.wings,
            parts: None,
            refresh: None,
        }
    }

    fn check_still_run(
        &self,
        restored: CeresRidley,
        picture: FightPictureInputs,
    ) -> FightPictureResult {
        let wings = match self.speed {
            Some(speed) => restored.wings.ran(picture_speed(speed)),
            None => restored.wings,
        };
        let parts = self.looks.as_ref().map(|_| self.parts_at(wings, picture));
        FightPictureResult {
            wings,
            parts,
            refresh: picture.flash.refresh(),
        }
    }

    fn parts_at(&self, wings: FightWings, picture: FightPictureInputs) -> FightParts {
        FightParts::at_anchor(
            wings,
            point(self.anchor.unwrap_or_default()),
            self.tail_intent(),
            picture,
        )
    }

    fn tail_intent(&self) -> Option<TailIntent> {
        match self.rest {
            Some(place) => Some(TailIntent::resting(point(place))),
            None => self
                .places
                .zip(self.angles)
                .map(|(places, angles)| linked_tail(places, angles)),
        }
    }

    fn run_body(
        &self,
        restored: CeresRidley,
        before: &SavedPictureBody,
        vectors: &[Vector],
    ) -> RidleyRun {
        let position = point(before.anchor);
        let motion = picture_speed(before.speed);
        let content = ridley_content(&stand_in_content());
        let body = CeresRidley {
            position,
            speed: motion,
            picture: Some(before.show.picture(&content)),
            phase: RidleyPhase::InFlight(flight_phase(before.phase)),
            ..restored
        };
        match &self.tail_case {
            Some(id) => self.run_with_tail(body, id, vectors),
            None => picture_turn(body, self.inputs()),
        }
    }

    fn run_with_tail(&self, body: CeresRidley, id: &str, vectors: &[Vector]) -> RidleyRun {
        let seed = vectors.iter().find(|vector| vector.id == id).unwrap();
        let with_tail = CeresRidley {
            flight_tail: seed.flight_tail.as_ref().map(FlightTailRow::shape),
            curl: curl(seed, seed.ridley.as_ref().unwrap()),
            ..body
        };
        let samus = seed.hitter_samus();
        with_tail.run(
            actors::bosses::ridley::RidleyFrame {
                picture: self.inputs(),
                ..frame(0, seed.random(), samus, seed.fight())
            },
            RidleySetup {
                content: &ridley_content(&stand_in_content()),
                rules: Rules::default(),
                door_program: &door_fixture::reference(),
            },
        )
    }

    fn check_body_after(&self, run: &RidleyRun) {
        let after = self.body_after.unwrap();
        let ridley = run.ridley;
        let figure = observed_figure(
            &ridley,
            PictureProgramKind::Takeoff,
            &ridley_content(&stand_in_content()),
        );
        assert_eq!(
            (
                figure.map(|shown| shown.index),
                figure.and_then(|shown| shown.runs)
            ),
            (Some(after.figure), Some(after.runs)),
            "{}: take-off figure",
            self.id
        );
        assert_eq!(
            ridley.phase,
            RidleyPhase::InFlight(flight_phase(after.phase)),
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
        self.check_tail_after(run);
    }

    fn check_tail_after(&self, run: &RidleyRun) {
        if let Some(places) = self.places {
            assert_eq!(
                run.tail_places,
                Some(places.map(point)),
                "{}: moved tail places",
                self.id
            );
            let tail = run.ridley.flight_tail.unwrap();
            let [.., penultimate, last] = tail.segments;
            assert_eq!(
                Some([penultimate.angle.0, last.angle.0]),
                self.angles,
                "{}: moved tail angles",
                self.id
            );
        }
    }

    fn check_order(&self, restored: CeresRidley) {
        if let Some(stage) = self.stage {
            self.check_stage_order(restored, stage);
        }
    }

    fn check_stage_order(&self, restored: CeresRidley, stage: PictureStage) {
        let ridley = CeresRidley {
            phase: match stage {
                PictureStage::BeforeOrdinaryAnimation => RidleyPhase::Holding,
                PictureStage::Fighting => RidleyPhase::BodyFading { sets: 0, runs: 0 },
                PictureStage::Getaway => RidleyPhase::Getaway(GetawayState::WarningReady),
            },
            ..restored
        };
        let program = &door_fixture::reference();
        let phase = if self.attached.unwrap() == RidleyDraw::WithRidley {
            Phase::Slammed
        } else {
            Phase::Lingering
        };
        let door = door_vectors::restored(
            program,
            door_vectors::DoorRestore::one_frame(DoorVariant::RidleyDoor, point([0, 0]), phase),
        );
        let order = ridley.picture_order();
        let actual = PictureOrderRow {
            opportunity: match order.opportunity {
                RoomLayerOrder::Before => OrderOpportunity::Before,
                RoomLayerOrder::After => OrderOpportunity::After,
            },
            baby: order.baby,
            door: match door.position_beside_ridley(program) {
                Some(_) => RidleyDraw::WithRidley,
                None => RidleyDraw::Separate,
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
                    samus_energy: 99,
                    hits_taken: 0,
                },
            )
        },
        RidleySetup {
            content: &ridley_content(&stand_in_content()),
            rules: Rules::default(),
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
    before: Option<RibClockRow>,
    after: RibClockRow,
    reveal: Option<RibLook>,
}

#[derive(Deserialize)]
enum RibTurn {
    Placed,
    Hold,
    Animate,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct RibClockRow {
    beat: RibBeat,
    remaining: u8,
}

fn linked_tail(places: [[u16; 2]; TAIL_SEGMENTS], [penultimate, last]: [u16; 2]) -> TailIntent {
    TailIntent::linked(places.map(point), TailAngle(penultimate), TailAngle(last))
}

fn saved_ribs(RibClockRow { beat, remaining }: RibClockRow) -> FightRibs {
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
        let placed = CeresRidley::place(RidleyOutcome::Undefeated)
            .unwrap()
            .ridley;
        let phase = if matches!(self.turn, RibTurn::Animate) {
            RidleyPhase::BodyFading { sets: 0, runs: 0 }
        } else {
            placed.phase
        };
        match self.turn {
            RibTurn::Placed => {
                assert_eq!(
                    self.before, None,
                    "{}: placement has no prior clock",
                    self.id
                );
                self.check_after(placed.ribs, None);
            }
            RibTurn::Hold | RibTurn::Animate => {
                let ridley = CeresRidley {
                    phase,
                    ribs: saved_ribs(self.before.unwrap()),
                    ..placed
                };
                let run = picture_turn(ridley, FightPictureInputs::LEFT_UNHURT);
                self.check_after(run.ridley.ribs, run.rib_reveal);
            }
        }
    }

    fn check_after(&self, ribs: FightRibs, reveal: Option<RibLook>) {
        assert_eq!(ribs, saved_ribs(self.after), "{}: clock", self.id);
        assert_eq!(reveal, self.reveal, "{}: reveal", self.id);
    }
}

#[test]
fn ribs_clock_round_trips_and_checks_its_wait() {
    let saved = FightRibs {
        beat: RibBeat::Closing,
        remaining: RibWait::new(1).unwrap(),
    };
    let serialized = toml::to_string(&saved).unwrap();
    assert_eq!(toml::from_str::<FightRibs>(&serialized).unwrap(), saved);
    for invalid in [
        "beat = 'Closing'\nremaining = 0",
        "beat = 'Closing'\nremaining = 21",
        "beat = 'Closing'",
        "remaining = 1",
    ] {
        assert_eq!(toml::from_str::<FightRibs>(invalid).ok(), None, "{invalid}");
    }
}

#[test]
fn first_ordinary_picture_starts_with_body_fade() {
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    let ridley = CeresRidley {
        phase: RidleyPhase::Awake,
        ..placed
    };
    let eye = picture_turn(ridley, FightPictureInputs::LEFT_UNHURT);
    assert_eq!(eye.parts, None, "eye.parts must be None");
    assert_eq!(eye.rib_reveal, None);
    assert_eq!(eye.ridley.ribs, FightRibs::PLACED);
    assert_eq!(eye.ridley.wings, FightWings::PLACED);
    assert_eq!(
        eye.ridley.picture_order().opportunity,
        RoomLayerOrder::Before
    );
    let body = picture_turn(eye.ridley, FightPictureInputs::LEFT_UNHURT);
    assert_eq!(body.rib_reveal, Some(RibLook::Closed));
    assert_eq!(
        body.ridley.ribs,
        saved_ribs(RibClockRow {
            beat: RibBeat::Opening,
            remaining: 20,
        })
    );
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
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    let saved = FightWings {
        beat: WingBeat::new(7).unwrap(),
        remaining: WingCount::new(3).unwrap(),
    };
    let serialized = toml::to_string(&saved).unwrap();
    let ridley = CeresRidley {
        wings: toml::from_str(&serialized).unwrap(),
        phase: RidleyPhase::InFlight(FlightPhase::Rising),
        position: point([224, 120]),
        speed: picture_speed([447, 16]),
        ..placed
    };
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
        assert_eq!(
            toml::from_str::<FightWings>(invalid).ok(),
            None,
            "{invalid}"
        );
    }
}

#[test]
fn tail_and_puff_load_and_save_their_checked_numbers() {
    #[derive(serde::Deserialize, serde::Serialize)]
    struct Stored {
        length: TailLength,
        puff: PuffFigure,
    }

    let saved = "length = 6144\npuff = 7\n";
    let stored = toml::from_str::<Stored>(saved).unwrap();
    assert_eq!(TailLength::new(0).unwrap().subpixels(), 0);
    assert_eq!(stored.length.subpixels(), 6144);
    assert_eq!(stored.puff.get(), 7);
    assert_eq!(toml::to_string(&stored).unwrap(), saved);
    for (valid, invalid) in [
        ("length = 6144", "length = 6145"),
        ("puff = 7", "puff = 0"),
        ("puff = 7", "puff = 8"),
    ] {
        assert_ne!(
            toml::from_str::<Stored>(&saved.replace(valid, invalid)).err(),
            None,
            "accepted {invalid}"
        );
    }
}

#[test]
fn restored_fight_advances_the_saved_beat() {
    let placed = CeresRidley::place(actors::bosses::ridley::outcome::RidleyOutcome::Undefeated)
        .unwrap()
        .ridley;
    let ridley = CeresRidley {
        phase: RidleyPhase::InFlight(FlightPhase::Rising),
        position: point([186, 120]),
        speed: picture_speed([0, -352]),
        wings: FightWings {
            beat: WingBeat::new(9).unwrap(),
            remaining: WingCount::new(0).unwrap(),
        },
        ..placed
    };

    let serialized = toml::to_string(&ridley.wings).unwrap();
    let restored = CeresRidley {
        wings: toml::from_str(&serialized).unwrap(),
        ..ridley
    };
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
    check_fight_cases(&file);
    check_station_cases(&file);
    let _ = vector_file::check_cases(file.later_cases().into_iter().map(case_result))
        .expect("every vector case passes");
    check_ridley_vectors(&file);
    encounter::direct(&file);
}

fn differences_result(differences: &[String]) -> Result<(), String> {
    match differences {
        [] => Ok(()),
        problems => Err(problems.join("\n")),
    }
}

fn check_fight_cases(file: &VectorFile) {
    assert_eq!(file.fight_picture.len(), 24);
    let _ = vector_file::for_each_case(&file.fight_picture, |vector| {
        vector.check(&file.vector);
    })
    .expect("the vector suite contains cases");
    assert_eq!(file.fight_ribs.len(), 12);
    let _ = vector_file::for_each_case(&file.fight_ribs, FightRibsVector::check)
        .expect("the vector suite contains cases");
}

fn check_station_cases(file: &VectorFile) {
    assert_eq!(file.station.len(), 32);
    assert_eq!(file.station_rooms.len(), 4);
    let _ = vector_file::check_cases(
        file.station
            .iter()
            .map(StationVector::check)
            .chain(file.station_rooms.iter().map(RoomsVector::check))
            .map(|differences| differences_result(&differences)),
    )
    .expect("every vector case passes");
    assert_eq!(file.population.len(), 10);
    let _ = vector_file::check_cases(
        file.population
            .iter()
            .map(|vector| differences_result(&vector.check())),
    )
    .expect("every vector case passes");
}

fn check_ridley_vectors(file: &VectorFile) {
    let vectors = &file.vector;
    visits::coverage(vectors);
    assert_eq!(vectors.len(), 407);
    assert_eq!(
        vectors
            .iter()
            .filter(|vector| vector.warning_after.is_some())
            .count(),
        36
    );
    assert_eq!(
        vectors
            .iter()
            .filter(|vector| vector.getaway_after.is_some())
            .count(),
        12
    );
    let _ = vector_file::check_cases(vectors.iter().map(|vector| match &vector.door_visits {
        Some(case) => {
            assert_eq!(vector.source.as_deref(), Some("constructed"));
            case.check(&file.station);
            case_result(None)
        }
        None => case_result(check(vector, &file.warning_reference)),
    }))
    .expect("every vector case passes");
}

#[test]
fn warning_program_traces_survive_restore() {
    let file = vector_file();
    assert_eq!(file.warning_program.len(), 5);
    let _ = vector_file::for_each_case(&file.warning_program, ProgramVector::check)
        .expect("the vector suite contains cases");
}

#[test]
fn escape_activation_does_not_republish_after_restore() {
    support::warning::assert_escape_once();
}

#[test]
fn every_labelled_vector_names_a_behaviour() {
    let file = vector_file();
    check_station_labels(&file);
    check_ridley_labels(&file);
    check_effect_labels(&file);
}

fn check_label(id: &str, entries: &[String]) {
    assert_ne!(entries.len(), 0, "{id} names no behaviours");
}

fn check_station_labels(file: &VectorFile) {
    for vector in &file.vector {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.shaft_overlay {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.shaft_overlay_program {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.shaft_rotation {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.shaft_reach {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.shaft_vent_projection {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.mounted_vent_turn {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.fight_picture {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.fight_ribs {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.station {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.station_rooms {
        check_label(&vector.id, &vector.entries);
    }
}

fn check_ridley_labels(file: &VectorFile) {
    for vector in &file.ridley_picture {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.ridley_picture_program {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.ridley_baby_program {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.figure_contact {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.multipart_picture {
        check_label(&vector.id, &vector.entries);
    }
}

fn check_effect_labels(file: &VectorFile) {
    for vector in &file.figure_colour {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.fade_steps {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.warning_schedule {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.warning_program {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.population {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.steam_program {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.elevator_pad_program {
        check_label(&vector.id, &vector.entries);
    }
    for vector in &file.station_effect_turn {
        check_label(&vector.id, &vector.entries);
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
    entries: Vec<String>,
    stage: Option<Stage>,
    ridley_outcome: Option<RidleyOutcome>,
    shaking: Option<u16>,
    random: Option<u16>,
    samus: Option<[Px; 2]>,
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
        assert_eq!(
            self.door.is_some(),
            self.before.is_some(),
            "{id}: a door states its door and its before"
        );
        match &self.door {
            Some(model) => {
                let before = self.before.as_ref().expect("a door states its before");
                assert_eq!(self.actor, ActorName::Door);
                StationActor::Room(RoomActor::Door(door(model, before)))
            }
            None => match self.actor {
                ActorName::Ridley => {
                    let ridley = match self.warning_ready {
                        Some(WarningHandoff::Ready) => returned_ridley(),
                        None => placed_ridley(),
                    };
                    StationActor::Head(Box::new(HeadActor::Ridley(ridley)))
                }
                name @ (ActorName::Overlay
                | ActorName::Warning
                | ActorName::Vent
                | ActorName::Door) => named_actor(name),
            },
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct OwnTurnRow {
    shake: Option<ShakeStartRow>,
    hit: Option<HitRow>,
    stage: Option<Stage>,
    walls: Option<WallPlacement>,
    colours: Option<Vec<ShownName>>,
    flyby: Option<FlybyRow>,
    escape: Option<EscapeStart>,
    burst: Option<RumbleBurstOffer>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct ShakeStartRow {
    pixels: QuakeSize,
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
    stage: Option<Stage>,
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
    stage: Option<Stage>,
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
    side: Side,
    push: u8,
    worth: u16,
    by: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomsVector {
    id: String,
    entries: Vec<String>,
    stage: Option<Stage>,
    ridley_outcome: Option<RidleyOutcome>,
    actors: Vec<ActorName>,
    next: Option<Vec<ActorName>>,
    placing_stage: Option<Stage>,
    after: RoomsAfter,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomsAfter {
    actors: Vec<ActorName>,
    stage: Option<Stage>,
    ridley_outcome: Option<RidleyOutcome>,
}

struct TurnOffer<'actor> {
    at: Slot,
    actor: &'actor StationActor,
    random: u16,
}

struct SeenDoor {
    slot: Slot,
    door: CeresDoor,
}

fn check_door_rows(
    checks: &mut Checks,
    expected: &[DoorLeftRow],
    actors: &StationActors,
    turns: &[ActorTurn],
) {
    let doors: Vec<SeenDoor> = actors
        .occupied()
        .filter_map(|occupied| match occupied.occupant {
            &StationActor::Room(RoomActor::Door(door)) => Some(SeenDoor {
                slot: occupied.slot,
                door,
            }),
            StationActor::Room(RoomActor::Vent(_) | RoomActor::MountedVent(_))
            | StationActor::Head(_) => None,
        })
        .collect();
    checks.compare("doors", &expected.len(), &doors.len());
    if doors.len() == expected.len() {
        for (seen, row) in doors.iter().zip(expected) {
            checks.compare_door(row, seen, turns);
        }
    }
}

struct Checks {
    id: String,
    failures: Vec<String>,
}

impl Checks {
    fn compare<T: PartialEq + core::fmt::Debug>(&mut self, field: &str, expected: &T, actual: &T) {
        if expected != actual {
            let id = &self.id;
            self.failures.push(format!(
                "{id}: {field}: expected {expected:?}, got {actual:?}"
            ));
        }
    }

    fn compare_door(&mut self, row: &DoorLeftRow, seen: &SeenDoor, turns: &[ActorTurn]) {
        let &SeenDoor { slot, door } = seen;
        let turn = turns.iter().find(|turn| turn.at == slot);
        let field = format!("door {}", slot.ordinal());
        let observed = phase_row(
            door.presentation(&door_fixture::reference()).unwrap().phase,
            door.cursor.hold.get(),
        );
        self.compare(
            &field,
            &PhaseRow {
                phase: row.phase,
                step: row.step,
                wait: row.wait,
            },
            &observed,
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
        self.compare(&format!("{field} read"), &row.read, &read);
        let shake = turn.and_then(ActorTurn::shake).map(size_row);
        self.compare(&format!("{field} shake"), &row.shake, &shake);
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
            over: render::ColourBand::visible(render::ColourOwner::Tiles),
            colours: Vec::new(),
        },
    )
}

fn touch(row: &HitRow) -> Hit {
    assert_eq!(row.worth, None, "a turn's touch states no worth");
    Hit {
        side: row.side,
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
            Some(Push::Aside)
        } else {
            None
        },
        shake: row.shake.map(|shake| QuakeRequest {
            kind: QuakeKind {
                reach: match shake.layers {
                    LayersName::Back => QuakeReach::Back,
                    LayersName::Whole => QuakeReach::Whole,
                },
                size: shake.pixels,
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

#[derive(Debug, PartialEq, Eq)]
struct InjectedTurn {
    action: ActorAction,
    hit: Option<FrameHit>,
}

fn ridley_turn(at: Slot, row: &OwnTurnRow) -> InjectedTurn {
    assert_eq!(row.escape, None, "Ridley's turn starts no escape");
    assert_eq!(row.burst, None, "Ridley's turn starts no burst");
    let hit = row.hit.as_ref().map(|contact| FrameHit {
        hit: touch(contact),
        worth: actors::bosses::ridley::tail::TAIL_DAMAGE,
        by: at,
    });
    let action = ActorAction::Ridley {
        shake: row.shake.map(shake_start),
        stage: row.stage,
        placed: match row.walls {
            Some(WallPlacement::Place) => Some(placed_walls()),
            Some(WallPlacement::Unchanged) | None => None,
        },
        flyby: row.flyby.map(flyby_requests),
        sounds: Vec::new(),
        picture_sound: None,
        late_room_sound: None,
    };
    InjectedTurn { action, hit }
}

fn warning_turn(row: &OwnTurnRow) -> InjectedTurn {
    assert_eq!(
        row.colours
            .iter()
            .flatten()
            .position(|&name| name != ShownName::Glow),
        None
    );
    let action = ActorAction::Warning {
        defeat: match row.escape {
            Some(EscapeStart::Starts) => Some(CeresDefeat::MainBoss),
            Some(EscapeStart::Unchanged) | None => None,
        },
        sound: None,
    };
    InjectedTurn { action, hit: None }
}

fn check_beacon_colours(row: &OwnTurnRow) {
    assert_eq!(
        row.colours
            .iter()
            .flatten()
            .position(|&name| name != ShownName::Beacon),
        None
    );
}

fn vent_turn(at: Slot, row: &OwnTurnRow) -> InjectedTurn {
    let touch = row.hit.as_ref().map(touch);
    let hit = touch.map(|touch_hit| FrameHit {
        hit: touch_hit,
        worth: 0,
        by: at,
    });
    InjectedTurn {
        action: ActorAction::Vent(VentTurn::Unmounted { touch }),
        hit,
    }
}

fn vector_turn(
    at: Slot,
    actor: &StationActor,
    row: &OwnTurnRow,
    drew: impl FnOnce() -> u16,
) -> ActorTurn {
    let injected = injected_turn(at, actor, row, drew);
    assert_ne!(injected, None, "{at:?} does not take an injected turn");
    let InjectedTurn { action, hit } = injected.expect("an injected turn");
    ActorTurn {
        at,
        action,
        hit,
        colours: row.colours.iter().flatten().copied().map(shown).collect(),
    }
}

fn injected_turn(
    at: Slot,
    actor: &StationActor,
    row: &OwnTurnRow,
    drew: impl FnOnce() -> u16,
) -> Option<InjectedTurn> {
    match actor {
        StationActor::Head(head) => Some(match head.as_ref() {
            HeadActor::Ridley(_) => ridley_turn(at, row),
            HeadActor::Warning { .. } => warning_turn(row),
            HeadActor::Lights | HeadActor::Overlay(_) => {
                check_beacon_colours(row);
                let action = ActorAction::Overlay {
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
                };
                InjectedTurn { action, hit: None }
            }
        }),
        StationActor::Room(RoomActor::Vent(_)) => Some(vent_turn(at, row)),
        StationActor::Room(RoomActor::Door(_) | RoomActor::MountedVent(_)) => None,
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

fn placed_ridley() -> CeresRidley {
    CeresRidley::place(RidleyOutcome::Undefeated)
        .expect("Ridley is undefeated")
        .ridley
}

fn returned_ridley() -> CeresRidley {
    CeresRidley {
        phase: RidleyPhase::Getaway(GetawayState::WarningReady),
        ..placed_ridley()
    }
}

fn named_actor(name: ActorName) -> StationActor {
    let head = |actor| StationActor::Head(Box::new(actor));
    match name {
        ActorName::Overlay => head(HeadActor::Overlay(
            place_shaft_overlay(Stage::Escape, point([0, 0])).overlay,
        )),
        ActorName::Ridley => head(HeadActor::Ridley(placed_ridley())),
        ActorName::Warning => head(HeadActor::Warning {
            state: WarningState::ready(),
            last: returned_ridley(),
        }),
        ActorName::Vent => StationActor::Room(RoomActor::Vent(Vent::place(
            VentFacing::Down,
            point([0, 0]),
            0,
        ))),
        ActorName::Door => StationActor::Room(any_door()),
    }
}

fn station_actors(roster: Vec<StationActor>) -> StationActors {
    StationActors::new(roster).expect("a vector states an admitted roster")
}

fn actor_names(actors: &StationActors) -> Vec<ActorName> {
    actors
        .occupied()
        .map(|occupied| match occupied.occupant {
            StationActor::Head(head) => match head.as_ref() {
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
        stage: turn.stage(),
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

fn drawn_random(id: &str, starting: u16, given: u16, after_draw: Option<u16>) -> u16 {
    assert_eq!(
        given, starting,
        "{id}: the step is given the frame's starting random number"
    );
    assert_ne!(after_draw, None, "{id}: a burst states the number after");
    after_draw.unwrap()
}

struct StationAdvance {
    actors: StationActors,
    frame: ActorsFrame,
}

impl StationVector {
    fn start(&self) -> FrameStart {
        FrameStart {
            samus: self.samus.map(position).unwrap_or(ROOM_ORIGIN),
            presence: match self.samus {
                Some(_) => SamusPresence::InTheRoom,
                None => SamusPresence::InPassage,
            },
            progress: StationProgress {
                stage: self.stage.unwrap_or(Stage::Calm),
                ridley: self.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated),
            },
            shake_frames_left: self.shaking.unwrap_or(0),
            random: self.random.unwrap_or_default(),
        }
    }

    fn actors(&self) -> StationActors {
        station_actors(
            self.actors
                .iter()
                .map(|row| row.occupant(&self.id))
                .collect(),
        )
    }

    fn run(&self, actors: &StationActors, start: &FrameStart) -> Option<StationAdvance> {
        match self.runs {
            Some(StationWork::Held) => None,
            Some(StationWork::Runs) | None => Some(self.advance(actors, start)),
        }
    }

    fn own_turn(
        &self,
        start: &FrameStart,
        TurnOffer { at, actor, random }: TurnOffer,
    ) -> ActorTurn {
        let after_draw = self.after.random;
        let row = self
            .actors
            .get(at.index())
            .expect("a vector row for the occupied slot");
        let quiet = OwnTurnRow::default();
        let turn = row.turn.as_ref().unwrap_or(&quiet);
        vector_turn(at, actor, turn, || {
            drawn_random(&self.id, start.random, random, after_draw)
        })
    }

    fn advance(&self, actors: &StationActors, start: &FrameStart) -> StationAdvance {
        let taken = actors.take_turns_with(
            start,
            DoorRules {
                rules: Rules::default(),
                program: &door_fixture::reference(),
            },
            |at, actor, random| Some(self.own_turn(start, TurnOffer { at, actor, random })),
        );
        let StationTurn {
            actors: candidate,
            frame,
        } = taken.expect("each fixture provides the non-door result");
        StationAdvance {
            actors: candidate,
            frame,
        }
    }

    fn check(&self) -> Vec<String> {
        let start = self.start();
        let initial = self.actors();
        let asked = initial.blocking(&Rules::default(), &door_fixture::reference());
        let advanced = self.run(&initial, &start);
        let actors = match &advanced {
            Some(advance) => &advance.actors,
            None => &initial,
        };
        let frame = advanced.as_ref().map(|advance| &advance.frame);
        let turns = frame
            .map(|observed| observed.turns.as_slice())
            .unwrap_or_default();
        let mut checks = Checks {
            id: self.id.clone(),
            failures: Vec::new(),
        };
        let after = &self.after;
        if let Some(expected) = &after.turns {
            let actual: Vec<TurnRow> = turns.iter().map(turn_row).collect();
            checks.compare("turns", expected, &actual);
        }
        self.check_doors(&mut checks, actors, turns);
        let started: Vec<usize> = turns
            .iter()
            .filter(|turn| turn.shake().is_some())
            .map(|turn| turn.at.index())
            .collect();
        if let Some(expected) = &after.started {
            checks.compare("started", expected, &started);
        }
        self.check_blocking(&mut checks, &asked, frame);
        self.check_frame(&mut checks, frame, &start);
        if let Some(expected) = &after.actors {
            checks.compare("actors", expected, &actor_names(actors));
        }
        checks.failures
    }

    fn check_blocking(&self, checks: &mut Checks, asked: &[Hitbox], frame: Option<&ActorsFrame>) {
        let blocking: Option<Vec<Hitbox>> = self
            .after
            .blocking
            .as_ref()
            .map(|rows| rows.iter().map(BoxRow::hitbox).collect());
        if let Some(expected) = &blocking {
            checks.compare("blocking asked", expected, &asked.to_vec());
        }
        if let (Some(expected), Some(observed)) = (&blocking, frame) {
            checks.compare("blocking", expected, &observed.blocking);
        }
    }

    fn check_doors(&self, checks: &mut Checks, actors: &StationActors, turns: &[ActorTurn]) {
        if let Some(expected) = &self.after.doors {
            check_door_rows(checks, expected, actors, turns);
        }
    }

    fn check_progress(&self, checks: &mut Checks, progress: StationProgress, random: u16) {
        let after = &self.after;
        if let Some(expected) = after.stage {
            checks.compare("stage", &expected, &progress.stage);
        }
        if let Some(expected) = after.ridley_outcome {
            checks.compare("ridley_outcome", &expected, &progress.ridley);
        }
        if let Some(expected) = after.random {
            checks.compare("random", &expected, &random);
        }
    }

    fn check_frame(&self, checks: &mut Checks, frame: Option<&ActorsFrame>, start: &FrameStart) {
        match frame {
            None => self.check_progress(checks, start.progress, start.random),
            Some(observed) => self.check_observed(checks, observed),
        }
    }

    fn check_observed(&self, checks: &mut Checks, observed: &ActorsFrame) {
        self.check_progress(checks, observed.progress, observed.random);
        let after = &self.after;
        let shake = after.shake.map(|row| ShakeUnderWay {
            start: shake_start(row),
            by: slot(row.by.expect("the shake under way names who started it")),
        });
        checks.compare("shake", &shake, &observed.shake);
        let hit = after.hit.as_ref().map(|row| FrameHit {
            hit: Hit {
                side: row.side,
                push: PushFrames::new(row.push).expect("a push of at most 45 frames"),
            },
            worth: row.worth,
            by: slot(row.by),
        });
        checks.compare("hit", &hit, &observed.hit);
        checks.compare("goal", &after.goal, &observed.goal);
        let colours: Vec<ShownColours> = after
            .colours
            .iter()
            .flatten()
            .map(|&name| shown(name))
            .collect();
        checks.compare("colours", &colours, &observed.colours().cloned().collect());
        let flyby = after.flyby.map(flyby_requests);
        checks.compare("flyby", &flyby, &observed.flyby);
    }
}

impl RoomsVector {
    fn check(&self) -> Vec<String> {
        let mut actors = station_actors(self.actors.iter().copied().map(named_actor).collect());
        let before = StationProgress {
            stage: self.stage.unwrap_or(Stage::Calm),
            ridley: self.ridley_outcome.unwrap_or(RidleyOutcome::Undefeated),
        };
        actors.leave();
        let progress = match &self.next {
            Some(next) => {
                let placed = station_actors(next.iter().copied().map(named_actor).collect());
                actors.arrive(placed, self.placing_stage, before)
            }
            None => before,
        };
        let mut checks = Checks {
            id: self.id.clone(),
            failures: Vec::new(),
        };
        checks.compare("actors", &self.after.actors, &actor_names(&actors));
        if let Some(expected) = self.after.stage {
            checks.compare("stage", &expected, &progress.stage);
        }
        if let Some(expected) = self.after.ridley_outcome {
            checks.compare("ridley_outcome", &expected, &progress.ridley);
        }
        checks.failures
    }
}

#[test]
fn the_actors_list_saves_and_restores() {
    let actors = StationActors::new(Vec::from([
        named_actor(ActorName::Ridley),
        named_actor(ActorName::Door),
        named_actor(ActorName::Vent),
    ]))
    .expect("an admitted roster");
    let saved = toml::to_string(&actors).unwrap();
    assert_eq!(toml::from_str::<StationActors>(&saved).unwrap(), actors);
}

#[test]
fn the_door_program_carries_and_restores_its_presentations() {
    let vectors = vector_file().door_program;
    assert_eq!(vectors.len(), 16);
    for vector in vectors {
        assert_ne!(
            vector.entries.len(),
            0,
            "{}: a vector names its entries",
            vector.id
        );
        vector.check();
    }
}

#[test]
fn restored_station_turns_offer_effects_in_order() {
    let vectors = vector_file().station_effect_turn;
    assert_eq!(vectors.len(), 3);
    let content = ridley_content(&stand_in_content());
    let doors = door_fixture::reference();
    let _ = vector_file::check_cases(vectors.iter().map(|vector| vector.check(&content, &doors)))
        .expect("every vector case passes");
}

#[test]
fn ridley_picture_program_traces_survive_restore() {
    let vectors = vector_file().ridley_picture_program;
    assert_eq!(vectors.len(), 13);
    let content = ridley_content(&stand_in_content());
    let doors = door_fixture::reference();
    let rules = Rules::default();
    for vector in vectors {
        vector.check(&content, &doors, rules);
    }
}

#[test]
fn restored_picture_supplies_its_look() {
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
        vector.check(&content, &doors, rules);
    }
}

#[test]
fn restored_baby_supports_the_longest_authored_hold() {
    support::ridley_baby_program::check_longest_hold();
}

#[test]
fn steam_program_carries_and_restores_its_shows() {
    let vectors = vector_file().steam_program;
    assert_eq!(vectors.len(), 8);
    for vector in vectors {
        vector.check();
    }
}

#[test]
fn elevator_pad_program_carries_and_restores_its_shows() {
    let vectors = vector_file().elevator_pad_program;
    assert_eq!(vectors.len(), 7);
    for vector in vectors {
        vector.check();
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlacementVisit {
    Turn,
    Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PadHold {
    Free,
    Holds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DoorAudio {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PictureTakeoff {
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
