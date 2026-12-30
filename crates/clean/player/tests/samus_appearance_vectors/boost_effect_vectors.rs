use super::AppearanceVectors;
use super::{
    ClipTable, Library, VectorInputs, animation, clip, frame, hold, read_file, stage_laps,
    untouched,
};
use enum_map::EnumMap;
use player::appearance::{
    Appearance, AppearanceRefusal, AppearanceRules, AppearanceUpdate, BoostSound, BoostStage,
    FramePart, Frames, LapsLeft, Step, update,
};
use player::appearance::{AppearanceProgram, Control};
use sound::frame::{AudioPlayback, EffectCadence, FrameCadence, TurnCount};
use sound::{
    Admission, Content, CueAllowance, CueId, CueQueue, EchoWrites, EffectBank, EffectBankRow,
    EffectDisposition, EffectOccasion, EffectOffer, EffectOfferResult, EffectRefusal, EffectSender,
    EffectWork, GroupState, Loudness, OfferCurrent, OfferPermission, Playback, ReleaseMemory,
    Request, ResidentMusicReply, SenderCheckpoint, SenderProgress, SongMix, SongState, SoundGroup,
    SoundsWaiting,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use types::program;
use types::set_of;
use vector_file::NonEmpty;

const FOOTSTEP: EffectOffer = EffectOffer::usual(CueId::Footstep);
const BOOSTING: EffectOffer = EffectOffer::usual(CueId::Boosting);

#[test]
fn boost_uses_the_chosen_queue_after_the_earlier_stride() {
    let AppearanceVectors { mut file, library } = read_file();
    let clip = running_clip(file.clips.remove("run").unwrap().steps, Vec::from([4]));
    let bank = effect_bank(SoundGroup::Ambient);
    let before = awaiting_silence();
    let expected_after = with_queue(
        before.clone(),
        SoundGroup::Ambient,
        &[CueId::ShaftExplosion, CueId::Footstep, CueId::Boosting],
    );
    let sender = EffectSender::restore(&bank, before.clone()).unwrap();

    let mut batch = sender.clone().batch();
    let sound = BoostSound::Live(&mut batch);
    let AppearanceUpdate { after, outputs } = boost(&clip, &library, sound).unwrap();
    assert_eq!(sender.state(), &before);
    assert_eq!(outputs.offers().collect::<Vec<_>>(), [FOOTSTEP, BOOSTING]);
    assert_ne!(outputs.contact, None, "outputs.contact must not be None");
    assert_boost(after, Frames(5), 4);
    check_refusals(&clip, &library, &bank, &sender);

    let reports = [
        joined(FOOTSTEP, SoundGroup::Ambient, 1),
        joined(BOOSTING, SoundGroup::Ambient, 2),
    ];
    assert_eq!(batch.offers, reports);
    assert_eq!(batch.sender.state(), &expected_after);
    check_staged(
        &bank,
        SenderTurn {
            before,
            after: expected_after,
        },
        &outputs.offers().collect::<Vec<EffectOffer>>(),
        &reports,
    );
}

#[test]
fn five_waiting_uses_stage_three_pace_and_joins_the_boost() {
    let AppearanceVectors { library, .. } = read_file();
    let rows = [4, 4, 3, 2, 4].map(|frames| AppearanceProgram::show(hold(frames), None));
    let steps = rows
        .into_iter()
        .chain([program::Step::Family(Control::Again(Step::FIRST))])
        .collect::<Vec<program::Step<AppearanceProgram>>>();
    let clip = running_clip(NonEmpty::try_from(steps).unwrap(), Vec::new());
    let bank = effect_bank(SoundGroup::Contact);
    let before = with_queue(
        SenderCheckpoint::new(OfferCurrent::ENABLED),
        SoundGroup::Contact,
        &[CueId::Footstep; 5],
    );
    let expected_after = with_queue(
        before.clone(),
        SoundGroup::Contact,
        &[CueId::Footstep; 5]
            .into_iter()
            .chain([CueId::Boosting])
            .collect::<Vec<CueId>>(),
    );
    let sender = EffectSender::restore(&bank, before.clone()).unwrap();

    let mut batch = sender.clone().batch();
    let sound = BoostSound::Live(&mut batch);
    let AppearanceUpdate { after, outputs } = boost(&clip, &library, sound).unwrap();
    assert_eq!(sender.state(), &before);
    assert_eq!(outputs.offers().collect::<Vec<_>>(), [BOOSTING]);
    assert_eq!(outputs.contact, None);
    assert_boost(after, Frames(3), 3);

    let reports = [joined(BOOSTING, SoundGroup::Contact, 5)];
    assert_eq!(batch.offers, reports);
    assert_eq!(batch.sender.state(), &expected_after);
}

fn effect_bank(boost_queue: SoundGroup) -> EffectBank {
    let row = |cue, group| EffectBankRow::new(cue, group, EffectOccasion::Usual, CueAllowance::Six);
    EffectBank::new(&[
        row(CueId::Footstep, boost_queue),
        row(CueId::Boosting, boost_queue),
        row(CueId::Land, SoundGroup::Contact),
        row(CueId::ShaftExplosion, SoundGroup::Ambient),
        EffectBankRow::new(
            CueId::BackgroundSilence,
            SoundGroup::Ambient,
            EffectOccasion::Usual,
            CueAllowance::Fifteen,
        ),
    ])
    .unwrap()
}

fn awaiting_silence() -> SenderCheckpoint {
    let contact = with_queue(
        SenderCheckpoint::new(OfferCurrent::ENABLED),
        SoundGroup::Contact,
        &[CueId::Land; 4],
    );
    let awaiting = with_sender(
        contact,
        SoundGroup::Ambient,
        &sound::sender::SenderState {
            queue: queue(&[CueId::ShaftExplosion]),
            progress: SenderProgress::AwaitCue(CueId::BackgroundSilence),
        },
    );
    SenderCheckpoint {
        request_lines: awaiting.request_lines.map(ambient_line),
        ..awaiting
    }
}

fn with_queue(checkpoint: SenderCheckpoint, group: SoundGroup, cues: &[CueId]) -> SenderCheckpoint {
    SenderCheckpoint {
        senders: checkpoint
            .senders
            .map(|each, sender| requeued(each, sender, group, cues)),
        ..checkpoint
    }
}

fn requeued(
    each: SoundGroup,
    sender: sound::sender::SenderState,
    chosen: SoundGroup,
    cues: &[CueId],
) -> sound::sender::SenderState {
    if each == chosen {
        sound::sender::SenderState {
            queue: queue(cues),
            ..sender
        }
    } else {
        sender
    }
}

fn with_sender(
    checkpoint: SenderCheckpoint,
    group: SoundGroup,
    replacement: &sound::sender::SenderState,
) -> SenderCheckpoint {
    SenderCheckpoint {
        senders: checkpoint
            .senders
            .map(|each, sender| replaced(each, sender, group, replacement)),
        ..checkpoint
    }
}

fn replaced(
    each: SoundGroup,
    sender: sound::sender::SenderState,
    chosen: SoundGroup,
    replacement: &sound::sender::SenderState,
) -> sound::sender::SenderState {
    if each == chosen {
        replacement.clone()
    } else {
        sender
    }
}

fn ambient_line(group: SoundGroup, line: Request) -> Request {
    match group {
        SoundGroup::Ambient => Request::Cue(CueId::BackgroundSilence),
        SoundGroup::Action | SoundGroup::Contact => line,
    }
}

fn queue(cues: &[CueId]) -> CueQueue {
    CueQueue::try_from(cues.iter().copied().collect::<VecDeque<CueId>>()).unwrap()
}

fn running_clip(steps: NonEmpty<program::Step<AppearanceProgram>>, contacts: Vec<u8>) -> ClipTable {
    ClipTable {
        steps,
        contacts,
        kick: None,
        fast_fall: None,
        rising: None,
    }
}

struct StageTiming {
    first_hold: u8,
    laps: u8,
}

const fn stage_timing(stage: BoostStage) -> StageTiming {
    match stage {
        BoostStage::Stage0 => StageTiming {
            first_hold: 9,
            laps: 2,
        },
        BoostStage::Stage1 => StageTiming {
            first_hold: 7,
            laps: 3,
        },
        BoostStage::Stage2 => StageTiming {
            first_hold: 5,
            laps: 4,
        },
        BoostStage::Stage3 => StageTiming {
            first_hold: 3,
            laps: 3,
        },
        BoostStage::Boosting => StageTiming {
            first_hold: 1,
            laps: 4,
        },
    }
}

fn boost(
    running: &ClipTable,
    library: &Library,
    sound: BoostSound<'_>,
) -> Result<AppearanceUpdate, AppearanceRefusal> {
    let fixture = clip(running, Vec::new());
    let paces = player::appearance::Paces {
        boosted: library
            .paces
            .boosted
            .clone()
            .map(|stage, pace| first_held(&pace, stage_timing(stage).first_hold)),
        ..library.paces.clone()
    };
    let updated_library = Library {
        clips: BTreeMap::new(),
        pulse_colours: library.pulse_colours,
        paces,
    };
    let frame = boosting_frame();
    let content =
        updated_library.content(Vec::from([super::clip_for(frame.inputs.figure, &fixture)]));
    let before = Appearance {
        animation: animation(4, 1, 3, 1),
        ..untouched()
    };
    let rules = AppearanceRules {
        laps_per_stage: EnumMap::from_fn(|stage| stage_laps(stage_timing(stage).laps)),
        ..AppearanceRules::VANILLA
    };
    update(
        before,
        &frame,
        sound,
        &player::appearance::AppearanceModel {
            content: content.view(),
            rules: &rules,
        },
    )
}

fn boosting_frame() -> player::appearance::AppearanceFrame {
    frame(
        &VectorInputs {
            pose: super::StartingFigure {
                figure: super::upright(player::pose::Action::Running),
            },
            dash: player::appearance::Dash::On,
            run_held: player::appearance::ButtonHold::Held,
            items: Vec::from([types::Item::SpeedBooster]),
            ..VectorInputs::default()
        },
        set_of([FramePart::Movement]),
    )
}

fn first_held(pace: &player::appearance::Pace, first_hold: u8) -> player::appearance::Pace {
    let player::appearance::Pace(holds) = pace;
    let (_, rest) = holds.split_first().unwrap();
    player::appearance::Pace(
        std::iter::once(hold(first_hold))
            .chain(rest.iter().copied())
            .collect(),
    )
}

fn assert_boost(after: Appearance, first_hold: Frames, laps: u8) {
    assert_eq!(after.animation.stage, BoostStage::Boosting);
    assert_eq!(after.animation.progress.step(), Step::FIRST);
    assert_eq!(after.animation.progress.time_left(), first_hold);
    assert_eq!(
        after.animation.laps_left,
        LapsLeft::WithBooster(stage_laps(laps))
    );
}

fn joined(offer: EffectOffer, queue: SoundGroup, waiting: u8) -> EffectOfferResult {
    EffectOfferResult {
        cue: offer.cue,
        occasion: offer.occasion,
        allowance: CueAllowance::Six,
        queue,
        waiting: SoundsWaiting::new(waiting).unwrap(),
        permission: OfferPermission::Enabled,
        result: EffectDisposition::Joined,
    }
}

struct RefusalCase {
    alternate_occasion: Option<EffectOccasion>,
    refusal: EffectRefusal,
}

fn boosting_row(occasion: EffectOccasion) -> EffectBankRow {
    EffectBankRow::new(
        CueId::Boosting,
        SoundGroup::Ambient,
        occasion,
        CueAllowance::Six,
    )
}

fn refusing_bank(bank: &EffectBank, other_occasion: Option<EffectOccasion>) -> EffectBank {
    let original_rows = Vec::<EffectBankRow>::from(bank.clone());
    let rows = original_rows
        .into_iter()
        .filter(|row| row.cue != CueId::Boosting);
    let other_row = other_occasion.map(boosting_row);
    EffectBank::new(&Vec::from_iter(rows.chain(other_row))).unwrap()
}

fn check_refusals(
    running: &ClipTable,
    library: &Library,
    bank: &EffectBank,
    original_sender: &EffectSender,
) {
    for RefusalCase {
        alternate_occasion: other_occasion,
        refusal,
    } in [
        RefusalCase {
            alternate_occasion: None,
            refusal: EffectRefusal::UnknownCue,
        },
        RefusalCase {
            alternate_occasion: Some(EffectOccasion::Touchdown),
            refusal: EffectRefusal::UnknownOccasion,
        },
    ] {
        let sender = original_sender.state();
        let refusing_bank = refusing_bank(bank, other_occasion);
        let saved_sender = sender.clone();
        let mut probe = EffectSender::restore(&refusing_bank, saved_sender.clone()).unwrap();
        assert_eq!(
            probe.offer(FOOTSTEP).unwrap(),
            joined(FOOTSTEP, SoundGroup::Ambient, 1)
        );
        assert_eq!(probe.offer(BOOSTING), Err(refusal));
        let carried = EffectSender::restore(&refusing_bank, saved_sender.clone()).unwrap();
        let mut batch = carried.batch();
        assert_eq!(
            boost(running, library, BoostSound::Live(&mut batch)),
            Err(AppearanceRefusal::Sound(refusal)),
        );
        assert_eq!(sender, &saved_sender);
    }
}

fn group_state(group: SoundGroup) -> GroupState {
    GroupState {
        history: std::iter::repeat_n(
            ReleaseMemory::Inactive,
            if group == SoundGroup::Contact { 2 } else { 1 },
        )
        .collect(),
        handled: Request::Absent,
        staged: if group == SoundGroup::Ambient {
            Request::Cue(CueId::BackgroundSilence)
        } else {
            Request::Absent
        },
        reply: Request::Absent,
        playback: Playback::Empty,
    }
}

fn sound_state(
    sender: SenderCheckpoint,
    groups: EnumMap<SoundGroup, GroupState>,
    echo_delay: u8,
) -> sound::State {
    let resident = ResidentMusicReply {
        identity: "invented".into(),
        original_byte: 0,
    };
    sound::State {
        sender,
        groups,
        song: SongState {
            tracks: Vec::new(),
            mix: SongMix {
                master: Loudness(0),
                percussion: 0,
                echo_voices: BTreeSet::new(),
                echo_left: 0,
                echo_right: 0,
                echo_delay,
                feedback: 0,
                filter: 0,
                echo_enabled: EchoWrites::Disabled,
            },
        },
        music_reply: resident.clone(),
        resident_music_reply: resident,
        reservations: BTreeSet::new(),
    }
}

struct SenderTurn {
    before: SenderCheckpoint,
    after: SenderCheckpoint,
}

fn check_staged(
    bank: &EffectBank,
    SenderTurn { before, after }: SenderTurn,
    offers: &[EffectOffer],
    reports: &[EffectOfferResult],
) {
    let groups = EnumMap::from_fn(group_state);
    let content = Content {
        effect_bank: bank.clone(),
        effects: BTreeMap::new(),
        tracks: Vec::new(),
    };
    let admission = Admission {
        timbres: 0,
        echo_delay: 2,
    };
    let state = sound_state(before, groups.clone(), admission.echo_delay);
    let mut audio = AudioPlayback::restore(&content, admission, state, None).unwrap();
    let work: Vec<EffectWork> = offers.iter().copied().map(EffectWork::Offer).collect();
    let frame = audio
        .play(
            &work,
            FrameCadence {
                effects: EffectCadence::WithoutService(TurnCount::ZERO),
                music: TurnCount::ZERO,
            },
        )
        .unwrap();
    assert_eq!(frame.offers, reports);
    assert_eq!(audio.state().sender, after);
    assert_eq!(audio.state().groups, groups);
}
