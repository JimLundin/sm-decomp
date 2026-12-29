use crate::flashback::state::{DrawRank, EncounterState};

const PAIR_RANK: DrawRank = DrawRank::FOREMOST;

pub(crate) fn taken(state: &EncounterState) -> Vec<DrawRank> {
    let rings = state.rings.values().flatten().map(|ring| ring.rank);
    let bursts = state.bursts.values().flatten().map(|burst| burst.rank);
    let pair = state.next_pair.map(|_| PAIR_RANK);
    rings.chain(bursts).chain(pair).collect()
}

pub(crate) fn claim(taken: &mut Vec<DrawRank>) -> DrawRank {
    let rank = core::iter::successors(Some(DrawRank::FOREMOST), |rank| Some(rank.behind()))
        .find(|rank| !taken.contains(rank))
        .unwrap_or(DrawRank::FOREMOST);
    taken.push(rank);
    rank
}
