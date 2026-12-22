use sound::{CueId, EffectOffer};

pub(crate) fn expected(names: &[String]) -> Vec<EffectOffer> {
    names
        .iter()
        .map(|name| {
            let cue = match name.as_str() {
                "menu-opens" => CueId::ContactSilence,
                "cursor-moved" => CueId::MenuCursor,
                "choice-made" => CueId::FileChosen,
                "selected" => CueId::MenuSelected,
                other => panic!("unknown menu offer {other}"),
            };
            EffectOffer::usual(cue)
        })
        .collect()
}
