use std::collections::BTreeMap;
use std::convert::Infallible;
use std::num::Wrapping;

use enum_map::EnumMap;
use hud::{
    AreaMap, CancelButton, ClickContext, Controls, CountdownInputs, CountdownRuns, Dropped,
    FinishedFrames, FrameCount, HudContent, HudLook, HudPictures, HudState, Icons, MiniMapInputs,
    MiniMapTurn, MiniMapWake, MotherBrainFall, MovedBy, SamusMap, SelectButton, StockAtStart,
};
use play::{
    ContactGeometry, EarlyMiniMap, OrdinarySoundOffers, OwnerCandidate, PassageRoomSound,
    PopulationEncounter, PopulationOffer, PopulationReceipt, RoomSound, RoomSoundReport, Running,
    RunningCut, ScheduledTurn,
};
use player::appearance::{
    Animation, Appearance, AppearanceProgram, AppearanceRules, BoostSound, BoostStage, ButtonHold,
    Charge, Clip, ClipMarks, ClipProgress, Control, Frames, Hold, HurtCount, Laps, LapsLeft,
    Liquid, Pace, Paces, PulseObservations, Reading, Step,
};
use player::health::{self, HealthRules, Impact};
use player::movement::{GetawaySlowdown, MovementRules};
use player::{FrameTurn, PlayerContent, PlayerFrame, PlayerReport, State, Unplayed};
use rooms::doors::{Doors, PassageSounds, PassageWork};
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectBatch, EffectOccasion, EffectOffer,
    EffectRefusal, EffectSender, EffectServiceResult, OfferCurrent, PopulationSoundOffers, Request,
    SenderCheckpoint, SenderProgress, SenderState, SoundGroup, Sounds,
};
use types::item_controls::ItemControlOutcome;
use types::supplies::{Ammo, Reserve, ReserveMode, Stock, Supplies};
use types::{Buttons, Facing, Item, Look, Pair, Parity, Picture, WholeEnergy, ZERO, program};

use super::{
    ActorMoment, PassageCut, RoomOrderVector, Source, final_brightening, passage, passage_cut,
    vectors,
};
use crate::clip_inputs::Clips;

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
    EffectBank::new(&[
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
    assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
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
            queue: match row.before.get(&group) {
                Some(queue) => queue.clone(),
                None => sound::CueQueue::default(),
            },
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

struct NoActorData;

struct ActorOffers {
    sounds: PopulationSoundOffers,
    drawing: super::ActorPicture,
}

impl ActorOffers {
    fn turn(self) -> PopulationReceipt<NoActorData, super::ActorPicture> {
        PopulationReceipt {
            owner: OwnerCandidate {
                candidate: NoActorData,
                deferred: self.drawing,
            },
            encounter: PopulationEncounter::QUIET,
            sounds: self.sounds,
        }
    }
}

fn actor_offers(row: &RoomOrderVector) -> PopulationSoundOffers {
    let mut sounds = PopulationSoundOffers {
        turns: row.actor_turn.clone(),
        picture: Vec::new(),
        late_room: row.late_room.clone(),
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

struct Motion {
    state: State,
    floor: Floor,
    clips: Clips,
    movement_rules: MovementRules,
    appearance_rules: AppearanceRules,
    inputs: PlayerFrame,
}

impl Motion {
    fn turn(
        self,
        encounter: &PopulationEncounter,
        sound: &mut EffectBatch,
    ) -> Result<Running, Unplayed<tilemap::MotionRefusal>> {
        let inputs = PlayerFrame {
            hit: encounter.hit.map(|hit| hit.hit),
            ..self.inputs
        };
        self.state
            .frame(
                FrameTurn {
                    inputs: &inputs,
                    sound: BoostSound::Live(sound),
                },
                &self.floor.world(),
                PlayerContent {
                    movement: &self.floor,
                    appearance: self.clips.view(),
                    movement_rules: &self.movement_rules,
                    appearance_rules: &self.appearance_rules,
                },
            )
            .map(|report| Running::new(report, EarlyMiniMap::Present))
    }
}

fn hold(frames: u8) -> Hold {
    Hold::new(frames).unwrap()
}

fn running_clips(boost: Option<&super::Boost>) -> Clips {
    let shown = || AppearanceProgram::show(hold(1), None);
    let mut marks = ClipMarks::default();
    if matches!(boost, Some(stride) if stride.marked_stride == super::StrideMark::Marked) {
        let _ = marks.contacts.insert(Step(1));
    }
    let clip = Clip::new(
        program::Program(Vec::from([
            shown(),
            shown(),
            program::Step::Family(Control::Again(Step::FIRST)),
        ])),
        marks,
    );
    let boosted = match boost {
        Some(&super::Boost { first_holds, .. }) => first_holds,
        None => [3; 5],
    };
    Clips::new(
        Some(&clip),
        Paces {
            plain: Pace(Vec::from([hold(3), hold(3)])),
            boosted: EnumMap::from_array(
                boosted.map(|first| Pace(Vec::from([hold(first), hold(3)]))),
            ),
        },
    )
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
        match (row.player_picture, &row.boost, row.touchdown) {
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
    let moving = match row.boost {
        Some(_) => super::sound_motion::with_boost(
            &initial,
            Animation {
                stage: BoostStage::Stage3,
                laps_left: LapsLeft::WithBooster(Laps::ONE),
                progress: ClipProgress::new(Step(1), Frames::LAST),
            },
        ),
        None => initial,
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
    let inputs = motion_inputs(row, pressed, energy);
    PlayerFixture {
        state,
        floor,
        inputs,
    }
}

fn motion_inputs(row: &RoomOrderVector, pressed: Buttons, energy: WholeEnergy) -> PlayerFrame {
    PlayerFrame {
        held: match row.boost {
            Some(_) => types::button::RIGHT.union(types::button::RUN),
            None => pressed,
        },
        pressed,
        items: match row.boost {
            Some(_) => types::set_of([Item::SpeedBooster]).into(),
            None => types::Set::default().into(),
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
    }
}

fn hud_events(select: SelectButton, energy: WholeEnergy) -> Vec<hud::HudEvent> {
    let art = plain_pictures();
    let inputs = hud_inputs(select, energy);
    let mut hud = HudState::before_new_file();
    hud.frame_of_play(
        HudContent {
            look: HudLook {
                rules: &hud::Rules::reference(),
                pictures: &art,
            },
            map: &SamusMap::default(),
        },
        &inputs,
    )
    .unwrap()
    .events
}

fn plain_pictures() -> HudPictures {
    let picture = Picture::new(0).unwrap();
    let plain = Look::unflipped(picture);
    HudPictures {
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
    }
}

fn hud_inputs(select: SelectButton, energy: WholeEnergy) -> hud::FrameInputs {
    let counts = EnumMap::from_array([1, 0, 0]);
    hud::FrameInputs {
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
        mini_map: quiet_mini_map(),
        mother_brain_falls: MotherBrainFall::NoFall,
        energy,
        supplies: missile_supplies(counts),
        collected: if select == SelectButton::Pressed {
            Some(hud::Selectable::Ammo(Ammo::Missiles))
        } else {
            None
        },
        click_context: ClickContext::Unrestricted,
        dropped_before_bar: Dropped::Nothing,
        dropped_after_bar: Dropped::Nothing,
        countdown: CountdownInputs {
            runs: CountdownRuns::PresentationOnly,
            start: None,
            finished: FinishedFrames(0),
        },
    }
}

fn quiet_mini_map() -> MiniMapInputs {
    let zero_place = Pair { x: 0, y: 0 };
    MiniMapInputs {
        runs: MiniMapTurn::Held,
        turned_on: MiniMapWake::Unchanged,
        position: zero_place,
        room: hud::Room {
            cell: Pair { x: 0, y: 0 },
            blocks: zero_place,
        },
        map_collected: AreaMap::Uncollected,
    }
}

fn missile_supplies(counts: EnumMap<Ammo, u16>) -> Supplies {
    Supplies {
        energy_capacity: WholeEnergy::new(99).unwrap(),
        reserve: Reserve {
            energy: WholeEnergy::ZERO,
            capacity: WholeEnergy::ZERO,
            mode: ReserveMode::NoTank,
        },
        ammunition: counts.map(|_, count| Stock {
            count,
            capacity: count,
        }),
    }
}

fn ordinary(
    row: &RoomOrderVector,
    sender: &EffectSender,
) -> Result<RoomSoundReport, EffectRefusal> {
    let energy = room_energy(row);
    let mut actors = actor_offers(row);
    let late = PopulationSoundOffers {
        late_room: core::mem::take(&mut actors.late_room),
        ..PopulationSoundOffers::default()
    };
    let mut sound = RoomSound::new(sender.clone());
    let drawing = row.discard_picture;
    let ran = run_cut(row, energy, actors, &mut sound);
    let report = ran.report;
    assert_motion(row, report.as_ref());
    let warning = health::State::start_of_play(energy)
        .play_frame(Impact::Absent, &HealthRules::REFERENCE)
        .warning_sound;
    assert_eq!(
        ran.deferred, drawing,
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

fn room_energy(row: &RoomOrderVector) -> WholeEnergy {
    WholeEnergy::new(if row.low_energy == super::RoomEnergy::Low {
        30
    } else {
        99
    })
    .unwrap()
}

struct RanCut {
    report: Option<PlayerReport>,
    deferred: super::ActorPicture,
}

fn boost_rules(row: &RoomOrderVector) -> AppearanceRules {
    match &row.boost {
        Some(boost) => AppearanceRules {
            laps_per_stage: EnumMap::from_array(boost.laps.map(|value| Laps::new(value).unwrap())),
            ..AppearanceRules::VANILLA
        },
        None => AppearanceRules::VANILLA,
    }
}

type ActorsTurned = Result<PopulationReceipt<NoActorData, super::ActorPicture>, Infallible>;

fn admitted_actors<T: FnOnce(PopulationOffer, &mut NoActorData) -> ActorsTurned>(
    actors: T,
) -> ScheduledTurn<T> {
    ScheduledTurn::Admitted(actors)
}

type MotionTurned = Result<Running, Unplayed<tilemap::MotionRefusal>>;

fn scheduled_player<T: FnOnce(&PopulationEncounter, &mut EffectBatch) -> MotionTurned>(
    row: &RoomOrderVector,
    start: &PlayerStart,
    player: T,
) -> ScheduledTurn<T> {
    match start {
        PlayerStart::FallingSpin | PlayerStart::FallingRun => {
            assert_ne!(row.player_held, super::PlayerWork::Held);
            ScheduledTurn::Admitted(player)
        }
        PlayerStart::Standing => ScheduledTurn::Held,
    }
}

fn row_motion(row: &RoomOrderVector, fixture: PlayerFixture) -> Motion {
    let PlayerFixture {
        state,
        floor,
        inputs,
    } = fixture;
    Motion {
        state,
        floor,
        clips: running_clips(row.boost.as_ref()),
        movement_rules: MovementRules::default(),
        appearance_rules: boost_rules(row),
        inputs,
    }
}

fn run_cut(
    row: &RoomOrderVector,
    energy: WholeEnergy,
    actors: PopulationSoundOffers,
    sound: &mut RoomSound,
) -> RanCut {
    let start = PlayerStart::from_row(row);
    let fixture = motion(row, &start, energy);
    let position = fixture.state.movement.position;
    let player = row_motion(row, fixture);
    let cut = RunningCut {
        population: admitted_actors(|_, NoActorData| {
            Ok(ActorOffers {
                sounds: actors,
                drawing: row.discard_picture,
            }
            .turn())
        }),
        player: scheduled_player(row, &start, |encounter, batch| {
            player.turn(encounter, batch)
        }),
        start: position,
        contact_geometry: ContactGeometry::Available,
    }
    .run(NoActorData, sound);
    let result = cut.expect(&row.id);
    RanCut {
        report: result.player.map(Running::into_candidate),
        deferred: result.population.unwrap().deferred,
    }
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

fn spinning(state: State) -> State {
    let figure = state.figure;
    let pose = figure.pose;
    State {
        figure: player::appearance::Figure {
            pose: player::pose::Pose {
                action: player::pose::Action::Spinning,
                ..pose
            },
            ..figure
        },
        ..state
    }
}

fn crossing(row: &RoomOrderVector, cut: PassageCut, sender: &EffectSender) -> RoomSoundReport {
    let appeared = State::appears(Pair { x: ZERO, y: ZERO }, Facing::Right, WholeEnergy::ZERO);
    let state = if row.held_spin == Some(CueId::PlainSpin) {
        spinning(appeared)
    } else {
        appeared
    };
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
            content: running_clips(None).view(),
        }),
    )
    .unwrap()
}

fn carried_lines(after: &BTreeMap<SoundGroup, CueId>) -> EnumMap<SoundGroup, Request> {
    EnumMap::from_fn(|group| match after.get(&group) {
        Some(&cue) => Request::Cue(cue),
        None => Request::Absent,
    })
}

fn assert_after(row: &RoomOrderVector, state: &SenderCheckpoint) {
    let id = &row.id;
    assert_eq!(
        state.request_lines,
        carried_lines(&row.after_lines),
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
    previous
        .get(name)
        .cloned()
        .expect("a continued case follows its earlier case")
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
    let constructed = file
        .room_offer_order
        .iter()
        .filter(|row| row.source == Source::Constructed);
    let _ = constructed.fold(BTreeMap::new(), |seen, row| sound_cut(&bank, seen, row));
}

fn sound_cut(
    bank: &EffectBank,
    mut previous: BTreeMap<String, SenderCheckpoint>,
    row: &RoomOrderVector,
) -> BTreeMap<String, SenderCheckpoint> {
    let id = &row.id;
    let before = carried_checkpoint(row, &previous);
    let carried = EffectSender::restore(bank, before.clone()).unwrap();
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
        None => completed_state(row, report, &before),
    };
    assert_after(row, &after);
    let _ = previous.insert(id.clone(), after);
    previous
}

fn completed_state(
    row: &RoomOrderVector,
    report: Result<RoomSoundReport, EffectRefusal>,
    before: &SenderCheckpoint,
) -> SenderCheckpoint {
    let id = &row.id;
    let outcome = report.expect(id);
    assert_eq!(outcome.offers, row.offers, "{id}: ordered offers");
    let writes = Vec::from_iter(
        SoundGroup::IN_TURN_ORDER
            .iter()
            .filter_map(|&group| service_write(outcome.writes, group)),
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

fn service_write(writes: EffectServiceResult, group: SoundGroup) -> Option<super::ServiceWrite> {
    writes[group].map(|write| super::ServiceWrite { group, write })
}

fn picture_moment(row: &RoomOrderVector) -> Option<ActorMoment> {
    row.actor_offers
        .iter()
        .map(|offer| offer.moment)
        .rfind(|moment| matches!(moment, ActorMoment::ActorPicture))
        .or(row.cry_at_picture)
}

fn actor_sound_moments(row: &mut RoomOrderVector) {
    for &super::ActorOffer { cue, moment, .. } in &row.actor_offers {
        match moment {
            ActorMoment::ActorTurn => row.actor_turn.push(EffectOffer::usual(cue)),
            ActorMoment::ActorPicture => assert_eq!(cue, CueId::CeresBabyCry),
            ActorMoment::LateRoom => row.late_room.push(EffectOffer::usual(cue)),
        }
    }
}

#[test]
fn recorded_receipts_run_with_their_stated_owner_opportunities() {
    let bank = bank();
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    let file = vectors();
    for row in file
        .room_offer_order
        .into_iter()
        .filter(|row| row.source == Source::Recorded)
    {
        check_recorded(row, &sender);
    }
}

fn check_recorded(mut row: RoomOrderVector, sender: &EffectSender) {
    match row.id.as_str() {
        "R-door-then-land" => {
            row.actor_turn.push(EffectOffer::usual(CueId::Door));
            let landing = RoomOrderVector {
                touchdown: Some(CueId::Land),
                ..row
            };
            assert_receipts(&landing, &ordinary(&landing, sender).unwrap());
        }
        "R-warning-before-drawing" => {
            let warning = RoomOrderVector {
                low_energy: super::RoomEnergy::Low,
                player_picture: super::PlayerPicture::EndOfSpin,
                ..row
            };
            assert_receipts(&warning, &ordinary(&warning, sender).unwrap());
        }
        "R-door-quieting" => {
            let quieting = RoomOrderVector {
                held_spin: Some(CueId::PlainSpin),
                ..row
            };
            assert_receipts(
                &quieting,
                &crossing(&quieting, PassageCut::FirstQuieting, sender),
            );
        }
        id => {
            assert_eq!(
                id, "R-actor-sound-moments",
                "unrecognized recorded case {id}"
            );
            check_sound_moments(row, sender);
        }
    }
}

fn check_sound_moments(mut row: RoomOrderVector, sender: &EffectSender) {
    actor_sound_moments(&mut row);
    let pictured = RoomOrderVector {
        cry_at_picture: picture_moment(&row),
        ..row
    };
    assert_actor_cues(&ordinary(&pictured, sender).unwrap());
}

fn assert_actor_cues(report: &RoomSoundReport) {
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
}

fn assert_receipts(row: &RoomOrderVector, report: &RoomSoundReport) {
    assert_eq!(report.offers, row.offers, "{}: ordered offers", row.id);
    if let Some(permission) = row.permission_after {
        assert_eq!(
            report.sender.state().current.sounds,
            permission,
            "{}: permission",
            row.id
        );
    }
}
