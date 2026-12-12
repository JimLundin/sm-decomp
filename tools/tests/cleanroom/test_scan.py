from pathlib import Path
from typing import Final

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.cleanroom.core.lexicon import (
    Lexicon,
    Route,
    parse_lexicon,
    salted_hash,
)
from sm_tools.cleanroom.core.scan import Class, added, scan
from sm_tools.cleanroom.shell.cleanroom import run
from sm_tools.cleanroom.shell.rules import (
    LEXICON,
    UnreadableError,
    load_lexicon,
    scan_path,
    scan_text,
)

REPO: Final = Path(__file__).resolve().parent.parent.parent.parent
PLAIN_ROUTES: Final = (
    "patrickjohnston",
    "bank log",
    "c4a/logs",
    ".decode.md",
    "decode notes",
    "09486a2fd",
    "sm/src",
    "ram_map",
    "collab/reviews",
    "verify/src",
    "rom/sm.smc",
)


@pytest.fixture(scope="module")
def lexicon() -> Lexicon:
    return load_lexicon(REPO / LEXICON)


def known(address: str) -> Lexicon:
    return Lexicon(
        "", FrozenOrderedSet((salted_hash("", f"w:{address}"),)), FrozenList()
    )


def classes(lex: Lexicon, src: str) -> FrozenList[Class]:
    return FrozenList(finding.kind for finding in scan(lex, "x.md", src))


def test_the_clean_fixtures_pass(lexicon: Lexicon) -> None:
    found = FrozenList(
        scan_path(lexicon, REPO / "tools/cleanroom/scan_fixtures")
    )
    assert not found


def test_address_forms_are_caught(lexicon: Lexicon) -> None:
    found = classes(
        lexicon, "Source::bank(0x12, 0x3456), $12:3456, $3456, bank $12"
    )
    assert found.count(Class.ADDRESS_FORM) == 5


def test_routes_are_caught(lexicon: Lexicon) -> None:
    assert classes(lexicon, "read the bank logs") == (Class.ROUTE,)


def test_every_route_is_found_by_the_lexicons_hash(lexicon: Lexicon) -> None:
    assert FrozenList(
        Route(len(plain.encode()), salted_hash(lexicon.salt, plain))
        for plain in PLAIN_ROUTES
    ) == FrozenList(lexicon.routes)
    found = FrozenList(
        FrozenList(
            (f.kind, f.detail)
            for f in scan(
                lexicon, "x.md", f"Ünïcode first: see {plain.upper()}."
            )
        )
        for plain in PLAIN_ROUTES
    )
    assert found == FrozenList(
        ((Class.ROUTE, plain),) for plain in PLAIN_ROUTES
    )


def test_only_a_hit_the_start_did_not_hold_is_added() -> None:
    lex = known("AB12")
    start = "fn a() {}\n0xAB12\n"
    assert not added(lex, "x.rs", start, "fn b() {}\n\n0xAB12\n")
    grown = added(lex, "x.rs", start, "0xAB12\n0xAB12\n")
    assert FrozenList(finding.kind for finding in grown) == (
        Class.ADDRESS_KNOWN,
    )
    assert len(added(lex, "x.rs", None, "0xAB12\n")) == 1


def test_a_known_address_is_found_in_each_spelling_and_an_unknown_one_is_not() -> (
    None
):
    lex = known("AB12")
    hits = FrozenOrderedDict(
        (src, FrozenList((f.line, f.kind) for f in scan(lex, "x.rs", src)))
        for src in (
            "0xAB12",
            "0xab12",
            "AB12",
            "7EAB12",
            "0xAB13",
            "ab12_x",
            "x.AB12",
            "AB120",
        )
    )
    assert hits == FrozenOrderedDict({
        "0xAB12": ((1, Class.ADDRESS_KNOWN),),
        "0xab12": ((1, Class.ADDRESS_KNOWN),),
        "AB12": ((1, Class.ADDRESS_KNOWN),),
        "7EAB12": ((1, Class.ADDRESS_KNOWN),),
        "0xAB13": (),
        "ab12_x": (),
        "x.AB12": (),
        "AB120": (),
    })


def test_a_lexicon_with_a_bad_hash_is_unreadable() -> None:
    assert parse_lexicon("s\n", "zz\n", "") == "bad hash zz"
    assert parse_lexicon("s\n", "", "x 0a\n") == "bad route x 0a"


def test_acquisition_errors_cannot_certify_clean_inputs(
    lexicon: Lexicon, tmp_path: Path
) -> None:
    with pytest.raises(UnreadableError):
        _ = FrozenList(
            scan_path(lexicon, tmp_path / "missing-scanner-input.rs")
        )


def test_binary_exclusion_is_only_for_discovered_non_source_members(
    tmp_path: Path,
) -> None:
    for name in ("asset.bin", "input.rs", "input.Md", "input.ToMl"):
        _ = (tmp_path / name).write_bytes(b"\xff")
    assert scan_text(tmp_path / "asset.bin", explicit=False) is None
    refused = FrozenList(
        name
        for name, explicit in (
            ("asset.bin", True),
            ("input.rs", False),
            ("input.Md", False),
            ("input.ToMl", False),
        )
        if not raises(tmp_path / name, explicit=explicit)
    )
    assert not refused


def raises(path: Path, *, explicit: bool) -> bool:
    try:
        _ = scan_text(path, explicit=explicit)
    except UnreadableError:
        return True
    return False


def test_the_command_takes_a_lexicon_and_needs_operands(tmp_path: Path) -> None:
    clean = tmp_path / "note.md"
    _ = clean.write_text("read the bank logs\n", encoding="utf-8")
    report, failed = run(
        FrozenList(("scan", "--lexicon", str(REPO / LEXICON), str(clean)))
    )
    assert failed
    assert report == (
        f"{clean}:1: route: bank log\ncounts: address-form 0, address-known 0, route 1\n"
    )
    for args in (
        ("scan",),
        ("scan", "--lexicon"),
        ("scan", "x.md", "--lexicon"),
        ("scan", "--allow", "x"),
    ):
        with pytest.raises(ValueError, match="usage"):
            _ = run(args)
