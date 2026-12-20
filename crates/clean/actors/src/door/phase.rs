use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quarter {
    First,
    Second,
    Third,
    Fourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Closed,
    Closing(Quarter),
    Lingering,
    Locked,
    Open,
    Opening(Quarter),
    Placed,
    Slammed,
    Slamming(Quarter),
    Standing,
    Starting,
    Unseen,
    Wall,
}
