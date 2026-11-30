use game_time::{Clock, PlayTime};

#[must_use]
pub fn after_work(time: PlayTime, health: samus_health::State, fresh: bool) -> PlayTime {
    if fresh && (1..=i16::MAX.cast_unsigned()).contains(&health.energy.whole.get()) {
        Clock::restore(time).advance(game_time::QualifiedOpportunity)
    } else {
        time
    }
}
