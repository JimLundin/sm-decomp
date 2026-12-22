use super::{MovieSeeds, Path, Room, RoomSeed, RoomSeeds};

const SEED: &str = "[[seed]]\nroom_index = 7\nroom = \"ABCD\"\nmovie_frame = 40\n";
const SHARED: &str = r#"
[[seed]]
room = "ABCD"
movie_frame = 40
capture.any = { room_index = 7 }
capture.any-boundary = { room_index = 9, nmi = 0 }

[[seed]]
room = "ABCE"
movie_frame = 50
capture.any = { room_index = 2, nmi = 10 }
"#;

#[test]
fn a_seed_reads_its_room_as_hexadecimal() {
    let table = RoomSeeds::parse(SEED).unwrap();
    assert_eq!(table.seed[0].room_index, 7);
    assert_eq!(table.seed[0].room, Room(0xABCD));
    assert_eq!(table.seed[0].movie_frame, 40);
}

#[test]
fn an_unknown_field_is_refused() {
    assert!(RoomSeeds::parse(&format!("{SEED}region = \"wram\"\n")).is_err());
    assert!(MovieSeeds::parse(&SHARED.replace("nmi = 10", "region = 10")).is_err());
}

#[test]
fn an_index_given_twice_is_refused_within_a_capture() {
    assert!(RoomSeeds::parse(&format!("{SEED}\n{SEED}")).is_err());
    assert!(MovieSeeds::parse(&SHARED.replace("room_index = 2", "room_index = 7")).is_err());
    assert!(MovieSeeds::parse(&SHARED.replace("room_index = 9", "room_index = 7")).is_ok());
}

#[test]
fn capture_projections_keep_order_membership_and_optional_nmi() {
    let table = MovieSeeds::parse(SHARED).unwrap();
    assert_eq!(
        table.capture("any").unwrap(),
        [
            RoomSeed {
                room_index: 7,
                room: Room(0xABCD),
                movie_frame: 40,
                nmi: None
            },
            RoomSeed {
                room_index: 2,
                room: Room(0xABCE),
                movie_frame: 50,
                nmi: Some(10)
            }
        ]
    );
    assert_eq!(
        table.capture("any-boundary").unwrap(),
        [RoomSeed {
            room_index: 9,
            room: Room(0xABCD),
            movie_frame: 40,
            nmi: Some(0)
        }]
    );
    assert!(table.capture("any-opening").is_none());
}

#[test]
fn every_committed_movie_table_parses() {
    let movies = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../movies");
    let mut tables = 0;
    let mut captures = 0;
    for entry in std::fs::read_dir(&movies).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("room-seeds-")
            && matches!(path.extension(), Some(extension) if extension == "toml")
        {
            let table = MovieSeeds::read(&path).unwrap().into_captures();
            assert!(!table.is_empty(), "{name}");
            captures += table.len();
            tables += 1;
        }
    }
    assert_eq!(tables, 4);
    assert_eq!(captures, 10);
}

#[test]
fn a_room_of_other_than_four_uppercase_digits_is_refused() {
    for room in ["abcd", "BCD", "0ABCD", "ABCG"] {
        assert!(
            RoomSeeds::parse(&SEED.replace("ABCD", room)).is_err(),
            "{room}"
        );
    }
}
