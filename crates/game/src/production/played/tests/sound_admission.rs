use super::{
    Doors, Fault, Frame, Outputs, Pair, Passing, Progress, RoomDisplay, RoomVideo, State, clock,
    completing_passage, content, held_passage, hud_frame, inputs, passage, passing, rules, state,
};
use crate::production::RoomSnapshot;
use crate::production::{
    AdmissionFault, Production, ProductionFault, RoomAdmission, RoomCut, SceneFrame, SceneOutputs,
    Unsupported,
};
use enum_map::EnumMap;
use player::pose::Action;
use rooms::doors::{FadeTime, Passage, Phase};
use sound::{
    CueAllowance, CueId, EffectDisposition, EffectOccasion, EffectOfferResult, EffectRefusal,
    EffectService, OfferPermission, Request, SenderCheckpoint, SenderProgress, SoundGroup, Sounds,
    SoundsWaiting,
};
use types::Parts;

struct SenderCase {
    cue: CueId,
    phase: SenderProgress,
    fault: EffectRefusal,
}

fn ambient_sender(cue: CueId, phase: SenderProgress) -> State {
    let base = state(Vec::new());
    let mut request_lines = base.sender.request_lines;
    request_lines[SoundGroup::Ambient] = Request::Cue(cue);
    let mut senders = base.sender.senders;
    senders[SoundGroup::Ambient] = sound::SenderState {
        progress: phase,
        ..senders[SoundGroup::Ambient].clone()
    };
    State {
        sender: SenderCheckpoint {
            senders,
            request_lines,
            ..base.sender
        },
        ..base
    }
}

#[test]
fn room_sender_rejects_wrong_queue_and_interrupted_lines_before_play() {
    let admission = RoomAdmission::new(content(), rules()).unwrap();
    let video = RoomVideo::default();
    let progress = Progress::default();
    for SenderCase { cue, phase, fault } in [
        SenderCase {
            cue: CueId::Door,
            phase: SenderProgress::Ready,
            fault: EffectRefusal::WrongQueue,
        },
        SenderCase {
            cue: CueId::ShaftExplosion,
            phase: SenderProgress::AwaitInterruptedClear,
            fault: EffectRefusal::InterruptedLine,
        },
    ] {
        let room = ambient_sender(cue, phase);
        let saved = admission
            .save(&super::quiet_snapshot(&room, &video, &progress))
            .unwrap();
        let expected = || AdmissionFault::Played(Fault::Sound(fault));
        let fresh = admission.admit(RoomSnapshot {
            room,
            video: Box::new(video.clone()),
            cartridge: None,
            clock: clock(),
            progress: progress.clone(),
        });
        assert_eq!(fresh.err(), Some(expected()));
        assert_eq!(admission.restore(&saved).err(), Some(expected()));
    }
}

fn begin(room: State) -> Production {
    RoomAdmission::new(content(), rules())
        .unwrap()
        .admit(RoomSnapshot {
            room,
            video: Box::default(),
            cartridge: None,
            clock: clock(),
            progress: Progress::default(),
        })
        .unwrap()
}

pub(super) fn advance(
    game: &mut Production,
    passing: &Passing,
    display: RoomDisplay,
) -> Result<Outputs, ProductionFault> {
    let frame = Frame {
        inputs: &inputs(types::Buttons::default()),
        passing,
        hud: hud_frame(),
    };
    let cut = RoomCut {
        pictures: display,
        ..frame.into()
    };
    Ok(game
        .advance(SceneFrame::Played(cut).into())?
        .scene
        .and_then(SceneOutputs::played)
        .expect("room turn must return its sound receipts")
        .room)
}

fn sender(game: &Production) -> &SenderCheckpoint {
    &game
        .composed()
        .unwrap()
        .mode
        .as_ref()
        .and_then(crate::ModeState::played)
        .expect("expected continued room play")
        .sender
}

#[derive(Clone, Copy)]
enum SoundStart {
    OnPad,
    Crossing,
}

fn sound_start(start: SoundStart) -> State {
    let mut room = state(Vec::new());
    match start {
        SoundStart::OnPad => {
            let samus = room.samus.movement.position;
            room.station.place_pad(
                actors::shaft::pad::PadAndCover::arrival(
                    Pair {
                        x: samus.x.pixel(),
                        y: samus.y.pixel(),
                    },
                    &rules().ceres,
                )
                .pad_cover,
            );
            room.hold_whole_energy(types::WholeEnergy::new(29).unwrap());
        }
        SoundStart::Crossing => {
            room.passage.replace_doors(Doors::Passing(doorway()));
        }
    }
    room.samus.appearance.prepare_action(Action::Spinning);
    room
}

fn doorway() -> Passage {
    Passage::through(rooms::doors::Door {
        doorway: types::DoorwayId(0),
        items_dark: rooms::doors::ItemVisibility::Visible,
    })
}

fn joined(cue: CueId, queue: SoundGroup, allowance: CueAllowance) -> EffectOfferResult {
    EffectOfferResult {
        cue,
        queue,
        allowance,
        occasion: EffectOccasion::Usual,
        permission: OfferPermission::Enabled,
        waiting: SoundsWaiting::NONE,
        result: EffectDisposition::Joined,
    }
}

fn spin_end() -> EffectOfferResult {
    joined(CueId::SpinEnded, SoundGroup::Action, CueAllowance::Fifteen)
}

fn suppressed_spin(waiting: u8) -> EffectOfferResult {
    EffectOfferResult {
        permission: OfferPermission::Disabled,
        waiting: SoundsWaiting::new(waiting).unwrap(),
        result: EffectDisposition::Disabled,
        ..spin_end()
    }
}

pub(in crate::production) fn service(opportunity: EffectService) -> Passing {
    let Passing { timing, admitted } = passing();
    let audio = admitted.audio;
    Passing {
        timing,
        admitted: passage::Admitted {
            audio: passage::PassageAudio {
                service: passage::RoomSoundService::All(opportunity),
                ..audio
            },
            ..admitted
        },
    }
}

pub(in crate::production) fn replies(ambient: Request) -> EnumMap<SoundGroup, Request> {
    EnumMap::from_array([Request::Absent, ambient, Request::Absent])
}

#[test]
fn low_energy_precedes_held_drawing_even_with_display_discarded() {
    let warning = joined(
        CueId::LowEnergyWarning,
        SoundGroup::Contact,
        CueAllowance::Six,
    );
    for display in [RoomDisplay::Encode, RoomDisplay::Discard] {
        let mut game = begin(sound_start(SoundStart::OnPad));
        let out = advance(&mut game, &passing(), display).unwrap();
        assert_eq!(out.movement, None, "out.movement must be None");
        assert_eq!(out.effects, [warning, spin_end()]);
        let fresh = sound::SenderCheckpoint::new(sound::OfferCurrent::ENABLED);
        let mut senders = fresh.senders;
        for offer in [warning, spin_end()] {
            senders[offer.queue] = sound::SenderState {
                queue: std::collections::VecDeque::from([offer.cue])
                    .try_into()
                    .unwrap(),
                ..senders[offer.queue].clone()
            };
        }
        let expected = sound::SenderCheckpoint { senders, ..fresh };
        assert_eq!(sender(&game), &expected);
        assert_eq!(out.effect_writes, EnumMap::default());
    }
    let mut room = sound_start(SoundStart::OnPad);
    let action = room.samus.figure.pose.action;
    room.samus.appearance.prepare_action(action);
    let control = advance(&mut begin(room), &passing(), RoomDisplay::Encode).unwrap();
    assert_eq!(control.effects, [warning]);
}

#[test]
fn quieting_orders_both_silences_before_the_disabled_draw() {
    let mut game = begin(sound_start(SoundStart::Crossing));
    let out = advance(&mut game, &passing(), RoomDisplay::Encode).unwrap();
    assert_eq!(
        out.effects,
        [
            joined(
                CueId::SamusSilence,
                SoundGroup::Action,
                CueAllowance::Fifteen
            ),
            joined(
                CueId::BackgroundSilence,
                SoundGroup::Ambient,
                CueAllowance::Fifteen
            ),
            suppressed_spin(1),
        ]
    );
    assert_eq!(sender(&game).current.sounds, Sounds::Disabled);
}

#[test]
fn brightening_draws_once_at_work_start_and_releases_on_completion() {
    let mut room = muted(sound_start(SoundStart::Crossing));
    room.passage.replace_doors(Doors::Passing(Passage {
        phase: Phase::Brightening(FadeTime(14)),
        ..doorway()
    }));
    let mut game = begin(room);
    let draw = advance(&mut game, &held_passage(), RoomDisplay::Discard).unwrap();
    assert_eq!(draw.effects, [suppressed_spin(0)]);
    assert_eq!(sender(&game).current.sounds, Sounds::Disabled);
    let resumed = advance(&mut game, &completing_passage(), RoomDisplay::Discard).unwrap();
    assert_eq!(resumed.effects, []);
    assert_eq!(sender(&game).current.sounds, Sounds::Enabled);
}

fn muted(room: State) -> State {
    let sender = room.sender;
    let current = sender.current;
    State {
        sender: sound::SenderCheckpoint {
            current: sound::OfferCurrent {
                sounds: Sounds::Disabled,
                ..current
            },
            ..sender
        },
        ..room
    }
}

enum RoomSoundWork {
    HeldOnPad,
    Passage,
}

impl RoomSoundWork {
    fn room(self) -> State {
        match self {
            Self::HeldOnPad => sound_start(SoundStart::OnPad),
            Self::Passage => sound_start(SoundStart::Crossing),
        }
    }
}

#[test]
fn discarding_display_preserves_room_turn_and_queued_sound() {
    for work in [RoomSoundWork::HeldOnPad, RoomSoundWork::Passage] {
        let mut encoded = begin(work.room());
        let mut discarded = encoded.clone();
        let drawn = advance(&mut encoded, &passing(), RoomDisplay::Encode).unwrap();
        let skipped = advance(&mut discarded, &passing(), RoomDisplay::Discard).unwrap();
        let joined = drawn
            .effects
            .iter()
            .find(|effect| effect.result == EffectDisposition::Joined);
        assert_ne!(joined, None);
        let expected = Outputs {
            serviced_vram: Vec::new(),
            samus_body: None,
            ..drawn
        };
        assert_eq!(expected, skipped);
        assert_eq!(sender(&encoded), sender(&discarded));
        assert_eq!(encoded.mode(), discarded.mode());
    }
}

fn delivered_sender(
    withheld: &sound::SenderCheckpoint,
    queued: &[sound::EffectOfferResult],
    writes: sound::EffectServiceResult,
) -> sound::SenderCheckpoint {
    let mut senders = withheld.senders.clone();
    let mut request_lines = withheld.request_lines;
    for offer in queued
        .iter()
        .filter(|offer| offer.result == EffectDisposition::Joined)
    {
        let group = offer.queue;
        assert_eq!(writes[group], Some(Request::Cue(offer.cue)));
        senders[group] = sound::SenderState {
            queue: sound::CueQueue::default(),
            progress: SenderProgress::AwaitCue(offer.cue),
        };
        request_lines[group] = Request::Cue(offer.cue);
    }
    sound::SenderCheckpoint {
        senders,
        request_lines,
        current: withheld.current,
    }
}

#[test]
fn room_service_uses_replies_only_at_an_admitted_opportunity() {
    for work in [RoomSoundWork::HeldOnPad, RoomSoundWork::Passage] {
        let initial = begin(work.room());
        let mut withheld = initial.clone();
        let queued = advance(&mut withheld, &passing(), RoomDisplay::Encode).unwrap();
        assert_eq!(queued.effect_writes, EnumMap::default());
        let mut held = initial.clone();
        let cleared = advance(
            &mut held,
            &service(EffectService::Held),
            RoomDisplay::Encode,
        )
        .unwrap();
        assert_eq!(cleared.effects, queued.effects);
        assert_eq!(
            cleared.effect_writes,
            EnumMap::from_fn(|_| Some(Request::Absent))
        );
        assert_eq!(sender(&held), sender(&withheld));
        let mut delivered = initial;
        let sent = advance(
            &mut delivered,
            &service(EffectService::Ordinary(replies(Request::Absent))),
            RoomDisplay::Encode,
        )
        .unwrap();
        assert_eq!(sent.effects, queued.effects);
        let expected = delivered_sender(sender(&withheld), &queued.effects, sent.effect_writes);
        assert_eq!(sender(&delivered), &expected);
    }
}

struct RefusedService {
    work: RoomSoundWork,
    refusal: Fault,
}

#[test]
fn refused_service_discards_the_whole_room_turn_and_allows_retry() {
    let bad = EffectRefusal::WrongQueue;
    for RefusedService { work, refusal } in [
        RefusedService {
            work: RoomSoundWork::HeldOnPad,
            refusal: Fault::Sound(bad),
        },
        RefusedService {
            work: RoomSoundWork::Passage,
            refusal: Fault::RoomSound(play::RoomSoundRefusal::Sender(bad)),
        },
    ] {
        let mut game = begin(work.room());
        let mut control = game.clone();
        let saved = game.save().unwrap();
        let wrong = replies(Request::Cue(CueId::Door));
        let failed = advance(
            &mut game,
            &service(EffectService::Ordinary(wrong)),
            RoomDisplay::Encode,
        );
        assert_eq!(
            failed,
            Err(ProductionFault::Unsupported(Unsupported::Played(refusal)))
        );
        assert_eq!(game.save().unwrap(), saved);
        assert_eq!(game, control);
        let valid = service(EffectService::Ordinary(replies(Request::Absent)));
        let retried = advance(&mut game, &valid, RoomDisplay::Encode).unwrap();
        let direct = advance(&mut control, &valid, RoomDisplay::Encode).unwrap();
        assert_eq!(retried, direct);
        assert_eq!(game.save().unwrap(), control.save().unwrap());
    }
}

fn with_effect_bank(
    content: crate::production::played::Content,
    effect_bank: sound::EffectBank,
) -> crate::production::played::Content {
    crate::production::played::Content {
        effect_bank,
        ..content
    }
}

fn lowered_first(rows: &[sound::EffectBankRow]) -> sound::EffectBank {
    let first = rows.first().copied().unwrap();
    assert_ne!(first.allowance, CueAllowance::One.cues());
    let lowered = sound::EffectBankRow {
        allowance: CueAllowance::One.cues(),
        ..first
    };
    let changed_rows: Vec<sound::EffectBankRow> = core::iter::once(lowered)
        .chain(rows.iter().skip(1).copied())
        .collect();
    sound::EffectBank::new(&changed_rows).unwrap()
}

#[test]
fn room_save_uses_effect_rows_independently_of_their_order() {
    use sound::EffectBank;

    let original = content();
    let rules = rules();
    let admitted = RoomAdmission::new(original.clone(), rules.clone()).unwrap();
    let room = state(Vec::new());
    let video = RoomVideo::default();
    let progress = Progress::default();
    let saved = admitted
        .save(&super::quiet_snapshot(&room, &video, &progress))
        .unwrap();
    let rows = Vec::from_iter(Vec::from(original.effect_bank.clone()).into_iter().rev());
    let reordered = with_effect_bank(original.clone(), EffectBank::new(&rows).unwrap());
    let restored = RoomAdmission::new(reordered, rules.clone())
        .unwrap()
        .restore(&saved)
        .unwrap();
    assert_eq!(restored.room, room);

    let changed = with_effect_bank(original, lowered_first(&rows));
    let admission = RoomAdmission::new(changed, rules).unwrap();
    assert_eq!(
        admission.restore(&saved).err(),
        Some(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        admission.admit(room_snapshot(room, video, progress)).err(),
        None,
        "the room snapshot must be admitted"
    );
}

fn room_snapshot(room: State, video: RoomVideo, progress: Progress) -> RoomSnapshot {
    RoomSnapshot {
        room,
        video: Box::new(video),
        cartridge: None,
        clock: clock(),
        progress,
    }
}
