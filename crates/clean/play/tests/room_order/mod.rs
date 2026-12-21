use std::collections::{BTreeMap, VecDeque};
use std::convert::Infallible;
use std::num::{NonZeroU8, Wrapping};

use enum_map::EnumMap;
use hud::{
    AreaMap, CancelButton, ClickContext, Controls, CountdownInputs, CountdownRuns, Dropped,
    FinishedFrames, FrameCount, HerMap, HudContent, HudLook, HudPictures, HudState, Icons,
    MiniMapInputs, MiniMapTurn, MiniMapWake, MotherBrainFall, MovedBy, SelectButton, StockAtStart,
};
use play::{
    ContactGeometry, EarlyMiniMap, EncounteredPlayerTurn, OrdinarySoundOffers, OwnerCandidate,
    PassageRoomSound, Player, PopulationEncounter, PopulationOffer, PopulationReceipt,
    PopulationTurn, RoomSound, RoomSoundReport, RoomSoundService, Running, RunningCut,
    RunningFrame, ScheduledTurn,
};
use player::appearance::{
    AppearanceContent, AppearanceProgram, AppearanceRules, BoostSound, BoostStage, ButtonHold,
    Charge, Clip, ClipMarks, ClipProgress, Control, Figure, Frames, Hold, HurtCount, Laps,
    LapsLeft, Liquid, Pace, Paces, PulseColours, PulseObservations, Reading, Step,
};
use player::health::{self, HealthRules, Impact};
use player::movement::{Dashing, GetawaySlowdown, MovementRules};
use player::{PlayerContent, PlayerFrame, PlayerReport, State, Unplayed};
use render::{Colour, RowColours};
use rooms::doors::{Doors, PassageSounds, PassageWork};
use sound::{
    CueAllowance, CueId, CueQueue, EffectBank, EffectBankRow, EffectBatch, EffectOccasion,
    EffectOffer, EffectRefusal, EffectSender, EffectService, OfferCurrent, PopulationSoundOffers,
    Request, SenderCheckpoint, SenderProgress, SoundGroup, Sounds,
};
use types::item_controls::ItemControlOutcome;
use types::supplies::{Ammo, Reserve, ReserveMode, Stock, Supplies};
use types::{Buttons, Facing, Item, Look, Pair, Parity, Picture, WholeEnergy, ZERO, program};

use super::{
    ActorMoment, PassageCut, Progress, ReceiptRow, RoomOrderVector, ServiceKind, Source,
    final_brightening, passage, passage_cut, vectors,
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
    EffectBank::new(
        [
            (Footstep, Contact, Usual, Six),
            (Land, Contact, Usual, Six),
            (Door, Contact, Usual, Six),
            (CeresBabyCry, Contact, Usual, Six),
            (Boosting, Contact, Usual, Six),
            (LowEnergyWarning, Contact, Usual, Six),
            (SpinEnded, Action, Usual, Fifteen),
            (SamusSilence, Action, Usual, Fifteen),
            (BackgroundSilence, Ambient, Usual, Fifteen),
            (PlainSpin, Action, Usual, Six),
            (PlainSpin, Action, PassageSpinRestart, Nine),
            (Beam, Action, Usual, Six),
            (Hurt, Action, Usual, Six),
            (ItemSwitchClick, Action, Usual, Six),
            (RidleyGetaway, Ambient, Usual, Six),
            (RidleyRoar, Ambient, Usual, Six),
            (TailSwish, Contact, Usual, Six),
            (ShaftExplosion, Ambient, Usual, Six),
        ]
        .map(|(cue, group, occasion, allowance)| {
            EffectBankRow::new(cue, group, occasion, allowance)
        }),
    )
    .unwrap()
}

fn cue(name: &str) -> CueId {
    use serde::{
        Deserialize,
        de::value::{Error, StrDeserializer},
    };
    CueId::deserialize(StrDeserializer::<Error>::new(name)).unwrap()
}

fn request(name: &str) -> Request {
    if name == "Absent" {
        Request::Absent
    } else {
        Request::Cue(cue(name))
    }
}

fn queued(values: Option<&Vec<String>>) -> VecDeque<CueId> {
    values
        .into_iter()
        .flatten()
        .flat_map(|entry| {
            let (name, count) = entry.split_once('*').unwrap_or((entry, "1"));
            std::iter::repeat_n(cue(name), count.parse().unwrap())
        })
        .collect()
}

fn opening(row: &RoomOrderVector) -> SenderCheckpoint {
    let mut checkpoint = SenderCheckpoint::new(OfferCurrent {
        sounds: row.permission_before.unwrap_or(Sounds::Enabled),
        ..OfferCurrent::ENABLED
    });
    for group in SoundGroup::IN_TURN_ORDER {
        checkpoint.senders[group].queue =
            CueQueue::try_from(queued(row.before.get(&group))).unwrap();
        let line = row.before_lines.get(&group).copied().map(Request::Cue);
        checkpoint.request_lines[group] = line.unwrap_or(Request::Absent);
        checkpoint.senders[group].progress = match row.before_progress.get(&group) {
            None | Some(Progress::Ready) => SenderProgress::Ready,
            Some(Progress::AwaitClear) => SenderProgress::AwaitClear,
            Some(Progress::AwaitCue) => SenderProgress::AwaitCue(row.before_lines[&group]),
            Some(progress) => panic!("unsupported initial progression {progress:?}"),
        };
    }
    checkpoint
}

fn service(row: &RoomOrderVector) -> RoomSoundService {
    match row.service_kind.unwrap_or(ServiceKind::Withheld) {
        ServiceKind::Withheld => RoomSoundService::All(EffectService::Withheld),
        ServiceKind::MusicHeld => RoomSoundService::All(EffectService::Held),
        ServiceKind::AmbientOnly => {
            RoomSoundService::Ambient(request(&row.replies[&SoundGroup::Ambient]))
        }
        ServiceKind::Ordinary => {
            RoomSoundService::All(EffectService::Ordinary(EnumMap::from_fn(|group| {
                request(&row.replies[&group])
            })))
        }
    }
}

struct ActorOffers {
    sounds: PopulationSoundOffers,
    drawing: Option<()>,
}

impl PopulationTurn for ActorOffers {
    type Inputs = ();
    type Candidate = ();
    type Deferred = Option<()>;
    type Refusal = Infallible;

    fn turn(
        self,
        _: PopulationOffer,
        (): &mut (),
    ) -> Result<PopulationReceipt<(), Option<()>>, Self::Refusal> {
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
    movement_rules: &'a MovementRules,
    appearance_rules: &'a AppearanceRules,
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
                    movement_rules: self.movement_rules,
                    appearance_rules: self.appearance_rules,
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
        if matches!(boost, Some(boost) if boost.marked_stride == super::StrideMark::Marked) {
            marks.contacts.insert(Step(1));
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

fn motion(row: &RoomOrderVector, energy: WholeEnergy) -> (State, Floor, PlayerFrame) {
    let (mut state, held, pressed) = if row.drew_end_of_spin == super::PlayerPicture::EndOfSpin {
        (
            falling_spinner(energy),
            types::button::SHOOT,
            types::button::SHOOT,
        )
    } else if row.boost.is_some() || row.touchdown.is_some() {
        (
            falling_runner(energy),
            Buttons::default(),
            Buttons::default(),
        )
    } else {
        (
            State::appears(Pair { x: ZERO, y: ZERO }, Facing::Right, energy),
            Buttons::default(),
            Buttons::default(),
        )
    };
    let mut held = held;
    let mut items = types::Set::default();
    let floor = Floor::new(row.touchdown.map(|_| 10));
    if row.boost.is_some() {
        state.movement.run.dashing = Dashing::On;
        state.appearance.animation.stage = BoostStage::Stage3;
        state.appearance.animation.laps_left = LapsLeft::WithBooster(Laps::ONE);
        state.appearance.animation.progress = ClipProgress::new(Step(1), Frames::LAST);
        held = Buttons(types::button::RIGHT.0 | types::button::RUN.0);
        items.insert(Item::SpeedBooster);
    }
    if row.hurt_palette == super::HurtPalette::Active {
        state.appearance.hurt_count = HurtCount::new(2).unwrap();
    }
    let inputs = PlayerFrame {
        held,
        pressed,
        items: items.into(),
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
    (state, floor, inputs)
}

fn hud_events(select: SelectButton, energy: WholeEnergy) -> Vec<hud::HudEvent> {
    let picture = Picture::new(0).unwrap();
    let plain = Look::unflipped(picture);
    let art = HudPictures {
        blank: picture,
        digits: [plain; 10],
        full_tank: plain,
        empty_tank: plain,
        reserve_sign: [[plain; 2]; 3],
        icons: Icons {
            missiles: [[plain; 3]; 2],
            super_missiles: [[plain; 2]; 2],
            power_bombs: [[plain; 2]; 2],
            grapple_beam: [[plain; 2]; 2],
            x_ray_scope: [[plain; 2]; 2],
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

fn actor_drawing(row: &RoomOrderVector) -> Option<()> {
    if row.discard_picture == super::ActorPicture::Discarded {
        None
    } else {
        Some(())
    }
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
    let (state, floor, inputs) = motion(row, energy);
    let clips = Clips::new(row.boost.as_ref());
    let mut appearance_rules = AppearanceRules::VANILLA;
    if let Some(boost) = &row.boost {
        appearance_rules.laps_per_stage =
            EnumMap::from_array(boost.laps.map(|value| Laps::new(value).unwrap()));
    }
    let player = Motion {
        state: &state,
        floor: &floor,
        clips: &clips,
        movement_rules: &MovementRules::default(),
        appearance_rules: &appearance_rules,
        inputs,
    };
    let ready = row.boost.is_some()
        || row.touchdown.is_some()
        || row.drew_end_of_spin == super::PlayerPicture::EndOfSpin;
    assert!(row.player_held != super::PlayerWork::Held || !ready);
    let mut actors = actor_offers(row);
    let late = PopulationSoundOffers {
        late_room: core::mem::take(&mut actors.late_room),
        ..PopulationSoundOffers::default()
    };
    let mut sound = RoomSound::new(sender.clone());
    let drawing = actor_drawing(row);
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
    let cut = match cut {
        Ok(cut) => cut,
        Err(error) => panic!("{}: {error:?}", row.id),
    };
    let report = cut.player.map(Running::into_candidate);
    assert_motion(row, report.as_ref());
    let warning = health::State::start_of_play(energy)
        .play_frame(Impact::Absent, &HealthRules::REFERENCE)
        .warning_sound;
    assert_eq!(
        cut.population.unwrap().deferred,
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
        OrdinarySoundOffers {
            player: report.as_ref(),
            warning,
            held_drawing: None,
            hud: &hud_events(select, energy),
            late_population: Some(&late),
        },
        service(row),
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
        room: &rooms.report,
        actors: &actor_offers(row),
        drawing: None,
        appearance: Some(play::PassageSoundAppearance {
            held: &state,
            shoot_held: ButtonHold::Released,
            charge: Charge::new(0).unwrap(),
            content: &Clips::new(None),
        }),
    }
    .run(sender.clone(), service(row))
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
                offer.allowance.cues(),
                offer.waiting.get(),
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
            state.senders[group].queue.cues(),
            &queued(row.after.get(&group)),
            "{id}: {group:?} queue",
        );
        let as_seen = &state.senders[group].progress;
        let expected = match row.after_progress.get(&group) {
            None | Some(Progress::Ready) => SenderProgress::Ready,
            Some(Progress::AwaitClear) => SenderProgress::AwaitClear,
            Some(Progress::AwaitCue) => SenderProgress::AwaitCue(row.after_lines[&group]),
            Some(Progress::AwaitInterruptedClear) => SenderProgress::AwaitInterruptedClear,
            Some(Progress::ClearDelay) => {
                SenderProgress::ClearDelay(NonZeroU8::new(row.after_delay[&group]).unwrap())
            }
        };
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
        let after = match row.refusal.as_deref() {
            Some("WrongQueue") => {
                assert_eq!(report, Err(EffectRefusal::WrongQueue), "{id}");
                before
            }
            Some(refusal) => panic!("{id}: unrecognized refusal {refusal}"),
            None => {
                let report = match report {
                    Ok(report) => report,
                    Err(error) => panic!("{id}: {error:?}"),
                };
                assert_eq!(receipt_rows(&report), row.offers, "{id}: ordered offers");
                let writes: Vec<_> = SoundGroup::IN_TURN_ORDER
                    .iter()
                    .filter_map(|&group| report.writes[group].map(|write| (group, write)))
                    .collect();
                let expected: Vec<_> = row
                    .writes
                    .iter()
                    .map(|(group, value)| (*group, request(value)))
                    .collect();
                assert_eq!(writes, expected, "{id}: service writes");
                let after = report.sender.into_state();
                assert_eq!(
                    after.current.sounds,
                    row.permission_after.unwrap_or(before.current.sounds),
                    "{id}: permission",
                );
                after
            }
        };
        assert_after(row, &after);
        previous.insert(id.clone(), after);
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
                let cues: Vec<_> = report.offers.iter().map(|offer| offer.cue).collect();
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
