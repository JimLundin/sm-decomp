use audio_transport::{CueBank, CueKey, CueRow, EffectClip, Protection, SoundGroup};

pub fn opening_bank(mut clip: impl FnMut(CueKey) -> Option<EffectClip>) -> CueBank {
    use CueKey as Key;
    use Protection::{Ordinary, Protected};
    use SoundGroup::{Action, Ambient, Contact};
    [
        (Key::FOOTSTEP, Contact, Ordinary),
        (Key::SPIN, Action, Ordinary),
        (Key::END_SPIN, Action, Ordinary),
        (Key::LAND, Contact, Ordinary),
        (Key::BEAM, Action, Ordinary),
        (Key::SAMUS_SILENCE, Action, Ordinary),
        (Key::BACKGROUND_SILENCE, Ambient, Ordinary),
        (Key::DOOR, Contact, Protected),
        (Key::SHAFT_EXPLOSION, Ambient, Ordinary),
    ]
    .into_iter()
    .map(|(key, group, protection)| {
        (
            key,
            CueRow {
                group,
                protection,
                clip: clip(key),
            },
        )
    })
    .collect()
}
