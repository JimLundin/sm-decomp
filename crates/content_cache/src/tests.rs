use super::{BASE_LIMIT, Fault, PACK_LIMIT, read_base, read_bounded, read_look};

#[test]
fn each_file_accepts_its_limit_and_refuses_one_more_byte() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let path = file.path();
    file.as_file().set_len(PACK_LIMIT).unwrap();
    assert_eq!(read_look(path).unwrap().len(), 64 * 1024);
    file.as_file().set_len(PACK_LIMIT + 1).unwrap();
    assert_eq!(read_look(path), Err(Fault::TooLarge));
    file.as_file().set_len(BASE_LIMIT).unwrap();
    assert_eq!(read_base(path).unwrap().as_slice().len(), 4 * 1024 * 1024);
    file.as_file().set_len(BASE_LIMIT + 1).unwrap();
    assert_eq!(read_base(path), Err(Fault::TooLarge));
}

#[test]
fn a_file_that_grew_after_the_length_check_is_still_bounded() {
    let file = tempfile::NamedTempFile::new().unwrap();
    file.as_file().set_len(3).unwrap();
    assert_eq!(
        read_bounded(file.reopen().unwrap(), 2, 2),
        Err(Fault::TooLarge)
    );
}

#[test]
fn missing_input_retains_the_io_error() {
    let directory = tempfile::tempdir().unwrap();
    assert_eq!(
        read_base(&directory.path().join("missing")),
        Err(Fault::Read(std::io::ErrorKind::NotFound))
    );
}

#[test]
fn a_directory_cannot_supply_content() {
    let directory = tempfile::tempdir().unwrap();
    let expected = match std::fs::File::open(directory.path()) {
        Ok(_) => Fault::NotRegular,
        Err(error) => Fault::Read(error.kind()),
    };
    assert_eq!(read_look(directory.path()), Err(expected));
}
