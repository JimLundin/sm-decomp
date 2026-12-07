use super::Fault;
use data::assets::audio::cue_name;
use std::collections::BTreeSet;

pub(super) fn validate_bank(bank: &data::assets::audio::ResidentAudio) -> Result<(), Fault> {
    const CUES: usize = 8;
    if bank.echo_delay > 15
        || bank.content.tracks.len() != 2
        || bank.content.effects.len() != CUES
        || bank.aliases.len() != CUES
        || bank.instruments.is_empty()
        || bank
            .instruments
            .iter()
            .any(|instrument| bank.samples.get(usize::from(instrument.sample.0)).is_none())
        || bank.samples.iter().any(|sample| {
            sample.frames == 0
                || !sample.frames.is_multiple_of(16)
                || sample
                    .loop_from
                    .is_some_and(|start| start >= sample.frames || !start.is_multiple_of(16))
        })
    {
        return Err(Fault::Invalid("resident resources"));
    }
    let mut ports = BTreeSet::new();
    for &cue in bank.content.effects.keys() {
        let Some(alias) = bank.aliases.get(cue_name(cue)) else {
            return Err(Fault::Invalid("resident cue aliases"));
        };
        if alias.byte == 0 || cue.group() != alias.group || !ports.insert((alias.group, alias.byte))
        {
            return Err(Fault::Invalid("resident cue aliases"));
        }
    }
    Ok(())
}
