use super::*;

const SEED: &str = "[[seed]]\nroom_index = 7\nroom = \"DF45\"\nmovie_frame = 40\n";

#[test]
fn a_seed_reads_its_room_as_hexadecimal() {
    let table = RoomSeeds::parse(SEED).unwrap();
    assert_eq!(table.seed[0].room_index, 7);
    assert_eq!(table.seed[0].room, Room(0xDF45));
    assert_eq!(table.seed[0].movie_frame, 40);
}

#[test]
fn an_unknown_field_is_refused() {
    let error = RoomSeeds::parse(&format!("{SEED}region = \"wram\"\n")).unwrap_err();
    assert!(error.contains("region"), "{error}");
}

#[test]
fn an_index_given_twice_is_refused() {
    let error = RoomSeeds::parse(&format!("{SEED}\n{SEED}")).unwrap_err();
    assert_eq!(error, "seed 7 given twice");
}

#[test]
fn every_committed_table_parses() {
    let movies = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../movies");
    let mut tables = 0;
    for entry in std::fs::read_dir(&movies).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("room-seeds-") && name.ends_with(".toml") {
            assert!(!RoomSeeds::read(&path).unwrap().seed.is_empty(), "{name}");
            tables += 1;
        }
    }
    assert_eq!(tables, 10);
}

#[test]
fn a_room_of_other_than_four_uppercase_digits_is_refused() {
    for room in ["df45", "F45", "0DF45", "DG45"] {
        assert!(
            RoomSeeds::parse(&SEED.replace("DF45", room)).is_err(),
            "{room}"
        );
    }
}
