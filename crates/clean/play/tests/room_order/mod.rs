use std::collections::BTreeMap;
use std::convert::Infallible;
use std::num::Wrapping;

use enum_map::EnumMap;
use hud::{
    AreaMap, CancelButton, ClickContext, Controls, CountdownInputs, CountdownRuns, Dropped,
    FinishedFrames, FrameCount, HerMap, HudContent, HudLook, HudPictures, HudState, Icons,
    MiniMapInputs, MiniMapTurn, MiniMapWake, MotherBrainFall, MovedBy, SelectButton, StockAtStart,
};
use play::{
    ContactGeometry, EarlyMiniMap, EncounteredPlayerTurn, OrdinarySoundOffers, OwnerCandidate,
    PassageRoomSound, Player, PopulationEncounter, PopulationOffer, PopulationReceipt,
    PopulationTurn, RoomSound, RoomSoundReport, Running, RunningCut, RunningFrame, ScheduledTurn,
};
use player::appearance::{
    Animation, Appearance, AppearanceContent, AppearanceProgram, AppearanceRules, BoostSound,
    BoostStage, ButtonHold, Charge, Clip, ClipMarks, ClipProgress, Control, Figure, Frames, Hold,
    HurtCount, Laps, LapsLeft, Liquid, Pace, Paces, PulseColours, PulseObservations, Reading, Step,
};
use player::health::{self, HealthRules, Impact};
use player::movement::{GetawaySlowdown, MovementRules};
use player::{PlayerContent, PlayerFrame, PlayerReport, State, Unplayed};
use render::{Colour, RowColours};
use rooms::doors::{Doors, PassageSounds, PassageWork};
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectBatch, EffectOccasion, EffectOffer,
    EffectRefusal, EffectSender, OfferCurrent, PopulationSoundOffers, Request, SenderCheckpoint,
    SenderProgress, SenderState, SoundGroup, Sounds,
};
use types::item_controls::ItemControlOutcome;
use types::supplies::{Ammo, Reserve, ReserveMode, Stock, Supplies};
use types::{Buttons, Facing, Item, Look, Pair, Parity, Picture, WholeEnergy, ZERO, program};

use super::{
    ActorMoment, PassageCut, ReceiptRow, RoomOrderVector, Source, final_brightening, passage,
    passage_cut, vectors,
};

use super::sound_motion::{Floor, falling_runner, falling_spinner};

fn bank() -> EffectBank {
    use CueAllowance::{Fifteen, Nine, Six};
    use CueId::{
        BackgroundSilence, Beam, Boosting, CeresBabyCry, Door, Footstep, Hurt, ItemSwitchClick,
        Land, LowEnergyWarning, PlainSpin, RidleyGetaway, RidleyRoar, SamusSilence, ShaftExplosion,
        SpinEnded, TailSwish,
    };
    use EffectOccasion::{PassageSpinRestart, Usual};
    use SoundGroup::{Action, Ambient, Contact};
    EffectBank::new([
        EffectBankRow::new(Footstep, Contact, Usual, Six),
        EffectBankRow::new(Land, Contact, Usual, Six),
        EffectBankRow::new(Door, Contact, Usual, Six),
        EffectBankRow::new(CeresBabyCry, Contact, Usual, Six),
        EffectBankRow::new(Boosting, Contact, Usual, Six),
        EffectBankRow::new(LowEnergyWarning, Contact, Usual, Six),
        EffectBankRow::new(SpinEnded, Action, Usual, Fifteen),
        EffectBankRow::new(SamusSilence, Action, Usual, Fifteen),
        EffectBankRow::new(BackgroundSilence, Ambient, Usual, Fifteen),
        EffectBankRow::new(PlainSpin, Action, Usual, Six),
        EffectBankRow::new(PlainSpin, Action, PassageSpinRestart, Nine),
        EffectBankRow::new(Beam, Action, Usual, Six),
        EffectBankRow::new(Hurt, Action, Usual, Six),
        EffectBankRow::new(ItemSwitchClick, Action, Usual, Six),
        EffectBankRow::new(RidleyGetaway, Ambient, Usual, Six),
        EffectBankRow::new(RidleyRoar, Ambient, Usual, Six),
        EffectBankRow::new(TailSwish, Contact, Usual, Six),
        EffectBankRow::new(ShaftExplosion, Ambient, Usual, Six),
    ])
    .unwrap()
}

fn opening(row: &RoomOrderVector) -> SenderCheckpoint {
    let current = OfferCurrent {
        sounds: row.permission_before.unwrap_or(Sounds::Enabled),
        ..OfferCurrent::ENABLED
    };
    let SenderCheckpoint {
        senders,
        request_lines,
        ..
    } = SenderCheckpoint::new(current);
    let given_lines = &row.before_lines;
    SenderCheckpoint {
        current,
        senders: senders.map(|group, _| SenderState {
            queue: row.before.get(&group).cloned().unwrap_or_default(),
            progress: row
                .before_progress
                .get(&group)
                .cloned()
                .unwrap_or(SenderProgress::Ready),
        }),
        request_lines: request_lines.map(|group, absent| match given_lines.get(&group) {
            Some(&cue) => Request::Cue(cue),
            None => absent,
        }),
    }
}

struct ActorOffers {
    sounds: PopulationSoundOffers,
    drawing: super::ActorPicture,
}

impl PopulationTurn for ActorOffers {
    type Inputs = ();
    type Candidate = ();
    type Deferred = super::ActorPicture;
    type Refusal = Infallible;

    fn turn(
        self,
        _: PopulationOffer,
        (): &mut (),
    ) -> Result<PopulationReceipt<Self::Candidate, Self::Deferred>, Self::Refusal> {
        Ok(PopulationReceipt {
            owner: OwnerCandidate {
                candidate: (),
                deferred: self.drawing,
            },
            encounter: PopulationEncounter::QUIET,
            sounds: self.sounds,
        })
    }
}

fn actor_offers(row: &RoomOrderVector) -> PopulationSoundOffers {
    let convert = |&(cue, occasion)| EffectOffer::new(cue, occasion);
    let mut sounds = PopulationSoundOffers {
        turns: row.actor_turn.iter().map(convert).collect(),
        picture: Vec::new(),
        late_room: row.late_room.iter().map(convert).collect(),
    };
    if let Some(moment) = row.cry_at_picture {
        let offers = match moment {
            ActorMoment::ActorTurn => &mut sounds.turns,
            ActorMoment::ActorPicture => &mut sounds.picture,
            ActorMoment::LateRoom => &mut sounds.late_room,
        };
        offers.push(EffectOffer::usual(CueId::CeresBabyCry));
    }
    sounds
}

struct Motion<'a> {
    state: &'a State,
    floor: &'a Floor,
    clips: &'a Clips,
    movement_rules: MovementRules,
    appearance_rules: AppearanceRules,
    inputs: PlayerFrame,
}

impl EncounteredPlayerTurn for Motion<'_> {
    type Candidate = Running;
    type Refusal = Unplayed<tilemap::MotionRefusal>;

    fn turn(
        self,
        encounter: &PopulationEncounter,
        sound: &mut EffectBatch,
    ) -> Result<Running, Self::Refusal> {
        RunningFrame {
            player: Player {
                state: self.state,
                world: &self.floor.world(),
                content: PlayerContent {
                    movement: self.floor,
                    appearance: self.clips,
                    movement_rules: &self.movement_rules,
                    appearance_rules: &self.appearance_rules,
                },
            },
            map: EarlyMiniMap::Present,
        }
        .run(
            &PlayerFrame {
                hit: encounter.hit.map(|hit| hit.hit),
                ..self.inputs
            },
            BoostSound::Live(sound),
        )
    }
}

struct Clips {
    clip: Clip,
    paces: Paces,
    colours: PulseColours,
}

impl Clips {
    fn new(boost: Option<&super::Boost>) -> Self {
        let hold = |n| Hold::new(n).unwrap();
        let shown = || AppearanceProgram::show(hold(1), None);
        let mut marks = ClipMarks::default();
        if matches!(boost, Some(stride) if stride.marked_stride == super::StrideMark::Marked) {
            let _ = marks.contacts.insert(Step(1));
        }
        let clip = Clip::new(
            program::Program(vec![
                shown(),
                shown(),
                program::Step::Family(Control::Again(Step::FIRST)),
            ]),
            marks,
        );
        let boosted = match boost {
            Some(super::Boost { first_holds, .. }) => *first_holds,
            None => [3; 5],
        };
        let colour = RowColours([Colour::BLACK; 16]);
        Self {
            clip,
            paces: Paces {
                plain: Pace(vec![hold(3); 2]),
                boosted: EnumMap::from_array(boosted.map(|first| Pace(vec![hold(first), hold(3)]))),
            },
            colours: PulseColours {
                hurt: colour,
                suits: EnumMap::from_fn(|_| colour),
                cinematic_grey: colour,
            },
        }
    }
}

impl AppearanceContent for Clips {
    fn clip(&self, _: &Figure) -> Option<&Clip> {
        Some(&self.clip)
    }
    fn paces(&self) -> &Paces {
        &self.paces
    }
    fn pulse_colours(&self) -> &PulseColours {
        &self.colours
    }
}

struct PlayerFixture {
    state: State,
    floor: Floor,
    inputs: PlayerFrame,
}

enum PlayerStart {
    FallingSpin,
    FallingRun,
    Standing,
}

struct StartingMotion {
    state: State,
    pressed: Buttons,
}

impl PlayerStart {
    fn from_row(row: &RoomOrderVector) -> Self {
        match (row.drew_end_of_spin, &row.boost, row.touchdown) {
            (super::PlayerPicture::EndOfSpin, _, _) => Self::FallingSpin,
            (super::PlayerPicture::Other, Some(_), _)
            | (super::PlayerPicture::Other, None, Some(_)) => Self::FallingRun,
            (super::PlayerPicture::Other, None, None) => Self::Standing,
        }
    }

    fn motion(&self, energy: WholeEnergy) -> StartingMotion {
        match self {
            Self::FallingSpin => StartingMotion {
                state: falling_spinner(energy),
                pressed: types::button::SHOOT,
            },
            Self::FallingRun => StartingMotion {
                state: falling_runner(energy),
                pressed: Buttons::default(),
            },
            Self::Standing => StartingMotion {
                state: State::appears(Pair { x: ZERO, y: ZERO }, Facing::Right, energy),
                pressed: Buttons::default(),
            },
        }
    }
}

fn motion(row: &RoomOrderVector, start: &PlayerStart, energy: WholeEnergy) -> PlayerFixture {
    let StartingMotion {
        state: initial,
        pressed,
    } = start.motion(energy);
    let floor = Floor::new(row.touchdown.map(|_| 10));
    let boosting = row.boost.is_some();
    let moving = if boosting {
        super::sound_motion::with_boost(
            &initial,
            Animation {
                stage: BoostStage::Stage3,
                laps_left: LapsLeft::WithBooster(Laps::ONE),
                progress: ClipProgress::new(Step(1), Frames::LAST),
            },
        )
    } else {
        initial
    };
    let appearance = moving.appearance;
    let state = State {
        appearance: Appearance {
            hurt_count: if row.hurt_palette == super::HurtPalette::Active {
                HurtCount::new(2).unwrap()
            } else {
                appearance.hurt_count
            },
            ..appearance
        },
        ..moving
    };
    let inputs = PlayerFrame {
        held: if boosting {
            types::button::RIGHT.union(types::button::RUN)
        } else {
            pressed
        },
        pressed,
        items: if boosting {
            types::set_of([Item::SpeedBooster]).into()
        } else {
            types::Set::default().into()
        },
        parity: Parity::Even,
        liquid: Liquid::NONE,
        activities: types::Set::default(),
        charge: Charge::new(0).unwrap(),
        hurt: PulseObservations {
            suit: Reading::Read(types::suit::Suit::Power),
            grapple: Reading::Unreadable,
        },
        item_controls: ItemControlOutcome::Skipped,
        view_left: Wrapping(0),
        getaway_slowdown: GetawaySlowdown::NONE,
        getaway_carry: ZERO,
        hit: None,
        energy,
    };
    PlayerFixture {
        state,
        floor,
        inputs,
    }
}

fn hud_events(select: SelectButton, energy: WholeEnergy) -> Vec<hud::HudEvent> {
    let picture = Picture::new(0).unwrap();
    let plain = Look::unflipped(picture);
    let art = HudPictures {
        blank: picture,
        digits: std::array::repeat(plain),
        full_tank: plain,
        empty_tank: plain,
        reserve_sign: std::array::repeat(std::array::repeat(plain)),
        icons: Icons {
            missiles: std::array::repeat(std::array::repeat(plain)),
            super_missiles: std::array::repeat(std::array::repeat(plain)),
            power_bombs: std::array::repeat(std::array::repeat(plain)),
            grapple_beam: std::array::repeat(std::array::repeat(plain)),
            x_ray_scope: std::array::repeat(std::array::repeat(plain)),
        },
        map_blank: plain,
        diagonal: picture,
    };
    let mut counts = EnumMap::default();
    counts[Ammo::Missiles] = 1;
    let zero_place = Pair { x: 0, y: 0 };
    let inputs = hud::FrameInputs {
        frame: FrameCount(0),
        stock_at_start: StockAtStart {
            counts,
            equipped: types::Set::default(),
        },
        moved_by: MovedBy::Player,
        controls: Controls {
            select,
            cancel: CancelButton::NotPressed,
            facing: Facing::Right,
        },
        mini_map: MiniMapInputs {
            runs: MiniMapTurn::Held,
            turned_on: MiniMapWake::Unchanged,
            position: zero_place,
            room: hud::Room {
                cell: Pair { x: 0, y: 0 },
                blocks: zero_place,
            },
            map_collected: AreaMap::Uncollected,
        },
        mother_brain_falls: MotherBrainFall::NoFall,
        energy,
        supplies: Supplies {
            energy_capacity: WholeEnergy::new(99).unwrap(),
            reserve: Reserve {
                energy: WholeEnergy::ZERO,
                capacity: WholeEnergy::ZERO,
                mode: ReserveMode::NoTank,
            },
            ammunition: EnumMap::from_fn(|ammo| Stock {
                count: counts[ammo],
                capacity: counts[ammo],
            }),
        },
        collected: if select == SelectButton::Pressed {
            Some(hud::Selectable::Ammo(Ammo::Missiles))
        } else {
            None
        },
        click_context: ClickContext::Unrestricted,
        dropped_before_status_bar: Dropped::Nothing,
        dropped_after_status_bar: Dropped::Nothing,
        countdown: CountdownInputs {
            runs: CountdownRuns::PresentationOnly,
            start: None,
            finished: FinishedFrames(0),
        },
    };
    let mut hud = HudState::before_new_file();
    hud.frame_of_play(
        HudContent {
            look: HudLook {
                rules: &hud::Rules::reference(),
                pictures: &art,
            },
            map: &HerMap::default(),
        },
        &inputs,
    )
    .unwrap()
    .events
}

fn ordinary(
    row: &RoomOrderVector,
    sender: &EffectSender,
) -> Result<RoomSoundReport, EffectRefusal> {
    let energy = WholeEnergy::new(if row.low_energy == super::RoomEnergy::Low {
        30
    } else {
        99
    })
    .unwrap();
    let start = PlayerStart::from_row(row);
    let PlayerFixture {
        state,
        floor,
        inputs,
    } = motion(row, &start, energy);
    let clips = Clips::new(row.boost.as_ref());
    let appearance_rules = match &row.boost {
        Some(boost) => AppearanceRules {
            laps_per_stage: EnumMap::from_array(boost.laps.map(|value| Laps::new(value).unwrap())),
            ..AppearanceRules::VANILLA
        },
        None => AppearanceRules::VANILLA,
    };
    let player = Motion {
        state: &state,
        floor: &floor,
        clips: &clips,
        movement_rules: MovementRules::default(),
        appearance_rules,
        inputs,
    };
    let ready = matches!(start, PlayerStart::FallingSpin | PlayerStart::FallingRun);
    assert!(row.player_held != super::PlayerWork::Held || !ready);
    let mut actors = actor_offers(row);
    let late = PopulationSoundOffers {
        late_room: core::mem::take(&mut actors.late_room),
        ..PopulationSoundOffers::default()
    };
    let mut sound = RoomSound::new(sender.clone());
    let drawing = row.discard_picture;
    let cut = RunningCut {
        population: ScheduledTurn::Admitted(ActorOffers {
            sounds: actors,
            drawing,
        }),
        player: if ready {
            ScheduledTurn::Admitted(player)
        } else {
            ScheduledTurn::Held
        },
        start: state.movement.position,
        contact_geometry: ContactGeometry::Available,
    }
    .run((), &mut sound);
    let result = match cut {
        Ok(completed) => completed,
        Err(error) => panic!("{}: {error:?}", row.id),
    };
    let report = result.player.map(Running::into_candidate);
    assert_motion(row, report.as_ref());
    let warning = health::State::start_of_play(energy)
        .play_frame(Impact::Absent, &HealthRules::REFERENCE)
        .warning_sound;
    assert_eq!(
        result.population.unwrap().deferred,
        drawing,
        "{}: deferred picture publication",
        row.id,
    );
    let select = if row.changed_item == super::ItemChange::Changed {
        SelectButton::Pressed
    } else {
        SelectButton::NotPressed
    };
    sound.finish(
        report.as_ref(),
        &hud_events(select, energy),
        OrdinarySoundOffers {
            warning,
            held_drawing: None,
            late_population: Some(late),
            service: row.service,
        },
    )
}

fn assert_motion(row: &RoomOrderVector, report: Option<&PlayerReport>) {
    if let Some(expected) = row.touchdown {
        assert_eq!(
            report.unwrap().outcome.as_ref().unwrap().touchdown_requests,
            [EffectOffer::usual(expected)],
            "{}: touchdown",
            row.id,
        );
    }
    if let Some(boost) = row.first_hold {
        let animation = report.unwrap().appearance.animation;
        assert_eq!(
            animation.progress.time_left(),
            Hold::new(boost).unwrap().frames(),
            "{}: first hold",
            row.id
        );
        assert_eq!(
            animation.laps_left,
            LapsLeft::WithBooster(Laps::new(row.laps_left.unwrap()).unwrap()),
            "{}: pace laps",
            row.id
        );
    }
}

fn crossing(row: &RoomOrderVector, cut: PassageCut, sender: &EffectSender) -> RoomSoundReport {
    let mut state = State::appears(Pair { x: ZERO, y: ZERO }, Facing::Right, WholeEnergy::ZERO);
    if row.held_spin == Some(CueId::PlainSpin) {
        state.figure.pose.action = player::pose::Action::Spinning;
    }
    let rooms = match cut {
        PassageCut::FirstQuieting => passage_cut(
            Doors::Passing(passage()),
            PassageWork::Ready,
            PassageSounds::Pending,
        ),
        PassageCut::LastBrightening => {
            passage_cut(final_brightening(), PassageWork::Ready, PassageSounds::Sent)
        }
    };
    if let Some(doorway_sound) = row.doorway_sound {
        assert_eq!(doorway_sound, CueId::SamusSilence);
    }
    PassageRoomSound {
        actors: actor_offers(row),
        drawing: None,
        service: row.service,
    }
    .run(
        sender.clone(),
        &rooms.report,
        Some(play::PassageSoundAppearance {
            figure: state.figure,
            progress: state.appearance.animation.progress,
            shoot_held: ButtonHold::Released,
            charge: Charge::new(0).unwrap(),
            content: &Clips::new(None),
        }),
    )
    .unwrap()
}

fn receipt_rows(report: &RoomSoundReport) -> Vec<ReceiptRow> {
    report
        .offers
        .iter()
        .map(|offer| {
            (
                offer.cue,
                offer.occasion,
                offer.queue,
                offer.allowance,
                offer.waiting,
                offer.permission,
                offer.result,
            )
        })
        .collect()
}

fn line_rows(state: &SenderCheckpoint) -> BTreeMap<SoundGroup, CueId> {
    state
        .request_lines
        .iter()
        .filter_map(|(group, line)| match *line {
            Request::Cue(cue) => Some((group, cue)),
            Request::Absent => None,
        })
        .collect()
}

fn assert_after(row: &RoomOrderVector, state: &SenderCheckpoint) {
    let id = &row.id;
    assert_eq!(
        line_rows(state),
        row.after_lines,
        "{id}: carried request lines"
    );
    for group in SoundGroup::IN_TURN_ORDER {
        assert_eq!(
            state.senders[group].queue,
            row.after.get(&group).cloned().unwrap_or_default(),
            "{id}: {group:?} queue",
        );
        let as_seen = &state.senders[group].progress;
        let expected = row
            .after_progress
            .get(&group)
            .cloned()
            .unwrap_or(SenderProgress::Ready);
        assert_eq!(as_seen, &expected, "{id}: {group:?} progress");
    }
}

fn carried_checkpoint(
    row: &RoomOrderVector,
    previous: &BTreeMap<String, SenderCheckpoint>,
) -> SenderCheckpoint {
    let Some(name) = &row.continued_from else {
        return opening(row);
    };
    previous[name].clone()
}

fn room_report(
    row: &RoomOrderVector,
    sender: &EffectSender,
) -> Result<RoomSoundReport, EffectRefusal> {
    let Some(cut) = row.room else {
        return ordinary(row, sender);
    };
    Ok(crossing(row, cut, sender))
}

#[test]
fn supplied_room_sound_controls_visit_the_live_sender_in_play_order() {
    let file = vectors();
    let bank = bank();
    let mut previous = BTreeMap::<String, SenderCheckpoint>::new();
    for row in file
        .room_offer_order
        .iter()
        .filter(|row| row.source == Source::Constructed)
    {
        let id = &row.id;
        let before = carried_checkpoint(row, &previous);
        let carried = EffectSender::restore(&bank, before.clone()).unwrap();
        let report = room_report(row, &carried);
        assert_eq!(
            carried.state(),
            &before,
            "{id}: carried sender before installation"
        );
        let after = match row.refusal {
            Some(reason) => {
                assert_eq!(report, Err(reason), "{id}");
                before
            }
            None => {
                let outcome = match report {
                    Ok(completed_report) => completed_report,
                    Err(error) => panic!("{id}: {error:?}"),
                };
                assert_eq!(receipt_rows(&outcome), row.offers, "{id}: ordered offers");
                let writes = Vec::from_iter(
                    SoundGroup::IN_TURN_ORDER
                        .iter()
                        .filter_map(|&group| outcome.writes[group].map(|write| (group, write))),
                );
                assert_eq!(writes, row.writes, "{id}: service writes");
                let after = outcome.sender.into_state();
                assert_eq!(
                    after.current.sounds,
                    row.permission_after.unwrap_or(before.current.sounds),
                    "{id}: permission",
                );
                after
            }
        };
        assert_after(row, &after);
        let _ = previous.insert(id.clone(), after);
    }
}

fn actor_sound_moments(row: &mut RoomOrderVector) {
    for &(_, cue, moment) in &row.actor_offers {
        match moment {
            ActorMoment::ActorTurn => row.actor_turn.push((cue, EffectOccasion::Usual)),
            ActorMoment::ActorPicture => {
                assert_eq!(cue, CueId::CeresBabyCry);
                row.cry_at_picture = Some(moment);
            }
            ActorMoment::LateRoom => row.late_room.push((cue, EffectOccasion::Usual)),
        }
    }
}

#[test]
fn recorded_receipts_run_with_their_stated_owner_opportunities() {
    let bank = bank();
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    let file = vectors();
    for mut row in file
        .room_offer_order
        .into_iter()
        .filter(|row| row.source == Source::Recorded)
    {
        let report = match row.id.as_str() {
            "R-door-then-land" => {
                row.actor_turn.push((CueId::Door, EffectOccasion::Usual));
                row.touchdown = Some(CueId::Land);
                ordinary(&row, &sender).unwrap()
            }
            "R-warning-before-drawing" => {
                row.low_energy = super::RoomEnergy::Low;
                row.drew_end_of_spin = super::PlayerPicture::EndOfSpin;
                ordinary(&row, &sender).unwrap()
            }
            "R-door-quieting" => {
                row.held_spin = Some(CueId::PlainSpin);
                crossing(&row, PassageCut::FirstQuieting, &sender)
            }
            "R-actor-sound-moments" => {
                actor_sound_moments(&mut row);
                let report = ordinary(&row, &sender).unwrap();
                let cues: Vec<CueId> = report.offers.iter().map(|offer| offer.cue).collect();
                assert_eq!(
                    cues,
                    [
                        CueId::CeresBabyCry,
                        CueId::RidleyRoar,
                        CueId::TailSwish,
                        CueId::CeresBabyCry,
                        CueId::RidleyGetaway,
                    ]
                );
                continue;
            }
            id => panic!("unrecognized recorded case {id}"),
        };
        assert_eq!(
            receipt_rows(&report),
            row.offers,
            "{}: ordered offers",
            row.id
        );
        if let Some(permission) = row.permission_after {
            assert_eq!(
                report.sender.state().current.sounds,
                permission,
                "{}: permission",
                row.id
            );
        }
    }
}
