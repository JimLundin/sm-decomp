#![expect(
    clippy::panic,
    reason = "Invalid bank fixtures must fail with their field or cut"
)]
use super::*;

#[test]
fn bank_keys_survive_delivery_clear_and_next_presentation() {
    let root: Table =
        toml::from_str(&vector_file::read("audio-transport").unwrap()).expect("fixture mix");
    let mut state = fresh_state(silent_song(&root["fixture_mix"]));
    let group = SoundGroup::Ambient;
    let first = CueKey::new(257);
    let next = CueKey::new(513);
    let content = Content {
        cues: [first, next]
            .into_iter()
            .map(|key| {
                (
                    key,
                    CueRow {
                        group,
                        protection: Protection::Ordinary,
                        clip: None,
                    },
                )
            })
            .collect(),
        tracks: Vec::new(),
    };
    let offers = [enabled_offer(first, 2), enabled_offer(next, 2)];
    play(&mut state, &content, &offers, ONE_EFFECT_TURN);
    assert_eq!(state.request_lines[group], Request::Cue(first));
    play(&mut state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(state.groups[group].reply, Request::Cue(first));
    play(&mut state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(
        state.senders[group].progress,
        SenderProgress::ClearDelay(nz(2))
    );
    for _ in 0..3 {
        play(&mut state, &content, &[], ONE_EFFECT_TURN);
    }
    assert_eq!(state.request_lines[group], Request::Absent);
    assert_eq!(state.groups[group].reply, Request::Absent);
    play(&mut state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(state.request_lines[group], Request::Cue(next));
    assert_eq!(
        state.senders[group].progress,
        SenderProgress::AwaitCue(next)
    );
    play(&mut state, &content, &[], ONE_EFFECT_TURN);
    assert_eq!(state.groups[group].reply, Request::Cue(next));
}

const EFFECT_ONLY: FrameCadence = FrameCadence {
    effects: EffectCadence::WithoutService(TurnCount::ONE),
    music: TurnCount::ZERO,
};

fn cue_key(value: &Value) -> CueKey {
    CueKey::new(
        u16::try_from(value.as_integer().expect("numeric cue key")).expect("16-bit cue key"),
    )
}

fn bank_content(row: &Table) -> Content {
    let mut cues = CueBank::new();
    for value in array(row, "rows") {
        let row = table(value);
        keys(row, "key group protection clip");
        let cue = cue_key(&row["key"]);
        let old = cues.insert(
            cue,
            CueRow {
                group: named(text(row, "group")),
                protection: named(text(row, "protection")),
                clip: row
                    .get("clip")
                    .is_some_and(|_| flag(row, "clip"))
                    .then(bank_clip),
            },
        );
        assert!(old.is_none(), "duplicate bank key {cue:?}");
    }
    Content {
        cues,
        tracks: Vec::new(),
    }
}

fn bank_clip() -> EffectClip {
    EffectClip {
        parts: vec![EffectPartContent {
            spans: vec![EffectSpan {
                duration: EffectTurns(nz(12)),
                pitch: ep(24),
                timbre: TimbreId(0),
                motion: None,
            }],
            loop_start: None,
        }],
    }
}

fn queues(value: &Value) -> enum_map::EnumMap<SoundGroup, CueQueue> {
    let mut queues = enum_map::enum_map! { _ => CueQueue::default() };
    for (group, cues) in table(value) {
        queues[named::<SoundGroup>(group)] =
            queue_of(cues.as_array().expect("cue queue").iter().map(cue_key));
    }
    queues
}

fn bank_offer(value: &Value) -> Offered {
    let row = table(value);
    keys(row, "key allowance permission");
    let permission = match row
        .get("permission")
        .map(|v| v.as_str().expect("permission"))
    {
        None | Some("Enabled") => OfferPermission::Enabled,
        Some("Disabled") => OfferPermission::Disabled,
        Some("Demo") => OfferPermission::Demo,
        Some("Explosion") => OfferPermission::Explosion,
        Some(other) => panic!("unknown permission {other}"),
    };
    Offered {
        permission,
        ..enabled_offer(cue_key(&row["key"]), byte(row, "allowance"))
    }
}

pub fn offer_vector(row: &Table, mix: &Value) {
    keys(row, "id rows queues offers after_queues");
    let content = bank_content(row);
    let mut state = fresh_state(silent_song(mix));
    if let Some(initial) = row.get("queues") {
        for (group, queue) in queues(initial) {
            assert!(
                queue
                    .cues()
                    .iter()
                    .all(|key| content.cues[key].group == group)
            );
            state.senders[group].queue = queue;
        }
    }
    let offers: Vec<_> = array(row, "offers").iter().map(bank_offer).collect();
    play(&mut state, &content, &offers, NO_TURN);
    for (group, expected) in queues(&row["after_queues"]) {
        assert_eq!(
            state.senders[group].queue,
            expected,
            "{} {group:?} queue",
            text(row, "id")
        );
    }
}

pub fn allowance_vector(row: &Table) {
    keys(row, "id accepted rejected");
    for (field, valid) in [("accepted", true), ("rejected", false)] {
        for value in ints(row, field) {
            let count = u8::try_from(value).expect("fixture count fits in a byte");
            let constructed = Allowance::new(count);
            let decoded = Value::Integer(value).try_into::<Allowance>();
            assert_eq!(constructed.is_some(), valid, "construct {value}");
            assert_eq!(decoded.ok(), constructed, "deserialize {value}");
            if let Some(allowance) = constructed {
                assert_eq!(allowance.get(), count);
            }
        }
    }
}

fn playback_fixture(value: &Value) -> Playback {
    let row = table(value);
    keys(row, "key phase");
    let cue = cue_key(&row["key"]);
    match text(row, "phase") {
        "Prepared" => Playback::Prepared { cue },
        "Active" => Playback::Active {
            cue,
            parts: vec![PartState::Live(LivePart {
                voice: EffectVoiceId::V7,
                cursor: 1,
                instruction: 10,
                pitch: ep(24),
                fraction: 0,
                motion: None,
            })],
        },
        other => panic!("unknown playback phase {other}"),
    }
}

fn check_effect_cut(row: &Table, audio: &GroupState, label: &str) {
    keys(row, "key phase voices instruction reply");
    let (cue, phase) = match audio.playback {
        Playback::Prepared { cue } => (cue, "Prepared"),
        Playback::Active { cue, .. } => (cue, "Active"),
        Playback::Empty => panic!("{label}: unexpectedly empty playback"),
    };
    assert_eq!(cue, cue_key(&row["key"]), "{label} playback key");
    assert_eq!(phase, text(row, "phase"), "{label} phase");
    assert_eq!(
        audio.playback.owned_voices(),
        effect_voices(row, "voices"),
        "{label} voices"
    );
    let reply = Request::Cue(cue_key(&row["reply"]));
    assert_eq!(audio.reply, reply, "{label} reply");
    assert_eq!(audio.handled, reply, "{label} handled");
    if row.contains_key("instruction") {
        let parts = live_parts(&audio.playback);
        assert_eq!(parts.len(), 1, "{label} live part count");
        assert_eq!(
            parts[0].1.instruction,
            byte(row, "instruction"),
            "{label} instruction"
        );
    }
}

pub fn effect_vector(row: &Table, mix: &Value) {
    keys(row, "id rows staged handled playback after");
    let content = bank_content(row);
    let mut state = fresh_state(silent_song(mix));
    let group = SoundGroup::Contact;
    let cue = cue_key(&row["staged"]);
    assert_eq!(content.cues[&cue].group, group);
    let staged = Request::Cue(cue);
    state.request_lines[group] = staged;
    let audio = &mut state.groups[group];
    audio.staged = staged;
    audio.handled = row
        .get("handled")
        .map_or(Request::Absent, |v| Request::Cue(cue_key(v)));
    audio.playback = row
        .get("playback")
        .map_or(Playback::Empty, playback_fixture);
    for (cut, after) in array(row, "after").iter().enumerate() {
        play(&mut state, &content, &[], EFFECT_ONLY);
        let label = format!("{} cut {}", text(row, "id"), cut.saturating_add(1));
        let audio = &state.groups[group];
        assert_eq!(audio.staged, staged, "{label} staged");
        if content.cues[&cue].clip.is_none() {
            assert_eq!(
                audio.history,
                vec![ReleaseMemory::Inactive; 2],
                "{label} history"
            );
        }
        check_effect_cut(table(after), audio, &label);
    }
}
