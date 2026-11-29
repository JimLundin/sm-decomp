//! One entry per spec entry: what the player sees, its kind and its switch.

use types::{Checked, Kind, Switch};

/// A spec entry's id, one per entry, named as the spec names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BehaviourId {
    /// A newly created Samus stands at rest where and as she is made (§1.5).
    NewlyCreated,
    /// The intro stands her still facing left and keeps the rest of her State (§1.6).
    TheIntroStandsHerLeft,
    /// What her sprite shows beyond her pose (§2).
    HowSheIsDrawn,
    /// How her horizontal speed builds, brakes and halts (§3).
    SpeedBuildsAndBrakes,
    /// The extra speed she builds running with run held (§3).
    Dash,
    /// Whether she is dashing, from a run with run held until something ends it (§3).
    Dashing,
    /// How turning round or reversing a spin makes her skid (§3).
    TurningRound,
    /// A pose change preserves the supplied cannon direction for a following attempt.
    TransitionFiringAim,
    /// The 1 px step forward into another running pose (§3).
    AimingAndShooting,
    /// Her descent facing the screen on a moving elevator (§3).
    RidingTheElevator,
    /// How she takes off, spins, hops and jumps again (§4).
    Jumping,
    /// The pull that holds her on the floor after each horizontal move (§4).
    FollowingTheGround,
    /// A frame's moves follow the pose she started it in, and it reports where they leave
    /// her (§4).
    MovesAsShePosed,
    /// How a taller new pose is fitted between what is above and below her (§4).
    PoseFitAfterMoves,
    /// How starting to crouch or morph lowers her, and a change of shape ends a bounce (§4).
    ShrinkingLowersHer,
    /// Gravity, the fall's limit, and when a rise ends (§5).
    RisingAndFalling,
    /// How she steers, keeps or loses her drift in the air (§5).
    DriftInTheAir,
    /// A spin entered as a turn ends, which falls without the limit (§5).
    Moonfall,
    /// How a spin near a wall readies, then kicks off it (§6).
    WallJump,
    /// Publish the floor response actually accepted this frame.
    AcceptedFloorResponse,
    /// Ordered touchdown sound opportunities and separate graphics permission.
    TouchdownRequests,
    /// What touching down does to her speeds, and the ball's bounces (§6).
    Landing,
    /// What decides her next pose, and when the change acts (§7).
    PoseFollows,
    /// The pad's rows, and how a row is chosen (§7).
    PadChart,
    /// The aim a next pose takes from the held buttons (§7).
    Aiming,
    /// The poses that what her moves met chooses over the pad (§7).
    WhatHerMovesMet,
    /// The poses that last as long as their animation, and what their end hands over (§7).
    AnimationEnds,
    /// Latest signed ordinary travel, retained for firing and refreshed by the caller (§8).
    TravelledDistances,
    /// How a move into a solid block stops her flush against its face (§8).
    BlocksStopFlush,
    /// How a wall halts her and a ceiling ends her rise, but for a change of shape's (§8).
    WallsAndCeilings,
    /// How solid enemies stop her, by the gap between the boxes (§8).
    SolidEnemies,
    /// How sloped floors and ceilings seat, lift, push and stop her (§8).
    SlopesCarry,
    /// How a sloped floor shortens the move she makes along it (§8).
    SlopesSlowTheWalk,
    /// Which cells her moves and looks reach, and which she is inside (§8).
    TouchedCells,
    /// How the remaining kinds of cell meet her motion (§8).
    OtherBlockKinds,
    /// Her motion asks the room about spans of her body and reads each cell's answer in order
    /// (§8).
    HerMotionAsksSpans,
    /// A question the room refuses refuses her frame, and nothing of her State changes (§8).
    TheRoomRefuses,
    /// How the top speed is tested part by part (§9).
    WordwiseTopSpeed,
    /// The push time a hit gives, counting down at each frame's end (§12).
    PushTime,
    /// A push due starting once her moves are made, if her pose admits one (§12).
    PushStarts,
    /// How the push throws her its side, up or down (§12).
    PushMoves,
    /// The backward leap, a straight jump travelling backward (§12).
    BackwardLeap,
    /// The push's end, handing her back falling at 0 (§12).
    PushEnds,
    /// The drop the frame after a push ends in `Recoiling` (§12).
    AfterThePush,
    /// The flyby queues a shove without interrupting the current cut.
    GetawayArms,
    /// The next cut selects the recoil pose and a travel side.
    GetawayStarts,
    /// A floor allows the sideways shove to continue; a wall ends it.
    GetawayTravels,
}

/// A catalogue entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// Its id.
    pub id: BehaviourId,
    /// The spec entry's summary: what the player sees.
    pub summary: &'static str,
    /// The kind the spec entry names first: mechanic, quirk, timing, output or encoding.
    pub kind: Kind,
    /// As the spec entry's `switch:` says: `none` is fixed, `parameter` a parameter (its numbers
    /// in `Rules`), a named rule a toggle.
    pub switch: Switch,
    /// How the spec checks it: by vectors, or on the original alone.
    pub checked: Checked,
}

/// The catalogue, in spec order.
pub const CATALOGUE: [Behaviour; 47] = [
    Behaviour {
        id: BehaviourId::NewlyCreated,
        summary: "a newly created Samus stands at rest where and as she is made, with nothing under way and nothing remembered.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TheIntroStandsHerLeft,
        summary: "the intro stands her still, aimed forward, facing left, and keeps the rest of her State.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::HowSheIsDrawn,
        summary: "what her sprite shows beyond her pose's parts, from the items switched on.",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::OriginalOnly,
    },
    Behaviour {
        id: BehaviourId::SpeedBuildsAndBrakes,
        summary: "how her horizontal speed builds towards a top speed, brakes and halts, by what she is doing.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Dash,
        summary: "the extra speed she builds running with run held, and its cap, higher with the speed booster.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Dashing,
        summary: "she dashes from a run with run held until a halt, a turn or the pad's let-go ends it; her dash's size doesn't say whether she does.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TurningRound,
        summary: "turning round, or reversing a spin, makes her skid the old way and brake before she goes the new way.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TransitionFiringAim,
        summary: "a pose change can preserve the gun direction for a following cannon attempt.",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::AimingAndShooting,
        summary: "changing into another running pose steps her 1 px forward.",
        kind: Kind::Quirk,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RidingTheElevator,
        summary: "facing the screen on a moving elevator, she goes down with it.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Jumping,
        summary: "how she takes off, starts a spin or a hop, jumps again with space jump, and takes off again with jump held through a landing.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FollowingTheGround,
        summary: "on the ground she is pulled down onto the floor after each horizontal move.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::MovesAsShePosed,
        summary: "a frame's moves follow the pose she started it in, and the frame reports where they leave her.",
        kind: Kind::Timing,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PoseFitAfterMoves,
        summary: "when her new pose is taller, she is pushed clear of what is above or below her, or the change is refused or becomes a crouch.",
        kind: Kind::Timing,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ShrinkingLowersHer,
        summary: "the frame she starts to crouch or morph, she is lowered; a change of shape started from a bouncing ball ends its bounce.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RisingAndFalling,
        summary: "gravity, the fall's limit, and when a rise ends.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::DriftInTheAir,
        summary: "how she steers, keeps or loses her drift in the air.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Moonfall,
        summary: "a spin entered as a turn ends falls without the limit and can't jump.",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WallJump,
        summary: "a spin near a wall readies, then kicks off it.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::AcceptedFloorResponse,
        summary: "publish the floor response actually accepted this frame.",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TouchdownRequests,
        summary: "a real touchdown offers its sounds and a separate touchdown graphics opportunity.",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Landing,
        summary: "what touching down does to her speeds, by what she is doing, and the ball's bounces.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PoseFollows,
        summary: "what decides her next pose, and when the change acts.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PadChart,
        summary: "the pad's rows, by what she is doing, and how a row is chosen.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Aiming,
        summary: "the aim a next pose takes from the held buttons.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WhatHerMovesMet,
        summary: "the poses that what her moves met chooses over the pad.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::AnimationEnds,
        summary: "the poses that last as long as their animation, and what their end hands over.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TravelledDistances,
        summary: "shots inherit the latest ordinary travel in each direction, including the fraction.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BlocksStopFlush,
        summary: "a move into a solid block stops her flush against its face.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WallsAndCeilings,
        summary: "a wall halts her; a ceiling ends her rise, except while her body changes shape.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SolidEnemies,
        summary: "how solid enemies stop her, judged by the gap between the boxes.",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SlopesCarry,
        summary: "how sloped floors and ceilings seat her, lift her, push her down and stop her.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SlopesSlowTheWalk,
        summary: "a sloped floor shortens the move she makes along it.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TouchedCells,
        summary: "which cells her moves and looks reach, and which she is inside, in order.",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::OtherBlockKinds,
        summary: "how the remaining kinds of cell meet her motion.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::HerMotionAsksSpans,
        summary: "her motion asks the room about spans of her body, one for each line a move or a look tests, and reads each cell's answer in the span's order.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TheRoomRefuses,
        summary: "when the room refuses a question her frame asks, the frame is refused and nothing of her State changes.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WordwiseTopSpeed,
        summary: "the top speed is tested part by part.",
        kind: Kind::Quirk,
        switch: Switch::Toggle,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PushTime,
        summary: "the push time counts down once at each frame's end.",
        kind: Kind::Timing,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PushStarts,
        summary: "push time left with no push under way starts one after her moves, if her pose admits one.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PushMoves,
        summary: "in the push she is thrown the push's side, up or down; only back and jump change it.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BackwardLeap,
        summary: "the backward leap is a straight jump travelling backward with its own speeds.",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PushEnds,
        summary: "the first frame she starts with a push under way and no push time left ends it.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::AfterThePush,
        summary: "the frame after a push ends in `Recoiling`, she drops by her speed and falls or lands.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::GetawayArms,
        summary: "The flyby queues a shove for the next cut.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::GetawayStarts,
        summary: "She takes the recoil pose and chooses the side of the view.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::GetawayTravels,
        summary: "A floor stops only downward travel; a sideways stop ends the shove.",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
];
