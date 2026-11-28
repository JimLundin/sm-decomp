#![cfg(not(doctest))]
//! The world-shaft-entry model, built from its behaviour spec.
//!
//! Room loading prepares the Ceres shaft as Samus comes in during the escape: the flat view
//! the shaft will later tilt from (`view`), and the solid cells that close the door behind her
//! (`door`). It also turns the view back when she leaves. The caller holds the state, a
//! `RoomView`, a `DoorPlacement` and the room grid, and carries out the changes returned.
//!
//! Order that matters: the passage selects and builds the destination room before it runs a
//! doorway's or a version's setup, and when a setup and the first block-script turn fall on one
//! turn, the setup comes first.

pub mod catalogue;
pub mod door;
pub mod view;
