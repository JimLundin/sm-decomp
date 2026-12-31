#![cfg(test)]

mod admission;
mod door_fixture;
mod ridley_content;
mod ridley_fixture;
mod vent_fixture;

use actors::bosses::ridley::waking::RemainingTurns;
use core::num::Wrapping;

use actors::bosses::ridley::RidleySetup;
use actors::bosses::ridley::baby::{Baby, BabyFigure};
use actors::bosses::ridley::fight::picture::{FightPictureInputs, RoomLayerOrder};
use actors::bosses::ridley::flight::Fight;
use actors::bosses::ridley::flyby::FlybyZoom;
use actors::bosses::ridley::getaway::progress::{
    FlybyBeats, FlybyProgress, FlybyTurn, GetawayState,
};
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::bosses::ridley::phase::{FlightPhase, RidleyPassage, RidleyPhase};
use actors::bosses::ridley::picture_program::{PictureProgramKind, PictureProgress, RidleyPicture};
use actors::bosses::ridley::tail::flight::{FlightTail, SwingPace, SwishRuns};
use actors::bosses::ridley::waking::RidleyContent;
use actors::bosses::ridley::{CeresRidley, PictureCry, RidleyFrame, RidleyRun};
use actors::clock::ActorClock;
use actors::colour::PaletteOwners;
use actors::door::phase::Phase;
use actors::door::{CeresDoor, DoorFamily, DoorKind, DoorProgram, DoorVariant};
use actors::effect::{Burst, BurstKind, EffectClip, EffectClips, EffectShow, EffectSlots};
use actors::passage_fade::FadeSteps;
use actors::population::contact::SamusTarget;
use actors::population::inputs::GameFrames;
use actors::population::placing::{PopulationColourSets, RidleyRoomColours};
use actors::population::roster::{
    ActorTurn, FrameStart, HeadActor, PlacedWalls, RoomActor, RosterRefused, SamusPresence,
    ShownColours, StationActor, StationActors, StationProgress,
};
use actors::population::rules::Rules;
use actors::population::stage::{ColourSet, Stage};
use actors::population::{HeadInputs, HeadReport, PopulationRefusal, TurnInputs, WarningVisit};
use actors::shaft::lights::LightsInputs;
use actors::shaft::overlay::{
    BurstPoint, BurstWait, OverlayFigure, OverlayProgram, RumbleParticle, RumbleTurns,
    ShaftOverlay, ShaftOverlayPhase, place_shaft_overlay,
};
use actors::shaft::picture::{DrawView, FigureId, PreScrollView, RoomPoint};
use actors::shaft::rotation::{ShaftRotation, ShaftRotationMode, TiltDirection};
use actors::shaft::{ActorPictures, ShaftDrawViews, ShownOverlay, VentDrawing, VentPicture};
use actors::slots::{Occupied, Slot};
use actors::vent::figures::VentDrawStyle;
use actors::vent::puff::VentFacing;
use actors::vent::{FirstPuffWait, MountedVent, Vent, VentContent, VentMount, VentPhase, VentTurn};
use actors::warning::picture::{
    PositionedGlyph, WarningColourPair, WarningContent, WarningForeground,
};
use actors::warning::state::{HeadingHold, WarningPhase, WarningState, WarningTypingProgress};
use actors::warning::text::{WarningEnglishCell, WarningEnglishProgram, WarningTerminalRest};
use actors::warning::{WarningInputs, WarningStroke, WarningTurnMode, step_warning};
use actors::{
    ActorFamily, Population, PopulationAnswer, PopulationEntry, PopulationFrame,
    PopulationPlacement, PopulationScope, ScopedFrameStart, SupplementaryActors, answer_population,
    take_population_turn,
};
use enum_map::EnumMap;
use render::budget::Placing;
use render::sprite::{SpriteActorDepth, SpriteArtBase, SpriteClip, SpriteRank};
use render::{ActorOwner, Colour, SeenColours};
use serde::{Deserialize, Serialize};
use shared_random::RandomNumber;
use sound::{CueId, EffectOccasion, EffectOffer};
use types::ceres_shaft::ShaftView;
use types::options::Language;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, clip};
use types::quake::ActorShake;
use types::{Look, Pair, Picture, Px, Side};

const STATION_SLOTS: usize = 32;
const PLACE: Pair<Px> = Pair {
    x: Wrapping(0x40),
    y: Wrapping(0x40),
};
const CALM: StationProgress = StationProgress {
    stage: Stage::Calm,
    ridley: RidleyOutcome::Undefeated,
};
const VENT: Vent = Vent::place(VentFacing::Down, PLACE, 0);
const MOUNTED: MountedVent = MountedVent::new(VENT);

#[derive(Debug, Serialize, Deserialize)]
struct SavedRoster {
    head: Option<HeadActor>,
    rest: Vec<RoomActor>,
}

fn head(&actor: &HeadActor) -> StationActor {
    StationActor::Head(Box::new(actor))
}

fn ridley() -> CeresRidley {
    CeresRidley::place(CALM.ridley).unwrap().ridley
}

fn overlay() -> HeadActor {
    HeadActor::Overlay(place_shaft_overlay(Stage::Escape, PLACE).overlay)
}

fn overlay_program() -> OverlayProgram {
    OverlayProgram::new(FigureId(0), Frames::ONE)
}

fn door(variant: DoorVariant, stage: Stage) -> CeresDoor {
    CeresDoor::place(variant, PLACE, stage, &door_fixture::reference()).door
}

fn ordinary_door() -> StationActor {
    StationActor::Room(RoomActor::Door(door(DoorVariant::DoorRight, Stage::Calm)))
}

fn walls() -> PlacedWalls {
    PlacedWalls {
        left: door(DoorVariant::WallLeft, Stage::Getaway),
        right: door(DoorVariant::WallRight, Stage::Getaway),
    }
}

fn slot(ordinal: u8) -> Slot {
    StationActors::slot(ordinal).expect("a station slot")
}

fn roster(head: Option<StationActor>, doors: usize) -> Vec<StationActor> {
    head.into_iter()
        .chain(std::iter::repeat_with(ordinary_door).take(doors))
        .collect()
}

const fn start() -> FrameStart {
    FrameStart {
        samus: PLACE,
        presence: SamusPresence::InPassage,
        progress: CALM,
        shake_frames_left: 0,
        random: 0,
    }
}

fn content() -> RidleyContent {
    ridley_content::basic_content(PLACE, PLACE, FlybyZoom::new(256).unwrap())
}

fn ridley_run(ridley: &CeresRidley, content: &RidleyContent, rules: Rules) -> RidleyRun {
    ridley.run(
        RidleyFrame {
            random: 0,
            samus: None,
            fight: Fight {
                samus_energy: 99,
                hits_taken: 0,
            },
            passage: RidleyPassage::Clear,
            finished: GameFrames(0),
            picture: FightPictureInputs::LEFT_UNHURT,
        },
        RidleySetup {
            content,
            rules,
            door_program: &door_fixture::reference(),
        },
    )
}

fn isolated_room_turn(
    actors: &StationActors,
    start: FrameStart,
    inputs: TurnInputs<'_, u8>,
) -> Option<PopulationFrame> {
    take_population_turn(
        actors.schedule(),
        &SupplementaryActors::empty(),
        ScopedFrameStart::room(start),
        &inputs,
    )
    .ok()
    .map(|turn| turn.frame)
}

fn advance(actors: &mut StationActors, start: FrameStart) -> PopulationFrame {
    let fixture = ShaftTurnContent::reference();
    let words = fixture.words();
    let inputs = TurnInputs {
        warning: Some(visit(&words, &held_warning())),
        ..fixture.inputs(actors, start.progress.stage)
    };
    let frame = isolated_room_turn(actors, start, inputs).unwrap();
    actors.clone_from(&frame.actors);
    frame
}

fn turns(frame: &PopulationFrame) -> Vec<Slot> {
    frame.station.turns.iter().map(|turn| turn.at).collect()
}

fn restore(actors: &StationActors) -> StationActors {
    toml::from_str(&toml::to_string(actors).unwrap()).unwrap()
}

fn coasting_roster(count: usize) -> StationActors {
    let coasting = CeresRidley {
        phase: RidleyPhase::CoastingAbove(RemainingTurns::new(0).unwrap()),
        ..ridley()
    };
    StationActors::new(roster(
        Some(head(&HeadActor::Ridley(coasting))),
        count.checked_sub(1).unwrap(),
    ))
    .unwrap()
}

fn ascending(count: usize) -> Vec<Slot> {
    (0..=u8::MAX).take(count).map(slot).collect()
}

const fn black_set(_: ColourSet) -> SeenColours {
    SeenColours::BLACK
}

fn colour_sets() -> PopulationColourSets {
    PopulationColourSets {
        doors: EnumMap::from_fn(black_set),
        ridley_room: RidleyRoomColours {
            baby: SeenColours::BLACK,
            his_door: SeenColours::BLACK,
        },
        owners: PaletteOwners {
            doors: ActorOwner(0),
            his_door: ActorOwner(1),
            baby: ActorOwner(2),
            ridley: ActorOwner(3),
            ridley_species: ActorOwner(4),
            flyby: ActorOwner(5),
            wall_tiles: ActorOwner(6),
        },
    }
}

fn population(entries: &[ActorFamily]) -> Population {
    Population {
        entries: entries
            .iter()
            .map(|&entry| PopulationEntry {
                family: entry,
                place: PLACE,
            })
            .collect(),
        random: RandomNumber(0),
    }
}

const DOOR_ENTRY: ActorFamily = ActorFamily::Door(Side::Left);
const OVERLAY_ENTRY: ActorFamily = ActorFamily::ShaftOverlay;
const VENT_ENTRY: ActorFamily = ActorFamily::Vent(VentMount::Facing(VentFacing::Down));

fn doors(count: usize) -> std::iter::RepeatN<ActorFamily> {
    std::iter::repeat_n(DOOR_ENTRY, count)
}

#[test]
fn the_family_refuses_an_unadmitted_population() {
    for (name, entries) in [
        ("late head", Vec::from([DOOR_ENTRY, OVERLAY_ENTRY])),
        ("late Ridley", Vec::from([VENT_ENTRY, ActorFamily::Ridley])),
        ("duplicate head", Vec::from([OVERLAY_ENTRY, OVERLAY_ENTRY])),
        (
            "Ridley and overlay",
            Vec::from([ActorFamily::Ridley, OVERLAY_ENTRY]),
        ),
        (
            "mounted vent in a calm shaft",
            ::std::vec::Vec::from([OVERLAY_ENTRY, ActorFamily::Vent(VentMount::ShaftLeft)]),
        ),
        ("over capacity", doors(STATION_SLOTS + 1).collect()),
    ] {
        assert_eq!(
            answer_population(
                &population(&entries),
                CALM,
                &colour_sets(),
                &door_fixture::reference()
            )
            .map(|answer| answer.placement.actors.occupied().count()),
            None,
            "{name}"
        );
    }
}

enum RosterLabel {
    Headless,
    Headed,
    Empty,
}

impl RosterLabel {
    const fn name(&self) -> &str {
        match self {
            Self::Headless => "headless",
            Self::Headed => "headed",
            Self::Empty => "empty",
        }
    }
}

struct AdmittedRoster {
    label: RosterLabel,
    entries: Vec<ActorFamily>,
}

#[test]
fn the_family_admits_a_full_dense_population() {
    let admitted = [
        AdmittedRoster {
            label: RosterLabel::Headless,
            entries: doors(STATION_SLOTS).collect(),
        },
        AdmittedRoster {
            label: RosterLabel::Headed,
            entries: std::iter::once(OVERLAY_ENTRY)
                .chain(doors(STATION_SLOTS - 1))
                .collect(),
        },
        AdmittedRoster {
            label: RosterLabel::Empty,
            entries: Vec::new(),
        },
    ];
    for AdmittedRoster { label, entries } in admitted {
        let name = label.name();
        let count = entries.len();
        let PopulationAnswer { placement, .. } = answer_population(
            &population(&entries),
            CALM,
            &colour_sets(),
            &door_fixture::reference(),
        )
        .expect("a valid dense roster is admitted");
        let slots: Vec<Slot> = placement
            .actors
            .occupied()
            .map(|occupied| occupied.slot)
            .collect();
        assert_eq!(
            slots,
            ascending(count),
            "{name}: a dense prefix from slot 0"
        );
    }
}

#[test]
fn the_authored_calm_overlay_retains_its_anchor_and_lights_after_restore() {
    let PopulationAnswer { placement, .. } = answer_population(
        &population(&[OVERLAY_ENTRY]),
        CALM,
        &colour_sets(),
        &door_fixture::reference(),
    )
    .unwrap();
    let mut live = placement.actors;
    let overlay = live.overlay().unwrap();
    assert_eq!(overlay.phase, ShaftOverlayPhase::Opening);
    assert_eq!(overlay.anchor, PLACE);
    let mut resumed = restore(&live);
    let opening = advance(&mut live, start());
    assert_eq!(advance(&mut resumed, start()), opening);
    let turn = opening.overlay.unwrap();
    assert_eq!(
        turn.figure,
        Some(OverlayFigure {
            figure: FigureId(0),
            anchor: PLACE,
        })
    );
    assert_eq!(
        turn.lights
            .unwrap()
            .beacon
            .map(|types::program::StepIndex(step)| u16::try_from(step).unwrap()),
        Some(0)
    );
    assert_eq!(turn.burst, None);
    assert_eq!(turn.start_rotation, None);
    assert_eq!(live.overlay().unwrap().clock.count, 1);
    assert_eq!(live.overlay().unwrap().phase, ShaftOverlayPhase::Opening);
}

#[test]
fn a_lights_only_head_steps_its_lights() {
    let mut actors = StationActors::new(roster(Some(head(&HeadActor::Lights)), 0)).unwrap();
    let turn = advance(&mut actors, start()).overlay.unwrap();
    assert_eq!(turn.figure, None);
    assert_eq!(
        turn.lights
            .unwrap()
            .beacon
            .map(|types::program::StepIndex(step)| u16::try_from(step).unwrap()),
        Some(0)
    );
    assert_eq!(turn.burst, None);
    assert_eq!(turn.start_rotation, None);
    assert_eq!(actors.head(), Some(&HeadActor::Lights));
}

#[derive(Clone, Copy)]
enum ShaftSupport {
    Neither,
    WithoutRotation,
    WithRotation,
    Either,
}

impl ShaftSupport {
    const fn expected(self, rotation: types::Membership) -> types::Membership {
        use types::Membership::{Absent, Present};
        match self {
            Self::Neither => Absent,
            Self::WithoutRotation => match rotation {
                Absent => Present,
                Present => Absent,
            },
            Self::WithRotation => rotation,
            Self::Either => Present,
        }
    }
}

struct ShaftCase {
    roster: Vec<StationActor>,
    before_escape: ShaftSupport,
    escape: ShaftSupport,
}

const STILL_ROTATION: ShaftRotation = ShaftRotation {
    mode: ShaftRotationMode::Still,
    next: 0,
    direction: TiltDirection::Forward,
    hold: 0,
    view: ShaftView {
        pivot: PLACE,
        matrix: [256, 0, 0, 256],
    },
};

fn shaft_cases() -> [ShaftCase; 4] {
    [
        ShaftCase {
            roster: roster(None, 1),
            before_escape: ShaftSupport::WithoutRotation,
            escape: ShaftSupport::WithoutRotation,
        },
        ShaftCase {
            roster: roster(Some(head(&HeadActor::Lights)), 0),
            before_escape: ShaftSupport::WithoutRotation,
            escape: ShaftSupport::Neither,
        },
        ShaftCase {
            roster: roster(Some(head(&overlay())), 0),
            before_escape: ShaftSupport::Either,
            escape: ShaftSupport::WithRotation,
        },
        ShaftCase {
            roster: Vec::from([
                head(&overlay()),
                StationActor::Room(RoomActor::MountedVent(MOUNTED)),
            ]),
            before_escape: ShaftSupport::Neither,
            escape: ShaftSupport::WithRotation,
        },
    ]
}

#[test]
fn shaft_support_follows_stage_overlay_and_mounted_vents() {
    for case in shaft_cases() {
        check_shaft_case(case);
    }
}

fn check_shaft_case(
    ShaftCase {
        roster,
        before_escape,
        escape,
    }: ShaftCase,
) {
    use types::Membership::{Absent, Present};

    let actors = StationActors::new(roster).unwrap();
    for stage in [Stage::Calm, Stage::Getaway, Stage::Escape] {
        let support = match stage {
            Stage::Calm | Stage::Getaway => before_escape,
            Stage::Escape => escape,
        };
        let without_rotation = support.expected(Absent);
        let with_rotation = support.expected(Present);
        assert_eq!(
            actors.can_accept_shaft(stage, None),
            without_rotation == Present,
            "{stage:?}, head {:?}, without rotation",
            actors.head()
        );
        assert_eq!(
            actors.can_accept_shaft(stage, Some(&STILL_ROTATION)),
            with_rotation == Present,
            "{stage:?}, head {:?}, with rotation",
            actors.head()
        );
    }
}

struct RefusedRoster {
    proposed: Vec<StationActor>,
    refusal: RosterRefused,
}

#[test]
fn an_unadmitted_roster_is_refused_by_name() {
    let cases = [
        RefusedRoster {
            proposed: Vec::from([ordinary_door(), head(&HeadActor::Ridley(ridley()))]),
            refusal: RosterRefused::LateHead,
        },
        RefusedRoster {
            proposed: Vec::from([head(&HeadActor::Ridley(ridley())), head(&overlay())]),
            refusal: RosterRefused::SecondHead,
        },
        RefusedRoster {
            proposed: roster(None, STATION_SLOTS + 1),
            refusal: RosterRefused::OverCapacity,
        },
        RefusedRoster {
            proposed: Vec::from([StationActor::Room(RoomActor::MountedVent(MOUNTED))]),
            refusal: RosterRefused::VentWithoutOverlay,
        },
        RefusedRoster {
            proposed: roster(Some(head(&HeadActor::Ridley(ridley()))), STATION_SLOTS),
            refusal: RosterRefused::OverCapacity,
        },
    ];
    for RefusedRoster { proposed, refusal } in cases {
        assert_eq!(StationActors::new(proposed), Err(refusal));
    }
}

#[test]
fn the_walls_join_together_when_two_slots_are_free() {
    let occupants = STATION_SLOTS - 2;
    let mut actors = coasting_roster(occupants);
    let first = advance(&mut actors, start());
    assert_eq!(
        turns(&first),
        ascending(occupants),
        "new walls wait for the next pass"
    );
    let pair = walls();
    let tail = Vec::from_iter(actors.occupied().skip(occupants));
    assert_eq!(
        tail,
        [
            Occupied {
                slot: slot(30),
                occupant: &StationActor::Room(RoomActor::Door(pair.left)),
            },
            Occupied {
                slot: slot(31),
                occupant: &StationActor::Room(RoomActor::Door(pair.right)),
            },
        ]
    );
    let next = advance(&mut actors, start());
    assert_eq!(turns(&next), ascending(STATION_SLOTS));
}

#[test]
fn neither_wall_joins_when_one_slot_is_free() {
    let occupants = STATION_SLOTS - 1;
    let mut actors = coasting_roster(occupants);
    let frame = advance(&mut actors, start()).station;
    assert_eq!(frame.turns.first().and_then(ActorTurn::placed), None);
    assert_eq!(frame.goal, None);
    assert_eq!(actors.occupied().count(), occupants);
    assert_eq!(
        actors
            .doors()
            .position(|door| door.kind() != DoorKind::Door),
        None
    );
}

struct WallArrivalCase {
    count: usize,
    admitted: Option<PlacedWalls>,
}

fn wall_arrival_cases() -> [WallArrivalCase; 3] {
    [
        WallArrivalCase {
            count: 30,
            admitted: Some(walls()),
        },
        WallArrivalCase {
            count: 31,
            admitted: None,
        },
        WallArrivalCase {
            count: 32,
            admitted: None,
        },
    ]
}

#[test]
fn wall_arrival_and_the_next_warning_turn_agree_through_restore() {
    for case in wall_arrival_cases() {
        check_wall_arrival(case);
    }
}

fn check_wall_arrival(WallArrivalCase { count, admitted }: WallArrivalCase) {
    let mut live = coasting_roster(count);
    let mut resumed = restore(&live);
    let frame = advance(&mut live, start());
    assert_eq!(advance(&mut resumed, start()), frame);
    assert_eq!(resumed, live);
    assert_eq!(frame.station.turns.len(), count);
    assert_eq!(
        frame.station.turns.first().and_then(ActorTurn::placed),
        admitted
    );
    assert_eq!(frame.station.goal.is_some(), admitted.is_some());

    for actors in [&mut live, &mut resumed] {
        return_flyby(actors);
    }
    check_warning_arrival(count, admitted, live, resumed);
}

fn return_flyby(actors: &mut StationActors) {
    let ridley = actors.ridley_mut().unwrap();
    *ridley = CeresRidley {
        phase: RidleyPhase::Getaway(GetawayState::FlyingPast(FlybyProgress {
            shown: core::num::NonZeroUsize::MIN,
            scroll: Pair { x: 0, y: 0 },
            turn: FlybyTurn(1),
            beats: FlybyBeats::START,
        })),
        ..*ridley
    };
    let _ = advance(actors, start());
    assert_eq!(
        actors.ridley().unwrap().phase,
        RidleyPhase::Getaway(GetawayState::WarningReady)
    );
    assert_eq!(
        actors.warning(),
        None,
        "the returning flyby still owns the slot"
    );
}

fn check_warning_arrival(
    count: usize,
    admitted: Option<PlacedWalls>,
    mut live: StationActors,
    mut resumed: StationActors,
) {
    let mut restored = restore(&live);
    let &last = live.ridley().unwrap();
    let expected = advance(&mut live, start());
    assert_eq!(live.warning(), Some(WarningState::ready()));
    assert_eq!(live.last_ridley(), Some(&last));
    assert_eq!(
        turns(&expected),
        ascending(if admitted.is_some() {
            STATION_SLOTS
        } else {
            count
        })
    );
    for actors in [&mut resumed, &mut restored] {
        assert_eq!(advance(actors, start()), expected);
        assert_eq!(actors, &live);
    }
}

const MIXED_SHUTTER: Pair<Px> = Pair {
    x: Wrapping(0x80),
    ..PLACE
};

fn mixed_population() -> PopulationPlacement {
    let shutter = MIXED_SHUTTER;
    let entries = Population {
        entries: Vec::from([
            PopulationEntry {
                family: ActorFamily::Shutter,
                place: shutter,
            },
            PopulationEntry {
                family: DOOR_ENTRY,
                place: PLACE,
            },
        ]),
        random: RandomNumber(0),
    };
    let PopulationAnswer {
        placement: placed, ..
    } = answer_population(&entries, CALM, &colour_sets(), &door_fixture::reference())
        .expect("a door and a Shutter are admitted");
    placed
}

fn check_room_turn(room: &PopulationFrame, placed: &PopulationPlacement) {
    assert_eq!(room.station.turns.len(), 1);
    assert_eq!(room.station.blocking.len(), 1);
    assert_eq!(
        room.blocking
            .iter()
            .map(|box_| box_.centre)
            .collect::<Vec<_>>(),
        [PLACE, MIXED_SHUTTER]
    );
    assert_eq!(
        room.sound_offers.turns,
        [EffectOffer::new(
            CueId::Door,
            EffectOccasion::ShutterOpening
        )]
    );
    assert_eq!(room.supplementary.as_ref().unwrap().blocking(), []);
    assert_eq!(placed.supplementary.blocking().len(), 1);
}

#[test]
fn a_mixed_population_combines_starting_boxes_only_on_an_ordinary_room_turn() {
    let placed = mixed_population();
    let ordinary = FrameStart {
        presence: SamusPresence::InTheRoom,
        ..start()
    };
    let passage = start();
    let content = ShaftTurnContent::reference();
    let run = |start, scope| {
        take_population_turn(
            placed.actors.schedule(),
            &placed.supplementary,
            ScopedFrameStart { start, scope },
            &content.inputs(&placed.actors, Stage::Calm),
        )
        .unwrap()
        .frame
    };

    let room = run(ordinary, PopulationScope::Room);
    check_room_turn(&room, &placed);

    let during_passage = run(passage, PopulationScope::Room);
    assert_eq!(during_passage.blocking, during_passage.station.blocking);
    assert_eq!(during_passage.sound_offers.turns, []);
    assert_eq!(
        during_passage.supplementary.as_ref(),
        Some(&placed.supplementary)
    );

    let flyby = run(ordinary, PopulationScope::RidleyFlyby);
    assert_eq!(flyby.station, room.station);
    assert_eq!(flyby.blocking, flyby.station.blocking);
    assert_eq!(flyby.sound_offers.turns, []);
    assert_eq!(flyby.supplementary, None);
}

#[derive(Debug, PartialEq, Eq)]
enum SlottedVent {
    Unmounted(u8),
    Mounted(u8),
}

fn slotted_vent(turn: &ActorTurn) -> Option<SlottedVent> {
    let at = turn.at.ordinal();
    Some(match turn.vent()? {
        VentTurn::Unmounted { .. } => SlottedVent::Unmounted(at),
        VentTurn::Mounted(_) => SlottedVent::Mounted(at),
    })
}

#[test]
fn vent_turns_use_their_slots_among_other_actors() {
    let mut actors = StationActors::new(Vec::from([
        head(&overlay()),
        ordinary_door(),
        StationActor::Room(RoomActor::Vent(VENT)),
        ordinary_door(),
        StationActor::Room(RoomActor::MountedVent(MOUNTED)),
    ]))
    .unwrap();
    let frame = advance(&mut actors, start());
    assert_eq!(turns(&frame), ascending(5));
    assert_eq!(
        Vec::from_iter(frame.station.turns.iter().filter_map(slotted_vent)),
        [SlottedVent::Unmounted(2), SlottedVent::Mounted(4)],
        "expected an unmounted vent in slot 2 and a mounted vent in slot 4"
    );
    assert_eq!(
        actors
            .mounted_vents()
            .map(|vent| vent.slot)
            .collect::<Vec<_>>(),
        [slot(4)]
    );
}

#[test]
fn the_warning_takes_his_slot_and_its_turn_and_keeps_the_others() {
    let returned = CeresRidley {
        phase: RidleyPhase::Getaway(GetawayState::WarningReady),
        ..ridley()
    };
    let actors = StationActors::new(Vec::from([
        head(&HeadActor::Ridley(returned)),
        ordinary_door(),
        StationActor::Room(RoomActor::Vent(VENT)),
    ]))
    .unwrap();
    let content = ShaftTurnContent::reference();
    let words = content.words();
    let inputs = TurnInputs {
        warning: Some(visit(
            &words,
            &WarningInputs {
                mode: WarningTurnMode::Playing,
                ..held_warning()
            },
        )),
        ..content.inputs(&actors, Stage::Calm)
    };
    let first = check_warning_boundary(&actors, &inputs, HeadingHold::FULL);
    assert_eq!(turns(&first), ascending(3));
    let next = WarningState {
        phase: WarningPhase::Heading(HeadingHold::FULL),
        ..WarningState::ready()
    };
    check_warning_roster(&first, &returned, next);
    let _ = check_warning_boundary(&first.actors, &inputs, HeadingHold::FULL.spend().unwrap());
}

fn check_warning_boundary(
    actors: &StationActors,
    inputs: &TurnInputs<'_, u8>,
    left: HeadingHold,
) -> PopulationFrame {
    let supplementary = SupplementaryActors::empty();
    let start = ScopedFrameStart::room(in_the_room());
    let play = |roster: &StationActors| {
        take_population_turn(roster.schedule(), &supplementary, start, inputs).unwrap()
    };
    let live = play(actors);
    assert_eq!(
        play(&restore(actors)),
        live,
        "live and restored head reports"
    );
    let state = live
        .frame
        .actors
        .warning()
        .expect("the warning took the slot");
    assert_eq!(state.phase, WarningPhase::Heading(left), "one heading turn");
    let effects = match live.head {
        Some(HeadReport::Warning {
            state: after,
            effects,
        }) if state == after => Some(effects),
        _ => None,
    }
    .expect("the replacement reported its own turn");
    check_heading_effects(&effects, left);
    live.frame
}

fn check_heading_effects(effects: &actors::warning::WarningEffects<'_, u8>, left: HeadingHold) {
    let first = left == HeadingHold::FULL;
    assert_eq!(
        effects.music.is_some(),
        first,
        "music only on the first turn"
    );
    assert_eq!(
        effects.picture.colours.len(),
        if first { 4 } else { 0 },
        "first palette copies"
    );
}

#[test]
fn only_a_warning_requires_warning_content() {
    let fixture = ShaftTurnContent::reference();
    let mut live = coasting_roster(1);
    return_flyby(&mut live);
    let before = restore(&live);
    let inputs = fixture.inputs(&live, Stage::Calm);
    let denied = take_population_turn(
        live.schedule(),
        &SupplementaryActors::empty(),
        ScopedFrameStart::room(start()),
        &inputs,
    );
    assert_eq!(denied, Err(PopulationRefusal::Warning));
    assert_eq!(live, before);
}

fn visit<'a>(words: &'a WarningContent<'a, u8>, waiting: &WarningInputs) -> WarningVisit<'a, u8> {
    WarningVisit {
        content: words,
        mode: waiting.mode,
        fade_steps: waiting.fade_steps,
        language: waiting.language,
        foreground: waiting.foreground,
    }
}

fn check_warning_roster(frame: &PopulationFrame, returned: &CeresRidley, next: WarningState) {
    let current_actors = &frame.actors;
    assert_eq!(current_actors.warning(), Some(next));
    assert_eq!(current_actors.ridley(), None);
    assert_eq!(current_actors.last_ridley(), Some(returned));
    assert_eq!(
        Vec::from_iter(frame.station.colours()),
        [&ShownColours::Glow]
    );
    let vent = Vent {
        phase: VentPhase::AwaitingFirstPuff(FirstPuffWait::new(1).unwrap()),
        ..VENT
    };
    assert_eq!(
        current_actors.get(slot(2)),
        Some(&StationActor::Room(RoomActor::Vent(vent)))
    );
    assert_eq!(current_actors.get(slot(3)), None);
}

impl SavedRoster {
    fn actors(&self) -> StationActors {
        StationActors::new(
            self.head
                .as_ref()
                .map(head)
                .into_iter()
                .chain(self.rest.iter().copied().map(StationActor::Room))
                .collect(),
        )
        .unwrap()
    }
}

fn saved_cases() -> [SavedRoster; 5] {
    let door = RoomActor::Door(door(DoorVariant::DoorRight, Stage::Calm));
    let ready = CeresRidley {
        phase: RidleyPhase::Getaway(GetawayState::WarningReady),
        ..ridley()
    };
    [
        SavedRoster {
            head: None,
            rest: Vec::new(),
        },
        SavedRoster {
            head: None,
            rest: ::std::vec::Vec::from([door, RoomActor::Vent(VENT)]),
        },
        SavedRoster {
            head: Some(HeadActor::Ridley(ridley())),
            rest: ::std::vec::Vec::from([door, RoomActor::Vent(VENT)]),
        },
        SavedRoster {
            head: Some(HeadActor::Warning {
                state: WarningState::ready(),
                last: ready,
            }),
            rest: Vec::from([door]),
        },
        SavedRoster {
            head: Some(overlay()),
            rest: Vec::from([door, RoomActor::Vent(VENT), RoomActor::MountedVent(MOUNTED)]),
        },
    ]
}

#[test]
fn the_roster_saves_its_payloads_in_the_head_and_rest_form() {
    for roster in saved_cases() {
        let actors = roster.actors();
        let saved = toml::to_string(&actors).unwrap();
        assert_eq!(saved, toml::to_string(&roster).unwrap(), "{roster:?}");
        assert_eq!(restore(&actors), actors, "{roster:?}");
    }
}

#[test]
fn a_restored_roster_continues_as_the_saved_one_would() {
    for roster in saved_cases() {
        let mut kept = roster.actors();
        let mut restored: StationActors =
            toml::from_str(&toml::to_string(&roster).unwrap()).unwrap();
        for _ in 0..2 {
            assert_eq!(
                advance(&mut restored, start()),
                advance(&mut kept, start()),
                "{roster:?}"
            );
            assert_eq!(restored, kept, "{roster:?}");
        }
    }
}

fn vents(count: usize) -> Vec<RoomActor> {
    core::iter::repeat_n(RoomActor::Vent(VENT), count).collect()
}

fn overfull_rosters() -> [SavedRoster; 4] {
    [
        SavedRoster {
            head: Some(HeadActor::Lights),
            rest: vents(STATION_SLOTS),
        },
        SavedRoster {
            head: None,
            rest: vents(STATION_SLOTS + 1),
        },
        SavedRoster {
            head: Some(HeadActor::Lights),
            rest: ::std::vec::Vec::from([RoomActor::MountedVent(MOUNTED)]),
        },
        SavedRoster {
            head: Some(HeadActor::Warning {
                state: WarningState::ready(),
                last: ridley(),
            }),
            rest: Vec::new(),
        },
    ]
}

fn check_full_rosters() {
    let admitted = [
        SavedRoster {
            head: Some(HeadActor::Lights),
            rest: vents(STATION_SLOTS - 1),
        },
        SavedRoster {
            head: None,
            rest: vents(STATION_SLOTS),
        },
    ];
    for roster in admitted {
        let saved = toml::to_string(&roster).unwrap();
        let restored: StationActors = toml::from_str(&saved).unwrap();
        assert_eq!(restored.occupied().count(), STATION_SLOTS, "{roster:?}");
    }
}

#[test]
fn a_saved_roster_the_slots_cannot_hold_is_refused() {
    for roster in overfull_rosters() {
        let saved = toml::to_string(&roster).unwrap();
        assert_eq!(
            toml::from_str::<StationActors>(&saved)
                .ok()
                .map(|actors| actors.occupied().count()),
            None,
            "{roster:?}"
        );
    }
    check_full_rosters();
    for incompatible in [
        "head = \"Door\"\nrest = []\n",
        "rest = [\"Ridley\"]\n",
        "head = \"Ridley\"\nrest = []\n",
        "head = \"Lights\"\n",
    ] {
        assert_eq!(
            toml::from_str::<StationActors>(incompatible)
                .ok()
                .map(|actors| actors.occupied().count()),
            None,
            "{incompatible}"
        );
    }
}

struct ShaftTurnContent {
    english: WarningEnglishProgram,
    glow: render::colour_effects::ColourEffect<render::ColourBand>,
    beacon: render::colour_effects::ColourEffect<render::ColourBand>,
    ridley: RidleyContent,
    vents: VentContent,
    doors: DoorProgram,
    overlay: OverlayProgram,
    rules: Rules,
}

impl ShaftTurnContent {
    fn reference() -> Self {
        Self {
            ridley: content(),
            english: english_cell(),
            glow: actors::warning::picture::heading_glow(
                ActorOwner(7),
                &std::array::repeat(std::array::repeat(Colour::BLACK)),
            )
            .unwrap(),
            beacon: render::colour_effects::ColourEffect::samples(
                render::ColourBand::within_set(ActorOwner(7), 9, 6).unwrap(),
                std::iter::repeat_n(Vec::from([Colour::BLACK; 6]), 8),
                render::colour_effects::Ending::Repeat,
            )
            .unwrap(),
            vents: vent_fixture::vent_content(),
            doors: door_fixture::reference(),
            overlay: overlay_program(),
            rules: Rules::default(),
        }
    }

    fn words(&self) -> WarningContent<'_, u8> {
        WarningContent {
            schedule: &[&[]],
            heading: &[],
            subtitle: None,
            english: &self.english,
            glow: &self.glow,
        }
    }

    fn inputs(&self, actors: &StationActors, stage: Stage) -> TurnInputs<'_, u8> {
        TurnInputs {
            head: HeadInputs {
                fight: Fight {
                    samus_energy: 99,
                    hits_taken: 0,
                },
                passage: RidleyPassage::Clear,
                finished: GameFrames(1),
                picture: FightPictureInputs::LEFT_UNHURT,
            },
            ridley_content: &self.ridley,
            door_program: &self.doors,
            vent_content: &self.vents,
            overlay_program: &self.overlay,
            owners: colour_sets().owners,
            warning: None,
            lights: if actors.has_lights() {
                Some(LightsInputs {
                    beacon: &self.beacon,
                    finished_frames: 0,
                    fade_steps_taken: FadeSteps::NONE,
                    stage,
                })
            } else {
                None
            },
            camera: PLACE,
            contact: None,
            view: Some(ShaftView {
                pivot: PLACE,
                matrix: [256, 0, 0, 256],
            }),
            drawn: 0,
            rules: self.rules,
        }
    }

    fn escape_inputs(&self, actors: &StationActors) -> TurnInputs<'_, u8> {
        self.inputs(actors, Stage::Escape)
    }
}

#[test]
fn incomplete_turn_inputs_leave_all_slots_untouched() {
    let actors = StationActors::new(Vec::from([
        head(&overlay()),
        ordinary_door(),
        StationActor::Room(RoomActor::MountedVent(MOUNTED)),
    ]))
    .unwrap();
    let before = actors.clone();
    let content = ShaftTurnContent::reference();
    let inputs = TurnInputs {
        view: None,
        ..content.escape_inputs(&actors)
    };
    assert_eq!(
        isolated_room_turn(&actors, start(), inputs),
        None,
        "the isolated room turn is refused"
    );
    assert_eq!(actors, before);
}

#[test]
fn the_overlay_burst_changes_the_following_door_shake() {
    let actors = StationActors::new(roster(Some(head(&overlay())), 1)).unwrap();
    let start = FrameStart {
        progress: StationProgress {
            stage: Stage::Escape,
            ..CALM
        },
        ..start()
    };
    let rules = Rules::default();
    let content = ShaftTurnContent::reference();
    let inputs = TurnInputs {
        drawn: 0x100,
        ..content.escape_inputs(&actors)
    };
    let run = |population| isolated_room_turn(population, start, inputs).unwrap();
    let opening = run(&actors);
    assert_eq!(opening.station.random, 0);
    assert_eq!(
        opening.station.shake.map(|shake| shake.start.shake),
        Some(rules.strong)
    );
    assert_eq!(opening.overlay.unwrap().burst, None);
    let rumble = run(&opening.actors);
    assert_eq!(
        rumble.station.turns.first().and_then(ActorTurn::drew),
        Some(0x100)
    );
    assert_eq!(rumble.station.random, 0x100);
    assert_eq!(
        rumble
            .station
            .shake
            .map(|shake| (shake.by, shake.start.shake)),
        Some((slot(1), rules.small))
    );
    assert_ne!(rumble.overlay.unwrap().burst, None, "a burst starts");
}

const fn steam_target() -> SamusTarget {
    SamusTarget {
        position: PLACE,
        body: Pair {
            x: Wrapping(1),
            y: Wrapping(1),
        },
        protection: 0,
    }
}

#[test]
fn the_first_steam_touch_wins_in_slot_order() {
    let actors = StationActors::new(Vec::from([
        StationActor::Room(RoomActor::Vent(VENT)),
        ordinary_door(),
        StationActor::Room(RoomActor::Vent(VENT)),
    ]))
    .unwrap();
    let start = FrameStart {
        presence: SamusPresence::InTheRoom,
        ..start()
    };
    let content = ShaftTurnContent::reference();
    let calm = content.inputs(&actors, Stage::Calm);
    let inputs = TurnInputs {
        contact: Some(steam_target()),
        ..calm
    };
    let frame = isolated_room_turn(&actors, start, inputs).unwrap();
    assert_eq!(
        frame.station.hit.map(|hit| (hit.by, hit.worth)),
        Some((slot(0), 0))
    );
    assert_eq!(
        frame
            .station
            .steam_hit(&frame.actors)
            .map(|hit| (hit.side, hit.push.get())),
        Some((Side::Right, 5))
    );
    let later = frame.station.turns.get(2).unwrap();
    assert_eq!(later.vent().and_then(VentTurn::touch), None);
    assert_eq!(later.hit, None);
}

fn shaking_vent(vent: MountedVent, shake: u16) -> StationActor {
    StationActor::Room(RoomActor::MountedVent(MountedVent {
        clock: ActorClock {
            count: vent.clock.count,
            shake,
        },
        ..vent
    }))
}

struct VentClockExpectation {
    clock_frame: u8,
    count: u16,
    without_refresh: u16,
    with_refresh: u16,
}

const VENT_CLOCKS: [VentClockExpectation; 4] = [
    VentClockExpectation {
        clock_frame: 2,
        count: 0,
        without_refresh: 1,
        with_refresh: 1,
    },
    VentClockExpectation {
        clock_frame: 4,
        count: 1,
        without_refresh: 1,
        with_refresh: 2,
    },
    VentClockExpectation {
        clock_frame: 5,
        count: 1,
        without_refresh: 0,
        with_refresh: 2,
    },
    VentClockExpectation {
        clock_frame: 6,
        count: 1,
        without_refresh: 1,
        with_refresh: 2,
    },
];

#[test]
fn mounted_vent_pictures_use_the_actual_slot_and_visits() {
    let content = vent_fixture::vent_content();
    let actors = mounted_station(&content);
    check_mounted_pictures(actors, &content);
}

fn mounted_station(content: &VentContent) -> StationActors {
    let puff = Vent {
        phase: VentPhase::Playing(
            content
                .programs
                .for_facing(VENT.facing)
                .puff_cursor(1, Frames::of::<3>())
                .unwrap(),
        ),
        ..VENT
    };
    let at_x = |x| Vent {
        position: Pair {
            x: Wrapping(x),
            ..PLACE
        },
        ..puff
    };
    let outside = at_x(900);
    let clipped = at_x(300);
    StationActors::new(Vec::from([
        head(&overlay()),
        StationActor::Room(RoomActor::Vent(puff)),
        shaking_vent(MountedVent::new(outside), 1),
        ordinary_door(),
        shaking_vent(MountedVent::new(puff), 2),
        shaking_vent(MountedVent::new(clipped), 1),
        shaking_vent(MOUNTED, 1),
    ]))
    .unwrap()
}

fn check_vent_clocks(placed_actors: &mut StationActors, refresh: ActorShake) {
    for VentClockExpectation {
        clock_frame,
        count,
        without_refresh,
        with_refresh,
    } in VENT_CLOCKS
    {
        let shake = match refresh {
            ActorShake::Unasked => without_refresh,
            ActorShake::Asked => with_refresh,
        };
        let clock = placed_actors
            .mounted_vent_mut(slot(clock_frame))
            .unwrap()
            .clock;
        assert_eq!((clock.count, clock.shake), (count, shake));
    }
}

const MOUNTED_VENT_STYLE: VentDrawStyle = VentDrawStyle {
    depth: SpriteActorDepth::new(1).unwrap(),
    rank: SpriteRank::of::<0>(),
    owner: render::ColourOwner::Common,
    art_base: SpriteArtBase::ZERO,
    placing: Placing::Wrapping,
    clip: SpriteClip::Wraps,
};

fn invalid_turns(turns: &[ActorTurn]) -> [Vec<ActorTurn>; 2] {
    let incomplete: Vec<ActorTurn> = turns
        .iter()
        .filter(|turn| turn.at != slot(4))
        .cloned()
        .collect();
    let duplicate = incomplete
        .iter()
        .find(|turn| turn.at == slot(2))
        .unwrap()
        .clone();
    let duplicated = incomplete.iter().cloned().chain([duplicate]).collect();
    [incomplete, duplicated]
}

fn mounted_views() -> ShaftDrawViews {
    let draw_camera = Pair {
        x: PLACE.x - Wrapping(200),
        ..PLACE
    };
    ShaftDrawViews {
        before: PreScrollView(PLACE.into()),
        draw: DrawView(draw_camera.into()),
        refresh: ActorShake::Unasked,
    }
}

fn check_mounted_pictures(mut actors: StationActors, content: &VentContent) {
    let mut frame = advance(&mut actors, start());
    let overlay = ShownOverlay {
        turn: frame.overlay.unwrap(),
        radius: 0,
    };
    let view = mounted_views();
    let drawing = VentDrawing {
        views: view,
        content,
        style: MOUNTED_VENT_STYLE,
    };
    for invalid in invalid_turns(&frame.station.turns) {
        assert_eq!(
            ActorPictures::resolve(&mut frame.actors, overlay, &invalid, &drawing),
            None
        );
        assert_eq!(frame.actors, actors);
    }
    for refresh in [ActorShake::Unasked, ActorShake::Asked] {
        let mut placed_actors = actors.clone();
        let pictures = ActorPictures::resolve(
            &mut placed_actors,
            overlay,
            &frame.station.turns,
            &VentDrawing {
                views: ShaftDrawViews { refresh, ..view },
                ..drawing
            },
        )
        .unwrap();
        let [VentPicture { slot: at, request }] = pictures
            .vents
            .as_array::<1>()
            .expect("one visible mounted vent");
        assert_eq!((*at, request.place.x), (slot(4), 201));
        check_vent_clocks(&mut placed_actors, refresh);
    }
}

fn is_closed_show(row: &Step<DoorFamily>, variant: DoorVariant) -> bool {
    matches!(row, Step::Show { shows, .. }
        if shows.variant() == variant && shows.presentation().phase == Phase::Closed)
}

fn door_before_opening(program: &DoorProgram) -> StationActor {
    let variant = DoorVariant::DoorRight;
    let index = program
        .rows()
        .steps()
        .iter()
        .position(|row| is_closed_show(row, variant))
        .unwrap();
    StationActor::Room(RoomActor::Door(CeresDoor {
        variant,
        position: PLACE,
        cursor: Cursor {
            at: At::On(StepIndex(index)),
            hold: Frames::ONE,
            counter: None,
        },
    }))
}

fn rumbling_shaft(doors: &DoorProgram) -> StationActors {
    let placed_overlay = place_shaft_overlay(Stage::Escape, PLACE).overlay;
    let overlay = ShaftOverlay {
        phase: ShaftOverlayPhase::Rumbling {
            remaining: RumbleTurns::MAX,
            wait: BurstWait::ZERO,
            point: BurstPoint::First,
        },
        ..placed_overlay
    };
    StationActors::new(Vec::from([
        head(&HeadActor::Overlay(overlay)),
        door_before_opening(doors),
    ]))
    .unwrap()
}

fn in_the_room() -> FrameStart {
    FrameStart {
        presence: SamusPresence::InTheRoom,
        ..start()
    }
}

fn placed_shutter(doors: &DoorProgram) -> PopulationPlacement {
    let PopulationAnswer {
        placement: placed, ..
    } = answer_population(
        &population(&[ActorFamily::Shutter]),
        CALM,
        &colour_sets(),
        doors,
    )
    .unwrap();
    placed
}

fn check_culled_burst(room: &PopulationFrame) {
    let burst = room.overlay.and_then(|shown| shown.burst).unwrap();
    assert_eq!(burst.particle, RumbleParticle::Smoke);
    let smoke = EffectShow {
        figure: FigureId(0),
        hold: Frames::ONE,
    };
    let clips: EffectClips = EnumMap::from_array([
        EffectClip::showing(smoke, &[]),
        EffectClip::showing(smoke, &[]),
    ]);
    let mut particles = EffectSlots::default();
    particles.accept(&[Burst {
        kind: BurstKind::Smoke,
        centre: burst.centre.into(),
    }]);
    assert_ne!(particles.places().iter().position(Option::is_some), None);
    particles.advance(PreScrollView(RoomPoint { x: 0x400, y: 0x400 }), &clips);
    assert_eq!(particles.places().iter().position(Option::is_some), None);
}

#[test]
fn shaft_and_door_offers_precede_shutter_even_when_the_burst_is_culled() {
    let content = ShaftTurnContent::reference();
    let placed = placed_shutter(&content.doors);
    let actors = rumbling_shaft(&content.doors);
    let ordinary = in_the_room();
    let shaft = EffectOffer::usual(CueId::ShaftExplosion);
    let door = EffectOffer::usual(CueId::Door);
    let shutter = EffectOffer::new(CueId::Door, EffectOccasion::ShutterOpening);
    let run = |population: &StationActors, supplementary, start| {
        take_population_turn(
            population.schedule(),
            supplementary,
            ScopedFrameStart::room(start),
            &content.escape_inputs(population),
        )
        .unwrap()
        .frame
    };
    let room = run(&actors, &placed.supplementary, ordinary);
    assert_eq!(room.sound_offers.turns, [shaft, door, shutter]);
    let door_runs = room.station.door_runs();
    assert_eq!(door_runs.first().expect("a door run").sounds, [door]);

    check_culled_burst(&room);
    assert_eq!(room.sound_offers.turns, [shaft, door, shutter]);

    let passage = start();
    let during_passage = run(&actors, &placed.supplementary, passage);
    assert_eq!(during_passage.sound_offers.turns, [shaft, door]);
    assert_eq!(
        during_passage.supplementary.as_ref(),
        Some(&placed.supplementary),
    );
    let afterwards = run(&room.actors, room.supplementary.as_ref().unwrap(), ordinary);
    assert_eq!(afterwards.sound_offers.turns, []);
}

struct RidleyOfferCase {
    boss: CeresRidley,
    turn_cue: Option<CueId>,
    opportunity: RoomLayerOrder,
}

fn moving_ridleys(baby: Baby) -> [CeresRidley; 2] {
    let roaring = CeresRidley {
        phase: RidleyPhase::Roaring {
            wait: RemainingTurns::FULL,
        },
        picture: Some(RidleyPicture {
            program: PictureProgramKind::Roar,
            progress: PictureProgress::Timed(Cursor {
                at: At::On(StepIndex(0)),
                hold: Frames::ONE,
                counter: None,
            }),
        }),
        baby,
        ..ridley()
    };
    let loose_tail = FlightTail::comes_loose(roaring.position);
    let tail = FlightTail {
        pace: SwingPace::Whip,
        swish: SwishRuns::new(15).unwrap(),
        ..loose_tail
    };
    let flying = CeresRidley {
        phase: RidleyPhase::InFlight(FlightPhase::Rising),
        picture: Some(RidleyPicture {
            program: PictureProgramKind::Takeoff,
            progress: PictureProgress::Settled,
        }),
        flight_tail: Some(tail),
        baby,
        ..ridley()
    };
    [roaring, flying]
}

fn check_offer_case(case: &RidleyOfferCase, baby: Baby, content: &RidleyContent, rules: Rules) {
    let &RidleyOfferCase {
        boss,
        turn_cue,
        opportunity,
    } = case;
    let cry = EffectOffer::usual(CueId::CeresBabyCry);
    let with_baby = CeresRidley { baby, ..boss };
    let run = ridley_run(&with_baby, content, rules);
    assert_eq!(
        run.sounds.as_slice(),
        turn_cue.map(EffectOffer::usual).as_slice()
    );
    assert_eq!(
        run.baby_picture_sound(),
        Some(PictureCry {
            order: opportunity,
            cry
        })
    );
    assert_ne!(run.colours, None, "the run names its colours");
    check_frame_offers(case, with_baby, &run);
}

fn check_frame_offers(case: &RidleyOfferCase, with_baby: CeresRidley, run: &RidleyRun) {
    let &RidleyOfferCase {
        turn_cue,
        opportunity,
        ..
    } = case;
    let cry = EffectOffer::usual(CueId::CeresBabyCry);
    let frame = checked_ridley_turn(with_baby, run);
    let turn_cry = if opportunity == RoomLayerOrder::Before {
        Some(cry)
    } else {
        None
    };
    let turn = turn_cue.map(EffectOffer::usual).into_iter().chain(turn_cry);
    assert_eq!(
        frame.sound_offers.turns,
        turn.collect::<Vec<_>>(),
        "the turn offers its cue and cry"
    );
    let picture = if opportunity == RoomLayerOrder::After {
        Some(cry)
    } else {
        None
    };
    assert_eq!(frame.sound_offers.picture.as_slice(), picture.as_slice());
}

fn checked_ridley_turn(with_baby: CeresRidley, run: &RidleyRun) -> PopulationFrame {
    let actors = StationActors::new(roster(Some(head(&HeadActor::Ridley(with_baby))), 0)).unwrap();
    let fixture = ShaftTurnContent::reference();
    let inputs = fixture.inputs(&actors, Stage::Escape);
    let taken = take_population_turn(
        actors.schedule(),
        &SupplementaryActors::empty(),
        ScopedFrameStart::room(start()),
        &inputs,
    )
    .unwrap();
    assert_eq!(
        taken.head,
        Some(HeadReport::Ridley(Box::new(run.clone()))),
        "the visited Ridley supplies the report"
    );
    taken.frame
}

#[test]
fn ridley_offers_the_roar_or_swish_before_the_babys_cry() {
    let content = content();
    let baby = Baby {
        cursor: Some(Cursor {
            at: At::On(BabyFigure::Fidget(7).step(&content.baby_program).unwrap()),
            hold: Frames::ONE,
            counter: None,
        }),
        position: None,
    };
    let [roaring, flying] = moving_ridleys(baby);
    let rules = Rules::default();
    let cases = [
        RidleyOfferCase {
            boss: ridley(),
            turn_cue: None,
            opportunity: RoomLayerOrder::Before,
        },
        RidleyOfferCase {
            boss: roaring,
            turn_cue: Some(CueId::RidleyRoar),
            opportunity: RoomLayerOrder::After,
        },
        RidleyOfferCase {
            boss: flying,
            turn_cue: Some(CueId::TailSwish),
            opportunity: RoomLayerOrder::After,
        },
    ];
    for case in cases {
        check_offer_case(&case, baby, &content, rules);
    }
}

fn english_cell() -> WarningEnglishProgram {
    WarningEnglishProgram {
        cells: Program(Vec::from([
            clip::show(
                WarningEnglishCell::Letter {
                    glyph: PositionedGlyph {
                        cell: Pair { x: 0, y: 0 },
                        glyph: Look::unflipped(Picture::new(1).unwrap()),
                    },
                    stroke: WarningStroke::Offered,
                },
                Frames::of::<3>(),
            ),
            Step::End,
        ])),
        terminal_rest: WarningTerminalRest::new(0).unwrap(),
    }
}

fn warning_roster(warning: WarningState) -> StationActors {
    let returned = CeresRidley {
        phase: RidleyPhase::Getaway(GetawayState::WarningReady),
        ..ridley()
    };
    StationActors::new(roster(
        Some(head(&HeadActor::Warning {
            state: warning,
            last: returned,
        })),
        0,
    ))
    .unwrap()
}

fn check_stroke_turn(
    actors: &StationActors,
    next: WarningState,
    mode: &WarningInputs,
    stroke: Option<EffectOffer>,
) -> StationActors {
    let content = ShaftTurnContent::reference();
    let words = content.words();
    let turns = TurnInputs {
        warning: Some(visit(&words, mode)),
        ..content.escape_inputs(actors)
    };
    let frame = isolated_room_turn(actors, start(), turns).unwrap();
    assert_eq!(
        frame.actors.warning(),
        Some(next),
        "the visited warning advances"
    );
    assert_eq!(
        frame.sound_offers.turns,
        stroke.as_slice(),
        "the warning offers once"
    );
    frame.actors
}

fn held_warning() -> WarningInputs {
    let colours = WarningColourPair {
        slot_one: Colour::BLACK,
        slot_three: Colour::BLACK,
    };
    WarningInputs {
        mode: WarningTurnMode::Held,
        finished: GameFrames(1),
        fade_steps: FadeSteps::NONE,
        language: Language::English,
        foreground: WarningForeground {
            palette_zero: colours,
            palette_one: colours,
        },
    }
}

#[test]
fn an_audible_warning_cell_offers_once_in_its_roster_turn() {
    let warning = WarningState {
        phase: WarningPhase::Typing(WarningTypingProgress::Running(clip::START)),
        ..WarningState::ready()
    };
    let actors = warning_roster(warning);
    let fixture = ShaftTurnContent::reference();
    let words = fixture.words();
    let waiting = held_warning();
    let mut next = warning;
    let held = step_warning(&mut next, waiting, &words);
    assert_eq!(held.stroke, None);
    assert_eq!(next, warning);
    let after_hold = check_stroke_turn(&actors, next, &waiting, held.stroke);

    let playing = WarningInputs {
        mode: WarningTurnMode::Playing,
        ..waiting
    };
    let typed = step_warning(&mut next, playing, &words);
    assert_eq!(typed.picture.text().count(), 1);
    assert_eq!(typed.stroke, Some(EffectOffer::usual(CueId::WarningStroke)));
    let after_cell = check_stroke_turn(&after_hold, next, &playing, typed.stroke);
    let holding = step_warning(&mut next, playing, &words);
    assert_eq!(holding.stroke, None);
    assert_eq!(holding.picture.text().count(), 0);
    let _ = check_stroke_turn(&after_cell, next, &playing, holding.stroke);
}

#[test]
fn the_first_flyby_picture_publishes_stage_and_offer() {
    let ready = CeresRidley {
        phase: RidleyPhase::GETAWAY_START,
        ..ridley()
    };
    let mut actors = StationActors::new(roster(Some(head(&HeadActor::Ridley(ready))), 0)).unwrap();
    let first = advance(&mut actors, start());
    assert_eq!(
        first.sound_offers.late_room,
        [EffectOffer::usual(CueId::RidleyGetaway)]
    );
    assert_eq!(first.station.progress.stage, Stage::Getaway);
    assert_eq!(advance(&mut actors, start()).sound_offers.late_room, []);
}

#[test]
fn saved_fades_require_an_existing_eye_or_a_remaining_body_sample() {
    use core::num::NonZeroU16;
    let content = content();
    let saved = |phase| CeresRidley { phase, ..ridley() }.restore(&content);
    let eye = |shown| RidleyPhase::EyeFading {
        steps: NonZeroU16::new(shown).unwrap(),
    };
    let body = |sets| RidleyPhase::BodyFading { sets, runs: 0 };
    assert_eq!(saved(eye(2)), None);
    assert_eq!(saved(body(4)), None);
    let transition = ridley_run(&saved(eye(1)).unwrap(), &content, Rules::default());
    assert_eq!(transition.fade, None);
    assert_eq!(transition.ridley.phase, body(0));
}

#[test]
fn restored_body_finishes_with_the_last_colours_music_and_tangibility_on_the_same_turn() {
    let content = content();
    let rules = Rules {
        pace: core::num::NonZeroU8::new(3).unwrap(),
        ..Rules::default()
    };
    let tangible = |phase: RidleyPhase| Some(phase).filter(|p| p.is_tangible());
    let mut last = CeresRidley {
        phase: RidleyPhase::BodyFading { sets: 3, runs: 0 },
        ..ridley()
    }
    .restore(&content)
    .unwrap();
    for runs in [1, 2] {
        let held = ridley_run(&last, &content, rules);
        assert_eq!(held.fade, None);
        assert_eq!(held.music, None);
        last = held.ridley.restore(&content).unwrap();
        assert_eq!(last.phase, RidleyPhase::BodyFading { sets: 3, runs });
        assert_eq!(tangible(last.phase), None);
    }
    let finished = ridley_run(&last, &content, rules);
    assert_eq!(
        finished.fade,
        Some(actors::bosses::ridley::waking::Fade::Body(StepIndex(3)))
    );
    let theme = sound::MusicChange::Track(sound::MusicTrack::STATION_THEME);
    assert_eq!(finished.music, Some(sound::MusicRequest::usual(theme)));
    assert_eq!(
        tangible(finished.ridley.phase),
        Some(RidleyPhase::ReadyToRoar {
            wait: RemainingTurns::FULL,
        })
    );
}

#[test]
fn ridley_and_the_following_door_read_the_same_opening_random_word() {
    let boss = CeresRidley {
        phase: RidleyPhase::ReadyToRoar {
            wait: RemainingTurns::FULL,
        },
        ..ridley()
    };
    let actors =
        StationActors::new(Vec::from([head(&HeadActor::Ridley(boss)), ordinary_door()])).unwrap();
    let fixture = ShaftTurnContent::reference();
    let rules = fixture.rules;
    for (random, curl, shake) in [
        (0, boss.curl.get(), rules.strong),
        (u16::MAX, 23, rules.small),
    ] {
        let opening = FrameStart {
            random,
            progress: StationProgress {
                stage: Stage::Escape,
                ..CALM
            },
            ..in_the_room()
        };
        let frame = isolated_room_turn(&actors, opening, fixture.escape_inputs(&actors)).unwrap();
        assert_eq!(frame.actors.ridley().unwrap().curl.get(), curl);
        assert_eq!(frame.station.random, random);
        assert_eq!(
            frame
                .station
                .shake
                .map(|request| (request.by, request.start.shake)),
            Some((slot(1), shake))
        );
    }
}

#[test]
fn a_mixed_escape_turn_consumes_the_draw_before_the_door_and_keeps_first_contact() {
    let fixture = ShaftTurnContent::reference();
    let shutter = placed_shutter(&fixture.doors);
    let actors = mixed_shaft(&fixture.doors);
    let saved = restore(&actors);
    let run = |roster: &StationActors| mixed_escape_turn(roster, shutter.supplementary, &fixture);
    let direct = run(&actors);
    assert_eq!(run(&saved), direct);
    assert_eq!(direct.station.random, 0x100);
    assert_eq!(
        direct
            .station
            .shake
            .map(|shake| (shake.by, shake.start.shake)),
        Some((slot(1), fixture.rules.small))
    );
    assert_eq!(turns(&direct), ascending(4));
    assert_eq!(direct.station.hit.map(|touch| touch.by), Some(slot(2)));
    assert_eq!(
        direct
            .station
            .turns
            .get(3)
            .unwrap()
            .vent()
            .and_then(VentTurn::touch),
        None
    );
    assert_eq!(
        direct
            .actors
            .vents()
            .map(|vent| vent.phase)
            .collect::<Vec<_>>(),
        [VentPhase::AwaitingFirstPuff(FirstPuffWait::new(1).unwrap()); 2]
    );
    check_mixed_start(&actors, shutter.supplementary, &fixture, &direct);
}

fn mixed_shaft(doors: &DoorProgram) -> StationActors {
    let shaft = rumbling_shaft(doors);
    let vent = StationActor::Room(RoomActor::Vent(VENT));
    StationActors::new(
        shaft
            .occupied()
            .map(|entry| entry.occupant.clone())
            .chain([vent.clone(), vent])
            .collect(),
    )
    .unwrap()
}

fn mixed_escape_turn(
    actors: &StationActors,
    supplementary: SupplementaryActors,
    fixture: &ShaftTurnContent,
) -> PopulationFrame {
    let inputs = TurnInputs {
        drawn: 0x100,
        contact: Some(steam_target()),
        ..fixture.escape_inputs(actors)
    };
    let ordinary = FrameStart {
        progress: StationProgress {
            stage: Stage::Escape,
            ..CALM
        },
        ..in_the_room()
    };
    take_population_turn(
        actors.schedule(),
        &supplementary,
        ScopedFrameStart::room(ordinary),
        &inputs,
    )
    .unwrap()
    .frame
}

fn check_mixed_start(
    actors: &StationActors,
    supplementary: SupplementaryActors,
    fixture: &ShaftTurnContent,
    room: &PopulationFrame,
) {
    let expected: Vec<_> = actors
        .blocking(&fixture.rules, &fixture.doors)
        .into_iter()
        .chain(supplementary.blocking())
        .collect();
    assert_eq!(expected.len(), 2, "both barriers at frame start");
    assert_eq!(
        room.blocking, expected,
        "blocking is captured before opening"
    );
    assert_eq!(
        room.supplementary.as_ref().unwrap().blocking(),
        [],
        "the shutter opened"
    );
    assert_eq!(
        room.sound_offers.turns,
        [
            EffectOffer::usual(CueId::ShaftExplosion),
            EffectOffer::usual(CueId::Door),
            EffectOffer::new(CueId::Door, EffectOccasion::ShutterOpening),
        ],
        "slot offers precede supplementary offers"
    );
}
