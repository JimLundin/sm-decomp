use super::*;
use ::save_files::SaveFormat;
use import::rom::RomAddress;
use types::Area;
use types::save_files::EncodedRun;

#[test]
#[ignore = "requires the private player ROM"]
fn cartridge_projection_imports_nonzero_selected_cells() {
    let path = std::env::var_os("SM_ROM").unwrap();
    let rom = import::rom::Rom::new(std::fs::read(path).unwrap()).unwrap();
    let assets = crate::replay::cartridge::from_rom(&rom).unwrap();
    let format = Format(assets.save.clone());
    let rom = rom.lorom();
    let [count] = *rom
        .read(RomAddress::new(0x81, 0x8131), 1)
        .unwrap()
        .first_chunk()
        .unwrap();
    let pointer = u16::from_le_bytes(
        *rom.read(RomAddress::new(0x81, 0x82d6), 2)
            .unwrap()
            .first_chunk()
            .unwrap(),
    );
    let list = rom
        .read(RomAddress::new(0x81, pointer), usize::from(count))
        .unwrap();
    let selected = usize::from(list[0]);
    let unselected = usize::from((0..=u8::MAX).find(|index| !list.contains(index)).unwrap());

    let mut run = format.decode(&EncodedRun::zeroed());
    run.maps[Area::Crateria].as_mut_slice()[selected] = 0xac;
    run.maps[Area::Crateria].as_mut_slice()[unselected] = 0x56;
    run.maps[Area::Ceres].as_mut_slice()[selected] = 0xfe;
    let payload = format.encode(&run);
    assert_eq!(payload.as_slice()[174].to_le_bytes()[0], 0xac);
    let decoded = format.decode(&payload);
    assert_eq!(decoded.maps[Area::Crateria].as_slice()[selected], 0xac);
    assert_eq!(decoded.maps[Area::Crateria].as_slice()[unselected], 0);
    assert_eq!(decoded.maps[Area::Ceres].as_slice()[selected], 0);
}
