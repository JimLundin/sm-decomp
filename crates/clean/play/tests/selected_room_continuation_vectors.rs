#![cfg(test)]

use core::num::Wrapping;
use hud::{
    Countdown, CountdownAnswer, CountdownExpiry, CountdownPicture, Dropped, FrameOutputs, HudState,
    MapCellSet, MiniMapWake, NewArea, OutOfPlayInputs, PassageDraws, Selection,
};
use play::{
    OrdinaryDoors, OrdinaryRoom, OrdinarySamples, PassageRoom, PassageSamples, ordinary_doors,
    ordinary_samples, passage_samples, room_camera_subject,
};
use player::movement::Samus;
use player::pose::{Aim, Sprite};
use render::{Colour, PALETTE_SLOTS, Palette, Palettes};
use rooms::doors::{
    ColourGroup, ContentsProgress, Doors, EscapeContext, Exports, FrameOfPlay, Inputs,
    ItemVisibility, PassageWork, Report, RoomMusic, Rules, Scene,
};
use serde::Deserialize;
use sound::{MusicHeard, MusicReply, MusicWaiting};
use types::item_controls::ItemControlOutcome;
use types::{Facing, Pair, Position, WholeEnergy, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    continuation: Vec<ContinuationVector>,
    observation: Vec<ObservationVector>,
}

#[derive(Deserialize)]
#[serde(tag = "mode", deny_unknown_fields)]
enum ContinuationVector {
    Ordinary(OrdinaryVector),
    Passage(PassageVector),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrdinaryVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: Source,
    refuses: Option<Visit>,
    samples: Vec<Visit>,
    reactions: Vec<Visit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassageVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: Source,
    visits: Vec<Visit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObservationVector {
    #[serde(rename = "id")]
    _id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: u32,
    #[serde(rename = "sample")]
    _sample: RecordedSample,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RecordedSample {
    CompletedMovement,
    EarlyMapPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Visit {
    Pad,
    Camera,
    Body,
    Hud,
    Flight,
    Reach,
    QuakeSample,
    QuakeAdvance,
    Door,
    JumpHistory,
}

const FALLIBLE: [Visit; 7] = [
    Visit::Camera,
    Visit::Body,
    Visit::Hud,
    Visit::Flight,
    Visit::Reach,
    Visit::QuakeAdvance,
    Visit::Door,
];

fn vectors() -> VectorFile {
    let text = vector_file::read("selected-room-continuation")
        .expect("expected the selected room continuation vectors");
    toml::from_str(&text).expect("expected the vectors to parse")
}

fn at(x: u16, y: u16) -> Position {
    Pair {
        x: fixed(Wrapping(x), 0),
        y: fixed(Wrapping(y), 0),
    }
}

const EXPORTED_AT: (u16, u16) = (0xEC, 0x194);

fn door_exports() -> Exports {
    let reply = MusicReply {
        waiting: MusicWaiting::Ready,
        set: None,
        track: MusicHeard::Silence,
    };
    let room_music = RoomMusic {
        set: None,
        track: None,
    };
    let inputs = Inputs {
        play: FrameOfPlay {
            reached: &[],
            door_cells: &[],
            here_dark: ItemVisibility::Visible,
        },
        turn_ready: PassageWork::Ready,
        publishes: true.into(),
        sounds_sent: true.into(),
        timer_running: false.into(),
        doorway: None,
        groups: [ColourGroup::Other; PALETTE_SLOTS],
        music_reply: &reply,
        room_music: &room_music,
        contents: ContentsProgress::Population,
        escape: EscapeContext::NoEscape,
    };
    let scene = Scene {
        her: at(EXPORTED_AT.0, EXPORTED_AT.1),
        seen: Pair {
            x: Wrapping(EXPORTED_AT.0),
            y: Wrapping(EXPORTED_AT.1),
        },
        camera: at(0, 0x100),
        palettes: Palettes {
            current: Palette([Colour::BLACK; PALETTE_SLOTS]),
            target: Palette([Colour::BLACK; PALETTE_SLOTS]),
        },
    };
    Doors::Play.step(scene, &inputs, &Rules::default())
}

fn hud_state() -> HudState {
    HudState::before_opening(Countdown::Dormant, &MapCellSet::filled(false))
}

fn hud_outputs() -> FrameOutputs {
    FrameOutputs {
        selection_after_controls: Selection::None,
        item_control_outcome: ItemControlOutcome::Skipped,
        events: Vec::new(),
        countdown: CountdownAnswer {
            expiry: CountdownExpiry::NoExpiry,
            picture: CountdownPicture::Absent,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate {
    moves: u8,
}

const BEFORE_PAD: Candidate = Candidate { moves: 0 };

impl Candidate {
    const fn moved(&mut self) {
        self.moves = self.moves.wrapping_add(1);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Camera {
    followed: Candidate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Body {
    sampled: Candidate,
    camera: Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Quake {
    advances: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DrawShake {
    before_advances: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shaken {
    after_advances: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reach {
    reached: Candidate,
}

#[derive(Debug, PartialEq, Eq)]
struct Refused(Visit);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Seen {
    visit: Visit,
    candidate: Option<Candidate>,
}

struct DoorRead {
    candidate: Candidate,
    camera: Camera,
    hud_state: HudState,
}

struct OrdinaryReceivers {
    refuses: Option<Visit>,
    seen: Vec<Seen>,
    door_read: Option<DoorRead>,
}

impl OrdinaryReceivers {
    const fn refusing(refuses: Option<Visit>) -> Self {
        Self {
            refuses,
            seen: Vec::new(),
            door_read: None,
        }
    }

    fn visit(&mut self, visit: Visit, candidate: Option<Candidate>) -> Result<(), Refused> {
        self.seen.push(Seen { visit, candidate });
        if self.refuses == Some(visit) {
            Err(Refused(visit))
        } else {
            Ok(())
        }
    }

    fn visits(&self) -> Vec<Visit> {
        self.seen.iter().map(|seen| seen.visit).collect()
    }
}

impl OrdinaryRoom for OrdinaryReceivers {
    type Candidate = Candidate;
    type Camera = Camera;
    type Body = Body;
    type Quake = Quake;
    type DrawShake = DrawShake;
    type QuakeEffects = Shaken;
    type Reach = Reach;
    type Refusal = Refused;

    fn pad(&mut self, candidate: &mut Candidate) {
        self.seen.push(Seen {
            visit: Visit::Pad,
            candidate: Some(*candidate),
        });
        candidate.moved();
    }

    fn camera(&mut self, candidate: &Candidate) -> Result<Camera, Refused> {
        self.visit(Visit::Camera, Some(*candidate))?;
        Ok(Camera {
            followed: *candidate,
        })
    }

    fn body(&mut self, candidate: &Candidate, camera: &Camera) -> Result<Body, Refused> {
        self.visit(Visit::Body, Some(*candidate))?;
        Ok(Body {
            sampled: *candidate,
            camera: *camera,
        })
    }

    fn hud(&mut self, candidate: &Candidate) -> Result<(HudState, FrameOutputs), Refused> {
        self.visit(Visit::Hud, Some(*candidate))?;
        Ok((hud_state(), hud_outputs()))
    }

    fn flight(&mut self, candidate: &mut Candidate) -> Result<Quake, Refused> {
        self.visit(Visit::Flight, Some(*candidate))?;
        candidate.moved();
        Ok(Quake { advances: 0 })
    }

    fn reach(&mut self, candidate: &mut Candidate) -> Result<Reach, Refused> {
        self.visit(Visit::Reach, Some(*candidate))?;
        candidate.moved();
        Ok(Reach {
            reached: *candidate,
        })
    }

    fn quake_sample(&mut self, quake: &Quake) -> DrawShake {
        self.seen.push(Seen {
            visit: Visit::QuakeSample,
            candidate: None,
        });
        DrawShake {
            before_advances: quake.advances,
        }
    }

    fn quake_advance(&mut self, quake: &mut Quake) -> Result<Shaken, Refused> {
        self.visit(Visit::QuakeAdvance, None)?;
        quake.advances = quake.advances.wrapping_add(1);
        Ok(Shaken {
            after_advances: quake.advances,
        })
    }

    fn door(
        &mut self,
        candidate: &Candidate,
        camera: &Camera,
        hud_state: &HudState,
    ) -> Result<Exports, Refused> {
        self.visit(Visit::Door, Some(*candidate))?;
        self.door_read = Some(DoorRead {
            candidate: *candidate,
            camera: *camera,
            hud_state: hud_state.clone(),
        });
        Ok(door_exports())
    }
}

const AFTER_PAD: Candidate = Candidate { moves: 1 };
const AFTER_FLIGHT: Candidate = Candidate { moves: 2 };
const AFTER_REACH: Candidate = Candidate { moves: 3 };

fn expected_candidate(visit: Visit) -> Option<Candidate> {
    match visit {
        Visit::Pad => Some(BEFORE_PAD),
        Visit::Camera | Visit::Body | Visit::Hud | Visit::Flight => Some(AFTER_PAD),
        Visit::Reach => Some(AFTER_FLIGHT),
        Visit::Door => Some(AFTER_REACH),
        Visit::QuakeSample | Visit::QuakeAdvance | Visit::JumpHistory => None,
    }
}

struct OrdinaryRun {
    room: OrdinaryReceivers,
    sample_visits: Vec<Visit>,
    reaction_visits: Vec<Visit>,
    outcome: Result<Option<OrdinaryDoors<OrdinaryReceivers>>, Refused>,
}

fn run_ordinary(refuses: Option<Visit>) -> OrdinaryRun {
    let mut room = OrdinaryReceivers::refusing(refuses);
    let mut candidate = BEFORE_PAD;
    let samples = ordinary_samples(&mut room, &mut candidate);
    let sample_visits = room.visits();
    let outcome = samples.and_then(|samples: OrdinarySamples<OrdinaryReceivers>| {
        assert_eq!(samples.hud_outputs(), &hud_outputs(), "the clock's reading");
        ordinary_doors(&mut room, &mut candidate, samples).map(Some)
    });
    let reaction_visits = room.visits()[sample_visits.len()..].to_vec();
    OrdinaryRun {
        room,
        sample_visits,
        reaction_visits,
        outcome,
    }
}

fn check_completed(id: &str, run: &OrdinaryRun) {
    let Ok(Some(done)) = &run.outcome else {
        panic!("{id}: expected the completed door export");
    };
    let camera = Camera {
        followed: AFTER_PAD,
    };
    assert_eq!(
        done.camera, camera,
        "{id}: camera follows the post-pad candidate"
    );
    assert_eq!(
        done.body,
        Body {
            sampled: AFTER_PAD,
            camera
        },
        "{id}: body reads the completed camera"
    );
    assert_eq!(done.hud_state, hud_state(), "{id}: carried HUD state");
    assert_eq!(done.hud_outputs, hud_outputs(), "{id}: carried HUD output");
    assert_eq!(
        done.quake,
        Quake { advances: 1 },
        "{id}: quake advanced once"
    );
    assert_eq!(
        done.draw_shake,
        DrawShake { before_advances: 0 },
        "{id}: draw offset captured before the quake advances"
    );
    assert_eq!(
        done.shaken,
        Shaken { after_advances: 1 },
        "{id}: quake effects"
    );
    assert_eq!(
        done.reach,
        Reach {
            reached: AFTER_REACH
        },
        "{id}: reach"
    );
    assert_eq!(done.doors, door_exports(), "{id}: completed door export");
    let Some(read) = &run.room.door_read else {
        panic!("{id}: expected the doorway to read the turn");
    };
    assert_eq!(
        read.candidate, AFTER_REACH,
        "{id}: doorway reads current movement"
    );
    assert_eq!(
        read.camera, camera,
        "{id}: doorway reads the completed camera"
    );
    assert_eq!(
        read.hud_state,
        hud_state(),
        "{id}: doorway reads the HUD state"
    );
}

fn check_ordinary(row: &OrdinaryVector) {
    let id = &row.id;
    let run = run_ordinary(row.refuses);
    assert_eq!(
        run.sample_visits, row.samples,
        "{id}: the sample phase visits only its receivers"
    );
    assert_eq!(run.reaction_visits, row.reactions, "{id}: reaction visits");
    for seen in &run.room.seen {
        assert_eq!(
            seen.candidate,
            expected_candidate(seen.visit),
            "{id}: {:?} reads the current candidate",
            seen.visit
        );
    }
    match row.refuses {
        Some(refused) => {
            assert!(
                matches!(&run.outcome, Err(Refused(visit)) if *visit == refused),
                "{id}: the refusal returns"
            );
            assert_eq!(
                run.room.visits().last(),
                Some(&refused),
                "{id}: no visit after the refusal"
            );
            assert!(run.room.door_read.is_none(), "{id}: doorway withheld");
        }
        None => check_completed(id, &run),
    }
}

struct PassageReceivers {
    seen: Vec<PassageSeen>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PassageSeen {
    visit: Visit,
    position: Option<Position>,
    report: Report,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PadReading {
    position: Position,
    sprite_after_history: Sprite,
}

impl PassageRoom for PassageReceivers {
    type Pad = PadReading;

    fn jump_history(&mut self, player: &mut player::State, report: &Report) {
        self.seen.push(PassageSeen {
            visit: Visit::JumpHistory,
            position: Some(player.movement.position),
            report: report.clone(),
        });
        player.figure.sprite = Sprite::SpaceJump;
    }

    fn pad(&mut self, movement: &mut Samus, report: &Report) -> PadReading {
        self.seen.push(PassageSeen {
            visit: Visit::Pad,
            position: Some(movement.position),
            report: report.clone(),
        });
        movement.pose.aim = Aim::Up;
        PadReading {
            position: movement.position,
            sprite_after_history: Sprite::SpaceJump,
        }
    }

    fn hud(&mut self, report: &Report) -> OutOfPlayInputs<'static> {
        self.seen.push(PassageSeen {
            visit: Visit::Hud,
            position: None,
            report: report.clone(),
        });
        OutOfPlayInputs {
            mini_map_turned_on: MiniMapWake::TurnOn,
            new_area: NewArea::SameArea,
            dropped: Dropped::Nothing,
            doors_draw: PassageDraws::Countdown,
        }
    }
}

fn energy() -> WholeEnergy {
    WholeEnergy::new(99).expect("expected an energy of 99 in range")
}

fn check_passage(row: &PassageVector) {
    let id = &row.id;
    let exports = door_exports();
    let exported = at(EXPORTED_AT.0, EXPORTED_AT.1);
    let carried = player::State::appears(at(0x10, 0x20), Facing::Left, energy());
    assert_ne!(
        carried.movement.position, exported,
        "{id}: fixture positions differ"
    );
    let mut room = PassageReceivers { seen: Vec::new() };
    let PassageSamples { drawn, pad, hud } = passage_samples(&mut room, carried.clone(), &exports);
    let visits: Vec<Visit> = room.seen.iter().map(|seen| seen.visit).collect();
    assert_eq!(visits, row.visits, "{id}: passage visits");
    for seen in &room.seen {
        assert_eq!(
            seen.report, exports.report,
            "{id}: {:?} reads the door report",
            seen.visit
        );
        if let Some(position) = seen.position {
            assert_eq!(
                position, exported,
                "{id}: {:?} reads the exported position",
                seen.visit
            );
        }
    }
    assert_eq!(drawn.movement.position, exported, "{id}: drawn position");
    assert_eq!(
        drawn.figure.sprite,
        Sprite::SpaceJump,
        "{id}: jump history kept"
    );
    assert_eq!(drawn.movement.pose.aim, Aim::Up, "{id}: pad kept");
    assert_eq!(
        drawn.appearance, carried.appearance,
        "{id}: appearance carried"
    );
    assert_eq!(
        pad,
        PadReading {
            position: exported,
            sprite_after_history: Sprite::SpaceJump
        },
        "{id}: pad receipt"
    );
    assert!(
        matches!(
            hud,
            OutOfPlayInputs {
                mini_map_turned_on: MiniMapWake::TurnOn,
                new_area: NewArea::SameArea,
                dropped: Dropped::Nothing,
                doors_draw: PassageDraws::Countdown,
            }
        ),
        "{id}: HUD inputs"
    );
}

#[test]
fn each_continuation_vector_visits_its_receivers_in_order() {
    let file = vectors();
    assert_eq!(file.continuation.len(), 4, "every constructed vector");
    assert_eq!(file.observation.len(), 3, "every recorded observation");
    for row in &file.continuation {
        match row {
            ContinuationVector::Ordinary(row) => check_ordinary(row),
            ContinuationVector::Passage(row) => check_passage(row),
        }
    }
}

#[test]
fn a_refusal_at_each_ordinary_receiver_withholds_every_later_one() {
    let order = run_ordinary(None).room.visits();
    for refused in FALLIBLE {
        let run = run_ordinary(Some(refused));
        let stop = order
            .iter()
            .position(|visit| *visit == refused)
            .expect("expected each fallible receiver in the full order");
        assert_eq!(
            run.room.visits(),
            order[..=stop],
            "{refused:?}: visits up to the refusal"
        );
        assert!(
            matches!(run.outcome, Err(Refused(visit)) if visit == refused),
            "{refused:?}: refusal returned"
        );
    }
}

#[test]
fn the_camera_follows_a_completed_sample_or_the_held_subject() {
    let mut held_calls = 0_u8;
    let completed = room_camera_subject(Some("completed"), || {
        held_calls = held_calls.wrapping_add(1);
        "held"
    });
    assert_eq!(completed, "completed");
    assert_eq!(held_calls, 0, "no held subject for an admitted player");
    let held = room_camera_subject(None, || {
        held_calls = held_calls.wrapping_add(1);
        "held"
    });
    assert_eq!(held, "held");
    assert_eq!(held_calls, 1, "one held subject");
}
