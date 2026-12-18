mod entry;
mod lending;
mod rules;
pub mod state;

pub use crate::intro_entry::state::{Creation, IntroEntryState, IntroInput};
pub use entry::readied_from;
pub use rules::IntroEntryRules;

#[must_use]
pub fn receive(
    state: &mut IntroEntryState,
    rules: &IntroEntryRules,
    input: IntroInput,
) -> Option<Creation> {
    match input {
        IntroInput::File(file) => {
            *state = readied_from(file);
            None
        }
        IntroInput::Change(change) => {
            let creation = entry::create_for(state, change);
            lending::apply(state, rules, change);
            creation
        }
    }
}
