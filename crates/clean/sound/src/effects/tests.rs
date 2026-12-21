use super::*;

#[test]
fn playback_rejects_missing_parts_and_release_history_before_advancing() {
    let cue = CueId::Door;
    let part = EffectPartContent {
        spans: Vec::new(),
        loop_start: None,
    };
    let clips = BTreeMap::from([(cue, EffectClip { parts: vec![part] })]);
    for (parts, history) in [
        (vec![], vec![ReleaseMemory::Inactive]),
        (vec![PartState::Finished], vec![]),
        (
            vec![PartState::Finished; 2],
            vec![ReleaseMemory::Inactive; 2],
        ),
    ] {
        let mut group = GroupState {
            history,
            handled: Request::Absent,
            staged: Request::Absent,
            reply: Request::Absent,
            playback: Playback::Active { cue, parts },
        };
        let before = group.clone();
        let result = turn(&mut group, &clips, &BTreeSet::new(), &mut BTreeSet::new());
        assert_eq!(result, Err(EffectTurnError::PartMismatch(cue)));
        assert_eq!(group, before);
    }
}
