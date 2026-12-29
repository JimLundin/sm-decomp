use super::{AddressError, Lorom, Rom, RomAddress, RomError};
use sha2::{Digest, Sha256};

#[test]
fn the_wrong_size_is_rejected_before_hashing() {
    assert_eq!(Rom::new(vec![0; 0x200]), Err(RomError::Size(0x200)));
}

#[test]
fn the_right_size_with_other_bytes_is_rejected_by_hash() {
    let image: Vec<u8> = core::iter::repeat_n(0, Rom::SIZE).collect();
    let hash: [u8; 32] = Sha256::digest(&image).into();
    assert_eq!(Rom::new(image), Err(RomError::Hash(hash)));
}

#[test]
fn lorom_banks_follow_one_another_in_the_file() {
    let image: Vec<u8> = (0..=u8::MAX)
        .flat_map(|high| std::iter::repeat_n(high, 0x100))
        .collect();
    let view = Lorom::new(&image);
    assert_eq!(view.file_offset(RomAddress::new(0x80, 0x8000)), Ok(0));
    assert_eq!(view.file_offset(RomAddress::new(0x81, 0x8123)), Ok(0x8123));
    assert_eq!(view.file_offset(RomAddress::new(0x01, 0x8123)), Ok(0x8123));
    assert_eq!(
        view.file_offset(RomAddress::new(0x80, 0x7fff)),
        Err(AddressError::NotRom(RomAddress::new(0x80, 0x7fff)))
    );
    assert_eq!(
        view.file_offset(RomAddress::new(0x82, 0x8000)),
        Err(AddressError::PastEnd(RomAddress::new(0x82, 0x8000)))
    );
    assert_eq!(
        view.read(RomAddress::new(0x80, 0xffff), 2),
        Ok([0x7f, 0x80].as_slice())
    );
}

#[test]
fn long_pointers_round_trip() {
    let address = crate::rom::address_from_long([0xd5, 0xde, 0xc5]);
    assert_eq!(address, RomAddress::new(0xc5, 0xded5));
    assert_eq!(address.long(), 0x00c5_ded5);
    assert_eq!(address.advance(2), Some(RomAddress::new(0xc5, 0xded7)));
    assert_eq!(RomAddress::new(0x8f, 0xffff).advance(1), None);
}
