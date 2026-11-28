//! The behaviour catalogue: one entry per spec entry.

use types::{Checked, Kind, Switch};

/// A spec entry's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BehaviourId {
    /// Accept either complete matching checksum pair, or clear the damaged file.
    ReadSlot,
    /// Check the cartridge and find out how many demos are available.
    BootFiles,
    /// Inspect all three slots and recover the last cursor choice.
    MenuFiles,
    /// Record the player's choice and provide the run to start or resume.
    ChooseFile,
    /// Save the active run at the two cutscene transitions.
    WriteFile,
    /// File select's load inspects the three slots in its fourth frame of work.
    MenuInspectsFiles,
    /// The frame of work in which file select reports a file chosen records the choice, then
    /// loads the file.
    ChoiceRecorded,
    /// The run keeps the settings the options menu shows, so the next save holds them.
    SettingsFollowMenu,
    /// The flight's last frame of work, which hands on to the arrival at Ceres, saves the run.
    ArrivalSaves,
    /// The saved restart point decides how the chosen file begins after the options menu.
    StartRoute,
}

/// A catalogue entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behaviour {
    /// The spec entry it carries out.
    pub id: BehaviourId,
    /// What the player sees.
    pub summary: &'static str,
    /// Its kind.
    pub kind: Kind,
    /// How it can be adjusted.
    pub switch: Switch,
    /// How the spec checks it.
    pub checked: Checked,
}

/// Every behaviour of the save files, in spec order.
pub const CATALOGUE: &[Behaviour] = &[
    Behaviour {
        id: BehaviourId::ReadSlot,
        summary: "accept either complete matching checksum pair, or clear the damaged file",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::BootFiles,
        summary: "check the cartridge and find out how many demos are available",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::MenuFiles,
        summary: "inspect all three slots and recover the last cursor choice",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ChooseFile,
        summary: "record the player's choice and provide the run to start or resume",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::WriteFile,
        summary: "save the active run at the two cutscene transitions",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::MenuInspectsFiles,
        summary: "file select's load inspects the three slots in its fourth frame of work",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ChoiceRecorded,
        summary: "the frame of work in which file select reports a file chosen records the choice, then loads the file",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::SettingsFollowMenu,
        summary: "the run keeps the settings the options menu shows, so the next save holds them",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::ArrivalSaves,
        summary: "the flight's last frame of work, which hands on to the arrival at Ceres, saves the run",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
    Behaviour {
        id: BehaviourId::StartRoute,
        summary: "the saved restart point decides how the chosen file begins after the options menu",
        kind: Kind::Mechanic,
        switch: Switch::Fixed,
        checked: Checked::ByVectors,
    },
];
