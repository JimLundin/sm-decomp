use super::{
    AdmittedGroup, BTreeMap, CueId, EffectClip, EffectPartContent, GroupState, Inadmissible,
    NonZeroU8, PartState, Playback, ReleaseMemory, Request,
};

fn empty_clip(cue: CueId) -> BTreeMap<CueId, EffectClip> {
    let part = EffectPartContent {
        spans: Vec::new(),
        loop_start: None,
    };
    BTreeMap::from([(
        cue,
        EffectClip {
            parts: Vec::from([part]),
        },
    )])
}

#[test]
fn playback_rejects_missing_parts_and_release_history_before_advancing() {
    let cue = CueId::Door;
    let clips = empty_clip(cue);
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
    let clips = empty_clip(cue);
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
    assert_eq!(group.clone().into_state(), state);
    group.prepare(&clips, cue).expect("the prepared clip");
    assert_eq!(group.into_state().history, state.history);
}
