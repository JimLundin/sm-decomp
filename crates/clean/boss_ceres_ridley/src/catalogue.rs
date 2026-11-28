//! The catalogue: one behaviour for each entry of the spec, with its kind, its switch and how it
//! is checked.

use enum_map::{Enum, EnumMap};
use types::{Checked, Kind, Switch, by_member};

/// A behaviour of the spec, by its entry id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum BehaviourId {
    /// A door counts its wait off by one each run, and steps when it runs out.
    Waiting,
    /// A door sees her when she was within the reach on both axes.
    SheIsNear,
    /// A placed door shows itself, then hides and chooses to stand open or closed.
    RoomStart,
    /// A closed or open door looks for her every few frames.
    Polling,
    /// A closed door that sees her hisses and slides open.
    Opening,
    /// An open door that no longer sees her slides shut.
    Closing,
    /// Once Ridley has fled, the shaft's door is an unseen wall.
    ShaftWall,
    /// Which phases block her.
    Solid,
    /// Which phases are drawn.
    Shown,
    /// During the escape, the doors keep the station shaking.
    EscapeShakes,
    /// The doors' palette takes the calm or the escape colours.
    TheDoorsColours,
    /// The arrival puts the pad under her and the cover below it; she is held.
    PadPlaced,
    /// The pad holds her still for a second before it lowers her.
    PadWaits,
    /// The pad lowers her a pixel a run to the shaft's floor, then lets her go.
    PadCarries,
    /// The pad's two figures take turns.
    PadFlickers,
    /// The cover hides the shaft's floor until she stands on it.
    CoverHides,
    /// Before the escape, the beacon steps through its colour sets.
    BeaconCycles,
    /// Before the escape, the platform shows its two looks in turn.
    PlatformTurns,
    /// How many steps of a door's fade the screen has taken when the shaft's actors run.
    FadeStepsTaken,
    /// The door of Ridley's room stands open behind her a moment.
    RidleyRoomStart,
    /// Then it slams shut over four figures.
    SlamShut,
    /// The shut door stays locked while Ridley lives.
    LockedIn,
    /// While the door of Ridley's room is shut, Ridley's drawing draws it.
    DrawnWithRidley,
    /// During Ridley's getaway two walls stand at his room's sides.
    GetawayWalls,
    /// As she enters his room Ridley is placed in the dark, the baby in his hold.
    RidleyPlaced,
    /// Once the passage into his room is over he waits a fixed while, then wakes.
    RidleyWaits,
    /// The baby stays in his hold.
    BabyHeld,
    /// The baby fidgets through its figures.
    BabyFidgets,
    /// At the end of each fidget the baby, one time in two, cries and glows.
    BabyCries,
    /// Once awake his eye lights up out of the dark, a step each run.
    EyeFadesIn,
    /// Then his body fades in, a set every few runs; with the last he turns tangible.
    BodyFadesIn,
    /// Tangible, he holds still a moment before he roars.
    ReadyToRoar,
    /// He roars, shuts his jaws and sits; then he takes off.
    Roars,
    /// From his moving until his take-off, his tail hangs still behind him.
    TailAtRest,
    /// Now and then, at random, his tail's curl changes.
    TailCurls,
    /// Tangible, his tail's tip hits her within its reach once her protection has run out.
    TailHits,
    /// He crouches, hops up and to the left twice, then springs into the air.
    TakesOff,
    /// He rises faster and faster until he is high enough, then starts to slow.
    Rises,
    /// Rising, he slows until he is high enough, then hovers.
    SlowsDown,
    /// He hovers until she is nearly out of energy, or he reaches his point or tires and attacks.
    Hovers,
    /// Each run he hovers, his speed is pulled to his point.
    PulledToHisPoint,
    /// He moves by his speed within the room's bounds, shaking it as he meets its left side fast.
    Flies,
    /// He pulls toward a spot above the room, then coasts.
    FliesOutOfReach,
    /// When he stops, he places both walls and selects the getaway colours.
    GetawayBackdrop,
    /// He flies past, shaking the scenery and asking movement to move her aside.
    GetawayPass,
    /// His flyby picture turns and grows; the baby and wings follow the game clock.
    GetawayPicture,
    /// Placed with the room, each vent waits a random 1 to 32 runs before its first puff.
    VentPlaced,
    /// A vent runs only while it is in view, or nearly.
    VentInView,
    /// A vent's first run starts its wait; when the wait runs out its first puff comes.
    VentWaits,
    /// A puff shows its seven figures, three runs each, then the vent rests.
    VentPuffs,
    /// Between puffs the vent rests unseen, then puffs again.
    VentRests,
    /// A puff reaches a box that grows out of the vent the way it faces.
    PuffReach,
    /// A puff that touches her once her protection is spent pushes her away from the vent.
    PuffTouches,
    /// The whole tail starts swinging as he takes off.
    TailComesLoose,
    /// Each link waits for the swing, then for its curl, before moving.
    TailFollows,
    /// Links swing between limits or settle at a whip mark.
    TailSwings,
    /// He can aim the tail below her when hovering or starting an attack.
    TailWhips,
    /// After all links settle, the base starts a new swing.
    TailRecovers,
    /// A whip stretches the links, which then draw in.
    TailStretches,
    /// Linked offsets determine the tail's curve.
    TailBends,
    /// Fast swings make a swish every sixteen runs.
    TailSwishes,
    /// Load the art for the warning and countdown and copy the text colours.
    WarningArt,
    /// The warning's art arrives over successive runs, the two sheets meeting on one run.
    WarningSchedule,
    /// Hold the heading before typing, and the subtitle while typing begins.
    WarningHeading,
    /// Print the English text, alternating silent and audible letters.
    WarningTyping,
    /// Cycle the heading colours on qualified runs.
    WarningGlow,
    /// Start the escape once the warning is finished.
    WarningEnds,
    /// Prepare the shaft overlay as its actors arrive.
    OverlayAppears,
    /// Rumble, then hide the overlay and enable shaft rotation.
    OverlayRumbles,
    /// Follow the shaft's ordered tilt samples back and forth.
    ShaftTilts,
    /// Lock Samus and start the elevator scene when she settles near its middle.
    ElevatorReached,
    /// Project a mounted vent's drawing origin without moving its contact box.
    VentDrawFollowsShaft,
    /// Advance the ordinary wings' ten-beat clock using flight speed.
    WingsBeat,
    /// The ribs cycle through closed, partly open and wide looks.
    RibsBeat,
    /// Select the ordinary wing and tail looks and their hurt colours.
    FightParts,
    /// Place the ordinary baby and attached door around the room layers.
    FightPictureOrder,
    /// Each frame the actors run, each takes one turn, in the room's order.
    ActorsTakeTurns,
    /// A shake one actor starts is under way when a later actor takes its turn.
    ShakesInOrder,
    /// In the shaft, the overlay's burst draws before the shaft's door reads the number.
    BurstDrawsFirst,
    /// The doors and walls read the stage as the head's turn leaves it.
    StageAsLeft,
    /// Only the first touch in the room's order hurts her in a frame.
    FirstTouchWins,
    /// Her motion meets the doors that were solid as the frame began.
    SolidAsTheFrameBegan,
    /// The getaway's walls join the end of the list and first run the next frame.
    WallsJoin,
    /// Once his flyby is over, the warning takes his place at the head.
    WarningTakesHisPlace,
    /// As the next room is prepared, the old room's actors leave, first to last.
    ActorsLeave,
    /// The next room's actors join the list as room loading places them.
    ActorsArrive,
    /// A turn's colour sets reach the screen that turn; the walls' go to the fade's goal.
    ColoursTogether,
    /// A flyby turn's push, shake and colours take effect after her moves.
    FlybyEffects,
    /// His tail and wings are drawn first, his body among the room's actors, the baby and the door before or after them.
    PictureOrder,
    /// The tail's tip shows its turn, the links grow thicker toward his body, the wings show their beat.
    TailFigures,
    /// A piece of his tail, wings or the baby past the picture's top or bottom is left out whole.
    TopEdgeClip,
    /// His body is drawn part by part; far parts are left out, pieces off the top or bottom parked.
    BodyParts,
    /// His tail, wings and body share one palette, the hurt one while hurt; the baby and door keep theirs.
    PartPalettes,
    /// The door he draws stays put in the room, shakes sideways with the station and parks what it can't show.
    DoorWithHim,
    /// Each colour set his turns show goes to the palette of the pieces that wear it.
    ColoursWhere,
}

/// A catalogue entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// Its spec entry.
    pub id: BehaviourId,
    /// What the player sees.
    pub summary: &'static str,
    /// What kind of behaviour it is.
    pub kind: Kind,
    /// How it can be adjusted.
    pub switch: Switch,
    /// How the spec checks it.
    pub checked: Checked,
}

/// The number of named behaviours.
const ENTRIES: usize = 95;

/// Every entry's behaviour, as the spec gives it, one row for each entry.
const BEHAVIOURS: [Behaviour; ENTRIES] = [
    Behaviour {
        id: BehaviourId::Waiting,
        summary: "a door counts its wait off by one each run, and steps when it runs out",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SheIsNear,
        summary: "a door sees her when she was within a set distance of its position on \
                          both axes at the end of the last frame",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RoomStart,
        summary: "a door placed by a room's start is shown and solid with no figure for \
                          its first frame, then hidden and passable until it chooses, two frames \
                          later, to stand open or closed",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Polling,
        summary: "a door that is closed or open looks for her every few frames",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Opening,
        summary: "a closed door that sees her hisses and slides open over four figures, \
                          staying solid until it is open; then it is hidden and she can pass",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Closing,
        summary: "an open door that no longer sees her shows itself again and slides shut \
                          over four figures, without a sound and without looking for her until \
                          it is closed",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ShaftWall,
        summary: "once Ridley has fled, the shaft's door is an unseen wall",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Solid,
        summary: "a door blocks in the phases that show it, and as the wall; hidden doors \
                          that are open or starting let her through",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Shown,
        summary: "a door is shown in the phases it is solid in, except the wall; it is \
                          drawn with its phase's figure",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::EscapeShakes,
        summary: "during the escape, each door keeps the station shaking: whenever the \
                          screen is still, a door's run starts a small shake, and now and then a \
                          strong one",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TheDoorsColours,
        summary: "when a room with doors starts, the doors' palette takes the doors' \
                          colours, another set during the escape",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PadPlaced,
        summary: "the arrival puts the pad under her and the cover below it, and from \
                          then on she is held",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PadWaits,
        summary: "the pad holds her still for a second before it starts to lower her",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PadCarries,
        summary: "each run once its wait is over, the pad lowers her one pixel and is \
                          drawn 28 px below where she stood, until she stands on the shaft's \
                          floor; then it lets her go",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PadFlickers,
        summary: "the pad's two figures take turns, one each run",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::CoverHides,
        summary: "the cover hides the shaft's floor below the pad until she stands on \
                          the floor",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BeaconCycles,
        summary: "on a lights turn, the shaft's beacon selects a colour set by the game clock, \
                  unless a door's fade has taken a step",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PlatformTurns,
        summary: "on a lights turn, the platform selects one of two looks, alternating every two frames",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FadeStepsTaken,
        summary: "how many steps of a door's fade the screen has taken when the shaft's actors run",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RidleyRoomStart,
        summary: "the door of Ridley's room, placed as the room starts, stands open behind \
                          her a moment",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SlamShut,
        summary: "then it slams shut over four figures, quickly and silently, near her or \
                          not",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::LockedIn,
        summary: "the shut door stays locked while Ridley lives, looking every 2 frames \
                          whether he is beaten; then it is a closed door like any other, which \
                          opens as she comes near",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::DrawnWithRidley,
        summary: "while the door of Ridley's room is shut, Ridley's drawing draws it",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::GetawayWalls,
        summary: "during Ridley's getaway two walls stand at his room's sides; they look \
                          for nobody",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RidleyPlaced,
        summary: "as she enters his room he is placed at his place, in the dark, the baby \
                          in his hold; the mini-map goes blank, the music stops and the station \
                          stops shaking",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RidleyWaits,
        summary: "once the door's passage into his room is over he waits a fixed while in \
                          the dark, then wakes",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BabyHeld,
        summary: "the baby stays in his hold",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BabyFidgets,
        summary: "the baby fidgets through its figures, ten runs each",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BabyCries,
        summary: "at the end of each fidget the baby, one time in two, cries and glows",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::EyeFadesIn,
        summary: "once awake his eye lights up out of the dark, one step of its fade each run",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BodyFadesIn,
        summary: "then his body fades in from black, one colour set every few runs; with \
                          its last set he turns tangible and the fight's music starts",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ReadyToRoar,
        summary: "tangible, he holds still a moment before he roars",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Roars,
        summary: "he opens his jaws and roars, shuts them, and sits until his roar's wait \
                          runs out; then he takes off",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailAtRest,
        summary: "from the moment he starts moving until he takes off, his tail hangs \
                          still: its tip and all its segments at one place behind him",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailCurls,
        summary: "now and then, at random, the tail's curl changes; it shows only once \
                          the tail moves",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailHits,
        summary: "tangible, he hits her when her body comes within reach of his tail's \
                          tip and her protection has run out; she is pushed away from the tip",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TakesOff,
        summary: "he crouches, hops up and to the left twice, then springs into the air",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Rises,
        summary: "he rises faster and faster until he is high enough, then starts to slow",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SlowsDown,
        summary: "rising, he slows until he is high enough, then hovers",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Hovers,
        summary: "he hovers, drifting to his point; once she is nearly out of energy he gives \
                  up, and once he reaches his point, or has hovered a while, he attacks",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PulledToHisPoint,
        summary: "each run he hovers, his speed on each axis is pulled to his point: harder \
                  the farther he is, three times as hard while he moves away from it",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::Flies,
        summary: "he moves by his speed, kept within the room's bounds; meeting the left side \
                  fast, he shakes the room",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FliesOutOfReach,
        summary: "he pulls toward a spot above the room, then coasts until he stops",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::GetawayBackdrop,
        summary: "when he stops, he places both walls and selects the getaway colours",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::GetawayPass,
        summary: "he flies past, shakes the scenery and asks movement to move her aside",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::GetawayPicture,
        summary: "his picture turns and grows while the baby and wings follow the game clock",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::VentPlaced,
        summary: "placed with the room, each vent waits a random 1 to 32 runs before its first \
                  puff",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::VentInView,
        summary: "a vent runs only while it is in view, or nearly: out of view its puff stops \
                  where it is and touches nothing",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::VentWaits,
        summary: "its first run starts its wait; when the wait runs out its first puff comes",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::VentPuffs,
        summary: "a puff shows its seven figures, three runs each, then the vent rests",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::VentRests,
        summary: "between puffs the vent rests unseen, then puffs again",
        kind: Kind::Mechanic,
        switch: Switch::Parameter,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PuffReach,
        summary: "a puff reaches a box that grows out of the vent the way it faces; its last two \
                  figures, thinned away, reach nothing, nor does a vent with no puff out",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PuffTouches,
        summary: "a puff that touches her once her protection is spent hits her: she is pushed \
                  away from the vent and loses no energy; the frame has at most one hit",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailComesLoose,
        summary: "the whole tail starts swinging as he takes off",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailFollows,
        summary: "each link waits for the swing, then for its curl, before moving",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailSwings,
        summary: "links swing between limits or settle at a whip mark",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailWhips,
        summary: "he can aim the tail below her when hovering or starting an attack",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailRecovers,
        summary: "after all links settle, the base starts a new swing",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailStretches,
        summary: "a whip stretches the links, which then draw in",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailBends,
        summary: "linked offsets determine the tail's curve",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailSwishes,
        summary: "fast swings make a swish every sixteen runs",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WarningArt,
        summary: "restore the colours and load the art used by the warning and clock",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WarningSchedule,
        summary: "the warning's art arrives over successive runs: the clock's sprites first, then the lettering and the doors, the two sheets meeting on one run",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WarningHeading,
        summary: "the heading holds before the warning text begins",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WarningTyping,
        summary: "the English letters appear one at a time and alternate silent and audible strokes",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WarningGlow,
        summary: "the heading changes colour in a sixteen-look cycle",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WarningEnds,
        summary: "once the warning finishes, the escape begins on the next run",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::OverlayAppears,
        summary: "prepare the shaft overlay as its actors arrive",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::OverlayRumbles,
        summary: "the door rumbles, then the overlay disappears and the shaft can rotate",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ShaftTilts,
        summary: "the shaft follows the same tilt track back and forth",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ElevatorReached,
        summary: "Samus reaches the elevator when she settles near its middle",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::VentDrawFollowsShaft,
        summary: "the graphic's anchor follows the room's picture when a mounted vent runs",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WingsBeat,
        summary: "the ordinary wings beat in a ten-look cycle paced by flight speed",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::RibsBeat,
        summary: "Ridley's ribs cycle in the ordinary fight, including while he retreats",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FightParts,
        summary: "the wings follow his facing and the tip follows its links, both with current hurt colours",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FightPictureOrder,
        summary: "once ordinary animation begins, the room layers draw first, then the ordinary baby and attached door",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ActorsTakeTurns,
        summary: "on each frame the actors run, each takes one turn, in the room's order",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ShakesInOrder,
        summary: "a shake one actor starts is already under way when a later actor takes its turn",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BurstDrawsFirst,
        summary: "in the shaft, the overlay's burst takes its random number before the shaft's door reads one",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::StageAsLeft,
        summary: "the doors and walls read the stage and whether Ridley is beaten as the head's turn leaves them",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FirstTouchWins,
        summary: "only one actor's touch hurts her in a frame: the first in the room's order",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SolidAsTheFrameBegan,
        summary: "her motion meets the boxes of the doors that were solid as the frame began, in the room's order",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WallsJoin,
        summary: "the walls his getaway puts up join the end of the room's actors and take their first turn the next frame",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WarningTakesHisPlace,
        summary: "once his flyby has returned the room, the warning takes his place at the head",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ActorsLeave,
        summary: "as the next room is prepared, the old room's actors leave, first to last",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ActorsArrive,
        summary: "the next room's actors join the list as room loading places them",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ColoursTogether,
        summary: "the colour sets a turn shows reach the screen that turn; the walls' colours go to the fade's goal",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::FlybyEffects,
        summary: "a flyby turn's push, shake and colours take effect after her moves",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PictureOrder,
        summary: "his tail and wings are drawn first, his body among the room's actors, and the baby and the door either before them or after them",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TailFigures,
        summary: "the tail's tip shows its turn, the links grow thicker toward his body, and the wings show their beat",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::TopEdgeClip,
        summary: "a piece of his tail, his wings or the baby that reaches past the top or the bottom of the picture is left out whole",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BodyParts,
        summary: "his body is drawn part by part; a part well beyond the screen's edges is left out whole, and a piece that falls off the top or the bottom keeps its slot but doesn't show",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::PartPalettes,
        summary: "his tail, wings and body share one palette, the hurt palette while he is hurt; the baby keeps its own and the door its own",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::DoorWithHim,
        summary: "the door he draws stays where it is in the room, shakes sideways with the station, and parks the pieces it can't show",
        kind: Kind::Quirk,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ColoursWhere,
        summary: "each colour set his turns show goes to the palette of the pieces that wear it",
        kind: Kind::Output,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
];

/// The catalogue: every entry's behaviour, keyed by its id. Each row names its entry; the
/// vector test checks that every entry has its own row.
#[must_use]
pub fn catalogue() -> EnumMap<BehaviourId, Behaviour> {
    by_member(BEHAVIOURS, |behaviour| behaviour.id)
}
