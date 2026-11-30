//! A door's wait (`Waiting`): a positive word, 1 to 65,535 frames, saved as its number. A saved 0
//! doesn't load, and a door at its final frame steps at that run.

use boss_ceres_ridley::{Phase, Wait};
use serde::{Deserialize, Serialize};

/// A saved door phase, as a table holding it.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    phase: Phase,
}

/// A saved wait, as a table holding it.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SavedWait {
    wait: Wait,
}

#[test]
fn a_wait_is_from_one_to_the_most_a_positive_word_holds() {
    assert_eq!(Wait::new(0), None);
    assert_eq!(Wait::new(1), Some(Wait::ONE));
    assert_eq!(Wait::new(u16::MAX).map(Wait::frames), Some(u16::MAX));
}

#[test]
fn a_wait_saves_as_its_number() {
    let saved = SavedWait {
        wait: Wait::new(u16::MAX).expect("65,535 is a wait"),
    };
    let text = toml::to_string(&saved).expect("a wait saves");
    assert_eq!(text.trim(), "wait = 65535");
    assert_eq!(toml::from_str::<SavedWait>(&text).ok(), Some(saved));
}

#[test]
fn a_saved_zero_wait_does_not_load() {
    assert!(toml::from_str::<SavedWait>("wait = 0").is_err());
    assert!(toml::from_str::<SavedWait>("wait = 65536").is_err());
}

#[test]
fn a_door_counts_its_wait_down_and_steps_at_the_final_frame() {
    let two = Wait::new(2).expect("2 is a wait");
    assert_eq!(
        Phase::Closed { wait: two }.counted_down(),
        Some(Phase::Closed { wait: Wait::ONE })
    );
    assert_eq!(Phase::Closed { wait: Wait::ONE }.counted_down(), None);
    let saved = Saved {
        phase: Phase::Wall { wait: Wait::ONE },
    };
    let text = toml::to_string(&saved).expect("a phase saves");
    assert_eq!(toml::from_str::<Saved>(&text).ok(), Some(saved));
}
