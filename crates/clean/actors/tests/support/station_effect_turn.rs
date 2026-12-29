use core::num::Wrapping;
use std::collections::BTreeMap;

use actors::bosses::ridley::flight::Fight;
use actors::bosses::ridley::outcome::RidleyOutcome;
use actors::bosses::ridley::tail::flight::{FlightTail, SwishRuns};
use actors::bosses::ridley::waking::RidleyContent;
use actors::bosses::ridley::{CeresRidley, RidleySetup};
use actors::door::{CeresDoor, DoorKind, DoorProgram};
use actors::population::TurnInputs;
use actors::population::roster::{FrameStart, HerPresence, StationProgress};
use actors::shaft::overlay::OverlayProgram;
use actors::shaft::picture::FigureId;
use actors::slots::Slot;
use actors::{PopulationFrame, ScopedFrameStart, SupplementaryActors, take_population_turn};
use serde::Deserialize;
use sound::{CueId, CueQueue, EffectOccasion, EffectOffer, SoundGroup};
use types::program::Frames;
use types::{Pair, Px, Side};

use super::effects::{ReportRow, check_offers};
use super::population::PALETTE_OWNERS;
use super::ridley_baby_program::SavedBaby;
use super::ridley_picture_program::{self, RidleyPhaseName, ShowRow};
use crate::{
    Checks, HeadActor, PhaseRow, RoomActor, Rules, Source, Stage, StationActor, StationActors,
    door_variant, door_vectors, frame, phase, point, swing_pace, vent_fixture, wait,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum CheckpointUse {
    Continue,
    Restore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StationEffectVector {
    pub id: String,
    #[serde(rename = "source")]
    pub _source: Source,
    pub entries: Vec<String>,
    restore: CheckpointUse,
    random: Option<u16>,
    her: Option<[u16; 2]>,
    ridley: Option<RidleyRow>,
    baby: Option<SavedBaby>,
    tail: Option<TailRow>,
    #[serde(default)]
    doors: Vec<DoorRow>,
    #[serde(default)]
    before_queues: BTreeMap<SoundGroup, CueQueue>,
    reports: Vec<ReportRow>,
    after_queues: BTreeMap<SoundGroup, CueQueue>,
    after: After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RidleyRow {
    phase: RidleyPhaseName,
    wait: Option<u8>,
    position: [u16; 2],
    speed: Option<[i16; 2]>,
    show: Option<ShowRow>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct TailRow {
    pace: u8,
    swish: SwishRuns,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DoorRow {
    kind: DoorKind,
    facing: Side,
    position: [u16; 2],
    before: PhaseRow,
}

impl DoorRow {
    fn restored(&self, program: &DoorProgram) -> CeresDoor {
        door_vectors::restored(
            program,
            door_vectors::DoorRestore {
                variant: door_variant(self.kind, self.facing),
                position: point(self.position),
                phase: phase(self.before.phase, self.before.step),
                hold: wait(self.before.wait),
            },
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    show: Option<ShowRow>,
    baby: Option<SavedBaby>,
    swish: Option<SwishRuns>,
    #[serde(default)]
    doors: Vec<PhaseRow>,
    #[serde(default)]
    by_slot: Vec<u8>,
    offers: Vec<OfferRow>,
}

#[derive(Clone, Copy, Deserialize)]
struct OfferRow {
    cue: CueId,
    occasion: EffectOccasion,
}

struct StationEffectObservation {
    turn: PopulationFrame,
    offers: Vec<EffectOffer>,
}

fn loose_tail(position: Pair<Px>, seed: &TailRow) -> FlightTail {
    let base = FlightTail::comes_loose(position);
    FlightTail {
        pace: swing_pace(seed.pace),
        swish: seed.swish,
        ..base
    }
}

fn is_door_slot(actors: &StationActors, at: Slot) -> bool {
    matches!(actors.get(at), Some(StationActor::Room(RoomActor::Door(_))))
}

impl StationEffectVector {
    pub(crate) fn check(&self, content: &RidleyContent, doors: &DoorProgram) -> Result<(), String> {
        let observed = self.run(&self.restored(content, doors), content, doors);
        let mut checks = Checks {
            id: "Actor".to_owned(),
            failures: Vec::new(),
        };
        self.after.check_offers(&observed, &mut checks);
        self.after.check_head(&observed.turn, content, &mut checks);
        self.after.check_doors(&observed.turn, doors, &mut checks);
        checks.failures.extend(check_offers(
            &observed.offers,
            &self.reports,
            &self.before_queues,
            &self.after_queues,
        ));
        vector_file::case_result(&self.id, &checks.failures)
    }

    fn restored(&self, content: &RidleyContent, doors: &DoorProgram) -> StationActors {
        assert_eq!(
            self.restore,
            CheckpointUse::Restore,
            "{}: the turn starts from a restored roster",
            self.id
        );
        let boss = self
            .ridley
            .as_ref()
            .map(|row| StationActor::Head(Box::new(HeadActor::Ridley(self.ridley(row, content)))));
        assert_eq!(self.ridley.is_some(), self.baby.is_some(), "{}", self.id);
        let loose_tail = match self.ridley {
            Some(_) => None,
            None => self.tail.as_ref(),
        };
        assert_eq!(loose_tail, None, "{}", self.id);
        let doors_in_room = self
            .doors
            .iter()
            .map(|row| StationActor::Room(RoomActor::Door(row.restored(doors))));
        let roster = StationActors::new(boss.into_iter().chain(doors_in_room).collect()).unwrap();
        let saved = toml::to_string(&roster).unwrap();
        let restored: StationActors = toml::from_str(&saved).unwrap();
        assert_eq!(restored, roster, "{}: roster round trip", self.id);
        let admitted = Some(&restored);
        assert_eq!(
            admitted.filter(|actors| actors.has_restorable_ridley(content)),
            admitted,
            "{}: Ridley restore",
            self.id
        );
        assert_eq!(
            admitted.filter(|actors| actors.can_restore_doors(doors)),
            admitted,
            "{}: door restore",
            self.id
        );
        restored
    }

    fn ridley(&self, row: &RidleyRow, content: &RidleyContent) -> CeresRidley {
        let position = point(row.position);
        let [x, y] = row.speed.unwrap_or_default();
        let placed = CeresRidley::place(RidleyOutcome::Undefeated)
            .unwrap()
            .ridley;
        CeresRidley {
            phase: ridley_picture_program::phase(row.phase, row.wait),
            position,
            speed: Pair {
                x: Wrapping(x),
                y: Wrapping(y),
            },
            picture: row.show.as_ref().map(|show| show.picture(content)),
            baby: self.baby.as_ref().unwrap().admitted(&content.baby_program),
            flight_tail: self.tail.as_ref().map(|seed| loose_tail(position, seed)),
            ..placed
        }
    }

    fn run(
        &self,
        actors: &StationActors,
        content: &RidleyContent,
        doors: &DoorProgram,
    ) -> StationEffectObservation {
        let start = self.start();
        let rules = Rules::default();
        let setup = RidleySetup {
            content,
            rules,
            door_program: doors,
        };
        let boss_turn = actors
            .ridley_for_turn()
            .map(|ridley| ridley.run(frame(0, start.random, None, UNHURT), setup));
        let turn = take_population_turn(
            actors,
            &SupplementaryActors::empty(),
            ScopedFrameStart::room(start),
            TurnInputs {
                ridley: boss_turn.as_ref(),
                ridley_content: content,
                door_program: doors,
                vent_content: &vent_fixture::vent_content(),
                overlay_program: &OverlayProgram::new(FigureId(0), Frames::ONE),
                owners: PALETTE_OWNERS,
                warning: None,
                lights: None,
                camera: start.her,
                contact: None,
                view: None,
                drawn: 0,
                rules,
            },
        )
        .unwrap();
        let offers = turn_offers(&turn);
        StationEffectObservation { turn, offers }
    }

    fn start(&self) -> FrameStart {
        FrameStart {
            her: point(self.her.unwrap_or_default()),
            presence: HerPresence::InTheRoom,
            progress: StationProgress {
                stage: Stage::Calm,
                ridley: RidleyOutcome::Undefeated,
            },
            shake_frames_left: 0,
            random: self.random.unwrap_or_default(),
        }
    }
}

const UNHURT: Fight = Fight {
    her_energy: 99,
    hits_taken: 0,
};

fn turn_offers(turn: &PopulationFrame) -> Vec<EffectOffer> {
    turn.sound_offers
        .turns
        .iter()
        .chain(&turn.sound_offers.picture)
        .chain(&turn.sound_offers.late_room)
        .copied()
        .collect()
}

impl After {
    fn check_offers(&self, observed: &StationEffectObservation, checks: &mut Checks) {
        let offers: Vec<EffectOffer> = self
            .offers
            .iter()
            .map(|row| EffectOffer::new(row.cue, row.occasion))
            .collect();
        checks.compare("offers", &offers.as_slice(), &observed.offers.as_slice());
    }

    fn check_head(&self, turn: &PopulationFrame, content: &RidleyContent, checks: &mut Checks) {
        match turn.actors.ridley() {
            Some(ridley) => self.check_ridley(ridley, content, checks),
            None => {
                assert_eq!(self.show, None);
                assert_eq!(self.baby, None);
                assert_eq!(self.swish, None);
            }
        }
    }

    fn check_doors(&self, turn: &PopulationFrame, doors: &DoorProgram, checks: &mut Checks) {
        #[derive(Debug, PartialEq, Eq)]
        struct HeldDoor {
            phase: actors::door::phase::Phase,
            hold: Frames,
        }

        let expected_doors: Vec<HeldDoor> = self
            .doors
            .iter()
            .map(|row| HeldDoor {
                phase: phase(row.phase, row.step),
                hold: wait(row.wait),
            })
            .collect();
        let actual_doors: Vec<HeldDoor> = turn
            .actors
            .doors()
            .into_iter()
            .map(|door| HeldDoor {
                phase: door.presentation(doors).unwrap().phase,
                hold: door.cursor.hold,
            })
            .collect();
        checks.compare("held doors", &expected_doors, &actual_doors);
        let offered_by = turn
            .station
            .turns
            .iter()
            .filter(|receipt| is_door_slot(&turn.actors, receipt.at))
            .flat_map(|receipt| std::iter::repeat_n(receipt.at.ordinal(), receipt.sounds().len()))
            .collect();
        checks.compare("door offer slots", &self.by_slot, &offered_by);
    }

    fn check_ridley(&self, ridley: &CeresRidley, content: &RidleyContent, checks: &mut Checks) {
        let picture = self.show.as_ref().map(|show| show.picture(content));
        checks.compare("held Ridley picture", &picture, &ridley.picture);
        let baby = self.baby.as_ref().unwrap().admitted(&content.baby_program);
        checks.compare("held baby picture", &baby.cursor, &ridley.baby.cursor);
        checks.compare(
            "swish count",
            &self.swish,
            &ridley.flight_tail.map(|tail| tail.swish),
        );
    }
}
