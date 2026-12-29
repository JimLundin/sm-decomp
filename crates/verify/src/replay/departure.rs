pub(crate) mod scoped;

use super::result::Outcome;
use super::{data_failure, explosion::word, landing_site};
use oracle_record::FrameRecord;

#[derive(Clone, Copy)]
pub(crate) struct ReceivingCut<'a> {
    pub(crate) previous: &'a FrameRecord,
    pub(crate) current: &'a FrameRecord,
    pub(crate) cut: u64,
}

pub(crate) fn check_receiving(
    production: &game::production::Production,
    receiving: ReceivingCut<'_>,
) -> Result<(), Outcome> {
    use game::production::played::departure::Scene;
    let ReceivingCut { current, cut, .. } = receiving;
    let missing = || data_failure(Some(cut), "departure loader state");
    let run = production.departure().ok_or_else(missing)?;
    let Scene::Flight(flight) = &run.scene else {
        return Err(missing());
    };
    let clock = production.world().frame_clock.ok_or_else(missing)?;
    let video = production.video().ok_or_else(missing)?;
    if !run.is_loading()
        || word(current, 0x0998)? != 6
        || super::zebes::destination(word(current, 0xd914)?) != Some(flight.flow.destination())
        || clock.finished_frames != word(current, 0x05b6)?
        || matches!(
            flight.subtitles(),
            scenes::zebes::content::SubtitleChoice::WithJapanese
        ) != (word(current, 0x09e2)? != 0)
    {
        Err(Outcome::Difference {
            cut,
            field: "departure.schedule".to_owned(),
        })
    } else {
        super::compared(
            cut,
            &[
                landing_site::observed_work(landing_site::opening_work(current)?)?,
                landing_site::light(&crate::ppu::registers(&current.ppu)),
            ],
            &[
                landing_site::upload(run.carry.landing.phase())?,
                landing_site::light(&video.committed),
            ],
        )
    }
}
