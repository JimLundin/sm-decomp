mod entry;
mod lending;
mod rules;
pub mod state;

pub use crate::intro_entry::state::{Creation, IntroEntryState, IntroInput};
pub use entry::readied_from;
pub use rules::IntroEntryRules;

impl IntroEntryState {
    #[must_use]
    pub fn receive(&mut self, rules: &IntroEntryRules, input: IntroInput) -> Option<Creation> {
        match input {
            IntroInput::File(file) => {
                *self = readied_from(file);
                None
            }
            IntroInput::Change(change) => {
                let creation = self.create_for(change);
                self.lend(rules, change);
                creation
            }
        }
    }
}
