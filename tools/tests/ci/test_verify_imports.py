from pathlib import PurePosixPath
from typing import Final
lazy from collections.abc import Iterator

import pytest
from std.collections import FrozenList
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.verify_imports import (
    UNREADABLE,
    WHOLE_CRATE,
    Finding,
    RustImportPath,
    findings,
)
from sm_tools.shell.interfaces.ci.verify_imports import main

FILE: Final = "crates/verify/src/replay/case.rs"


def refused(text: str) -> Iterator[str]:
    return (finding.path for finding in findings(FILE, text=text))


@pytest.mark.parametrize(
    "line",
    FrozenList(
        "use import::rom::{Lorom, Rom, RomAddress};",
        "let rom = import::rom::Rom::new(bytes)?;",
        "use import::reader::{Refused, Why};",
        ".get_or_init(|| import::content(rom))",
        "use import::Places;",
        "use import::room::RoomKey;",
        "let name = import::world::room_name(id)?;",
        "let key = import::room::RoomKey::from_room_pointer(pointer);",
        "use import::dma::RomWords;",
        "let room = import::world::id(key).ok_or_else(bad)?;",
        "import::world::doorway(import::rom::RomAddress::new(0x83, pointer))",
        "import::room::Door::Nowhere | import::room::Door::HeaderInRam(_) => {}",
        "use import::samus::clips::{Clips, figure_of};",
        "use import::samus::rom_tables::records::animation::AnimationFrame;",
        "use import::intro::{ListPlaces, Places};",
        'content = "player-rom-import"',
        "let scenes = Scenes::import(&sources.rom, part)?;",
    ),
)
def test_the_content_call_and_the_listed_lookups_pass(line: str) -> None:
    assert FrozenList.of(refused(line)) == FrozenList()


@pytest.mark.parametrize(
    ("line", "import_paths"),
    FrozenList(
        (
            "let art = import::shaft::import(rom.lorom()).unwrap();",
            ("shaft::import",),
        ),
        ("use import::samus::rom_tables;", ("samus::rom_tables",)),
        ("use import::dma::{RomWords, Graphics};", ("dma::Graphics",)),
        ("use import::room::{RoomKey, import};", ("room::import",)),
        ("use import::world::{id, import};", ("world::import",)),
        ("let key = import::world::identity(room);", ("world::identity",)),
        ("use import::{Places, shaft};", ("shaft",)),
        ("use import::samus::{clips::{Clips, Imported}};", ("samus",)),
        ("use import::*;", (UNREADABLE,)),
        ("use import as cartridge;", (WHOLE_CRATE,)),
        ("use import;", (WHOLE_CRATE,)),
        (
            "import::rom::Rom::new(import::blocks::load(rom)?)",
            ("blocks::load",),
        ),
    ),
)
def test_any_other_importer_path_is_refused(
    line: str,
    import_paths: OrderedSequence[str],
) -> None:
    assert FrozenList.of(refused(line)) == FrozenList.of(import_paths)


def test_a_finding_names_its_file_line_and_path() -> None:
    text = "use import::rom::Rom;\n\nlet art = import::shaft::import(rom);\n"
    assert findings(FILE, text=text) == FrozenList(
        Finding(
            file=PurePosixPath(FILE),
            line=3,
            path=RustImportPath("shaft::import"),
        )
    )
    assert Finding(
        file=PurePosixPath(FILE), line=3, path=RustImportPath("shaft::import")
    ).text() == (
        f"{FILE}:3: import::shaft::import is not"
        " import::content or a listed address lookup"
    )


def test_the_verifier_on_this_checkout_passes(
    capsys: pytest.CaptureFixture[str],
) -> None:
    assert main() == 0
    assert capsys.readouterr().out == (
        "verify-imports: 0 importer paths outside the list\n"
    )
