use std::path::Path;

#[test]
fn committed_replay_inputs_produce_the_progress_report() {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    assert!(super::progress::page(root).is_ok());
}
