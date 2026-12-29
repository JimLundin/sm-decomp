use sound::{CueId, EffectOffer};

pub(crate) fn expected(names: &[String]) -> Vec<EffectOffer> {
    names
        .iter()
        .map(|name| {
            let cue = match name.as_str() {
                "menu-opens" => Some(CueId::ContactSilence),
                "cursor-moved" => Some(CueId::MenuCursor),
                "choice-made" => Some(CueId::FileChosen),
                "selected" => Some(CueId::MenuSelected),
                _ => None,
            };
            assert_ne!(cue, None, "unknown menu offer {name}");
            let cue = cue.expect("unknown menu offer");
            EffectOffer::usual(cue)
        })
        .collect()
}
