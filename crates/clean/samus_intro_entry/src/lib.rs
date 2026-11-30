#![cfg(not(doctest))]

mod entry;
mod lending;
mod rules;

pub use rules::Rules;
pub use types::intro_entry::{Creation, IntroEntryState, IntroInput};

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
