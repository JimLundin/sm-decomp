#![cfg(not(doctest))]
//! The samus-intro-entry model, built from its behaviour spec: Samus readied from the file the
//! intro begins with, created by the intro's lend, and given back her controls by its return.
//!
//! The State is [`IntroEntryState`]. A frame hands in what reached the domain through
//! [`receive`]: the file, or an equipment change. A frame or cut with neither input calls
//! nothing: her State stays as it stands and no creation is reported (`SamusEntersTheIntro`).
//! The lend that creates her reports her [`Creation`], from which her motion, appearance,
//! health and weapons each make their own State.

pub mod catalogue;
mod entry;
mod lending;
mod rules;

pub use rules::Rules;
pub use types::intro_entry::{Creation, IntroEntryState, IntroInput};

/// One input reaching the domain. When both arrive in a frame, the file comes first: it
/// arrives before Samus exists.
///
/// Spec: `SamusEntersTheIntro`, `IntroLendsHerEquipment`. The file readies her supplies,
/// controls and settings. A lend first creates her if she doesn't exist yet, then applies its
/// amounts and the default map; a return puts the player's map back. Returns her creation on
/// the frame the lend creates her, and nothing on any other. Each input is handed in once: a
/// frame resumed after a cut inside it calls nothing more, and completes with her owners'
/// States made from the creation already reported.
#[must_use]
pub fn receive(state: &mut IntroEntryState, rules: &Rules, input: IntroInput) -> Option<Creation> {
    match input {
        IntroInput::File(file) => {
            *state = entry::readied_from(file);
            None
        }
        IntroInput::Change(change) => {
            let creation = entry::create_for(state, change);
            lending::apply(state, rules, change);
            creation
        }
    }
}
