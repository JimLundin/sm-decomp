use ::save_files::EncodedRun;
use ::save_files::SaveFormat;
use game::exact::save_files::Format;
use import::rom::RomAddress;
use types::Area;

struct MapCells {
    selected: usize,
    unselected: usize,
}

fn listed_cells(lorom: import::rom::Lorom<'_>) -> MapCells {
    let &[count] = lorom
        .read(RomAddress::new(0x81, 0x8131), 1)
        .unwrap()
        .first_chunk()
        .unwrap();
    let pointer = u16::from_le_bytes(
        lorom
            .read(RomAddress::new(0x81, 0x82d6), 2)
            .unwrap()
            .first_chunk()
            .copied()
            .unwrap(),
    );
    let list = lorom
        .read(RomAddress::new(0x81, pointer), usize::from(count))
        .unwrap();
    MapCells {
        selected: usize::from(list.first().copied().expect("a listed map byte")),
        unselected: usize::from((0..=u8::MAX).find(|index| !list.contains(index)).unwrap()),
    }
}

fn mark(cells: &mut types::save_files::ExploredCells, cell: usize, value: u8) {
    cells
        .as_mut_slice()
        .get_mut(cell..=cell)
        .expect("the listed cell is in the map")
        .copy_from_slice(&[value]);
}

#[test]
#[ignore = "requires the private player ROM"]
fn cartridge_projection_imports_nonzero_selected_cells() {
    let path = std::env::var_os("SM_ROM").unwrap();
    let rom = import::rom::Rom::new(std::fs::read(path).unwrap()).unwrap();
    let assets = crate::replay::cartridge::from_rom(&rom).unwrap();
    let format = Format(assets.save);
    let MapCells {
        selected,
        unselected,
    } = listed_cells(rom.lorom());

    let mut run = format.decode(&EncodedRun::zeroed());
    mark(&mut run.maps[Area::Crateria], selected, 0xac);
    mark(&mut run.maps[Area::Crateria], unselected, 0x56);
    mark(&mut run.maps[Area::Ceres], selected, 0xfe);
    let payload = format.encode(&run);
    let packed = payload.as_slice().get(174).copied().expect("packed maps");
    assert_eq!(packed.to_le_bytes()[0], 0xac);
    let decoded = format.decode(&payload);
    let crateria = decoded.maps[Area::Crateria].as_slice();
    assert_eq!(crateria.get(selected), Some(&0xac));
    assert_eq!(crateria.get(unselected), Some(&0));
    assert_eq!(decoded.maps[Area::Ceres].as_slice().get(selected), Some(&0));
    let nonzero_cells = decoded
        .maps
        .values()
        .flat_map(super::ExploredCells::as_slice)
        .filter(|&&cell| cell != 0)
        .count();
    assert_eq!(
        nonzero_cells, 1,
        "decoded maps should contain exactly one nonzero cell"
    );
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn boot_memory_test_writes_the_battery_the_record_holds() {
    use game::exact::save_files::BootProgress::{Clearing, ClearingFiles, Restoring, Testing};
    use game::production::save_files::{Input, advance, power_on};

    let sources = crate::replay::played::tests::sources();
    let rom = import::rom::Rom::new(std::fs::read(&sources.rom).unwrap()).unwrap();
    let format = Format(crate::replay::cartridge::from_rom(&rom).unwrap().save);
    let mut cache = crate::replay::row_cache(&sources, "any-power-on", 271).unwrap();
    let mut state = power_on(&format, &battery(&mut cache, 0));
    for (cut, input) in [
        (262, Input::Hold),
        (263, Input::InspectBoot(Clearing(2347))),
        (264, Input::InspectBoot(Testing(2463))),
        (265, Input::InspectBoot(Testing(0))),
        (266, Input::InspectBoot(Restoring(3880))),
        (267, Input::InspectBoot(Restoring(1044))),
        (268, Input::InspectBoot(ClearingFiles(151))),
        (269, Input::InspectBoot(ClearingFiles(964))),
        (270, Input::InspectBoot(ClearingFiles(1777))),
        (271, Input::Boot),
    ] {
        let output = advance(&mut state, &format, input).unwrap();
        assert_eq!(
            output.image,
            battery(&mut cache, cut),
            "save-files.battery differs at cut {cut}"
        );
    }
}

fn battery(cache: &mut crate::cache::Cache, cut: u64) -> ::save_files::BatteryImage {
    let record = crate::replay::readers::record(cache, cut).unwrap();
    ::save_files::BatteryImage::new(record.sram.into_vec()).unwrap()
}
