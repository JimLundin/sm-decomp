use session::play_time::{Clock, PlayTime};

#[must_use]
pub fn after_work(
    time: PlayTime,
    health: player::health::State,
    fresh: super::passage::WorkStart,
) -> PlayTime {
    if fresh.began() && (1..=i16::MAX.cast_unsigned()).contains(&health.energy.whole.get()) {
        Clock::restore(time).advance(session::play_time::QualifiedOpportunity)
    } else {
        time
    }
}
