use sound::{CueId, EffectOffer};

pub(crate) fn expected(names: &[String]) -> Vec<EffectOffer> {
    names.iter().map(String::as_str).map(offer).collect()
}

fn offer(name: &str) -> EffectOffer {
    let known = match name {
        "menu-opens" => Some(CueId::ContactSilence),
        "cursor-moved" => Some(CueId::MenuCursor),
        "choice-made" => Some(CueId::FileChosen),
        "selected" => Some(CueId::MenuSelected),
        _ => None,
    };
    assert_ne!(known, None, "unknown menu offer {name}");
    let cue = known.expect("unknown menu offer");
    EffectOffer::usual(cue)
}
