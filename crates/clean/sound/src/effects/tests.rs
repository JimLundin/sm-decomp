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
    let clips = BTreeMap::from([(
        cue,
        EffectClip {
            parts: ::std::vec::Vec::from([part]),
        },
    )]);
    for (parts, history) in [
        (Vec::new(), ::std::vec::Vec::from([ReleaseMemory::Inactive])),
        (::std::vec::Vec::from([PartState::Finished]), Vec::new()),
        (
            Vec::from([PartState::Finished, PartState::Finished]),
            Vec::from([ReleaseMemory::Inactive, ReleaseMemory::Inactive]),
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
    let clips = BTreeMap::from([(
        cue,
        EffectClip {
            parts: ::std::vec::Vec::from([part]),
        },
    )]);
    let state = GroupState {
        history: ::std::vec::Vec::from([
            ReleaseMemory::Inactive,
            ReleaseMemory::Active(NonZeroU8::MIN),
        ]),
        handled: Request::Absent,
        staged: Request::Absent,
        reply: Request::Absent,
        playback: Playback::Active {
            cue,
            parts: ::std::vec::Vec::from([PartState::Finished]),
        },
    };
    let mut group = AdmittedGroup::restore(state.clone(), &clips).unwrap();
    assert_eq!(GroupState::from(group.clone()), state);
    group.prepare(cue, clips.get(&cue).expect("the prepared clip"));
    assert_eq!(GroupState::from(group).history, state.history);
}
