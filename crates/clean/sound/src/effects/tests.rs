use super::{
    AdmittedGroup, BTreeMap, CueId, EffectClip, EffectPartContent, GroupState, Inadmissible,
    NonZeroU8, PartState, Playback, ReleaseMemory, Request,
};

#[test]
fn playback_rejects_missing_parts_and_release_history_before_advancing() {
    let cue = CueId::Door;
    let part = EffectPartContent {
        spans: Vec::new(),
        loop_start: None,
    };
    let clips = BTreeMap::from([(cue, EffectClip { parts: vec![part] })]);
    for (parts, history) in [
        (Vec::new(), vec![ReleaseMemory::Inactive]),
        (vec![PartState::Finished], Vec::new()),
        (
            vec![PartState::Finished; 2],
            vec![ReleaseMemory::Inactive; 2],
        ),
    ] {
        let group = GroupState {
            history,
            handled: Request::Absent,
            staged: Request::Absent,
            reply: Request::Absent,
            playback: Playback::Active { cue, parts },
        };
        let result = AdmittedGroup::restore(group, &clips);
        assert_eq!(result.unwrap_err(), Inadmissible::LivePartShape);
    }
}

#[test]
fn inactive_history_survives_admission_and_an_effect_replacement() {
    let cue = CueId::Footstep;
    let part = EffectPartContent {
        spans: Vec::new(),
        loop_start: None,
    };
    let clips = BTreeMap::from([(cue, EffectClip { parts: vec![part] })]);
    let state = GroupState {
        history: vec![
            ReleaseMemory::Inactive,
            ReleaseMemory::Active(NonZeroU8::MIN),
        ],
        handled: Request::Absent,
        staged: Request::Absent,
        reply: Request::Absent,
        playback: Playback::Active {
            cue,
            parts: vec![PartState::Finished],
        },
    };
    let mut group = AdmittedGroup::restore(state.clone(), &clips).unwrap();
    assert_eq!(GroupState::from(group.clone()), state);
    group.prepare(cue, &clips[&cue]);
    assert_eq!(GroupState::from(group).history, state.history);
}
