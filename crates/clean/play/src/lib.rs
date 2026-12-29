#![cfg(not(doctest))]

mod after_door;
mod brightening;
mod entry;
mod late_reach;
mod passage_hud;
mod passage_jump;
mod passage_load;
mod passage_population;
mod population;
mod room_admission;
mod room_sound;
mod room_work;
mod running_frame;
mod running_population;
mod selected_continuation;
mod shot_audio;
mod touchdown;

pub use after_door::{ActorsAfterDoor, actors_after_door};
pub use brightening::{BrighteningTurn, admitted_brightening_turns};
pub use entry::{Belonging, RoomEntry, room_map};
pub use late_reach::{LateReachReceiver, LateRoomReach, late_room_reach};
pub use passage_hud::{passage_draws, passage_minimap, passage_timer};
pub use passage_jump::{JumpHistoryVisit, passage_jump_history};
pub use passage_load::{LoadedPassageRoom, PassageLoadRefusal, passage_load_handoff};
pub use passage_population::{
    DoorExport, PassageCandidates, PassageCut, PassageOutcome, PassageRefusal,
};
pub use population::{
    ContactGeometry, FrameStartBlocking, OwnerCandidate, PlayerPresence, PopulationEncounter,
    PopulationHit, PopulationOffer, PopulationOpportunity, PopulationReceipt, PopulationTurn,
    PopulationView,
};
pub use room_admission::{PadHold, RoomLock, RoomPlayerAdmission, passage_pad};
pub use room_sound::{
    OrdinarySoundOffers, PassageRoomSound, PassageSoundAppearance, RoomSound, RoomSoundRefusal,
    RoomSoundReport, RoomSoundService,
};
pub use room_work::{
    RoomCounts, RoomPreparation, RoomSequences, RoomTurn, RoomWork, SelectedSystems,
};
pub use running_frame::{EarlyMiniMap, Player, PlayerTurn, Running, RunningFrame};
pub use running_population::{
    EncounteredPlayerTurn, RunningCandidates, RunningCut, RunningOutcome, RunningRefusal,
    ScheduledTurn,
};
pub use save_files::SavedStart;
pub use selected_continuation::{
    HudSample, OrdinaryDoors, OrdinaryRoom, OrdinarySamples, PassageRoom, PassageSamples,
    ScrollPlayerUnsupported, admit_scroll_player, ordinary_doors, ordinary_samples,
    passage_samples,
};
pub use shot_audio::{ShotOwner, ShotWork, ShotWorkReport};
pub use touchdown::{TouchdownPublication, TouchdownReceivers};
