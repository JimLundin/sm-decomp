use crate::blackout::FinishedPasses;
use shared_random::RandomSequence;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandOn {
    pub finished: FinishedPasses,
    pub random: RandomSequence,
}
