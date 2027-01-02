from pathlib import Path
from sys import executable
from typing import Annotated, Final, NotRequired, TypedDict, final

import pytest
from checks.runtime.process import run
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.schema import Range
lazy from checks.runtime.process import ProcessResult
lazy from std.collections import OrderedSequence

from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.repository_data import decoded
from sm_tools.shell.interfaces.repository.report import CatalogRow
lazy from sm_tools.core.repository.report import Source
lazy from sm_tools.shell.interfaces.repository.report import (
    CaseRow,
    FloorRow,
    RuleRow,
)


class CaseViewRow(TypedDict, closed=True):
    coordinates: str
    first_compared_cut: NotRequired[int]
    declaration: CaseRow
    reviewed_requirement: FloorRow
    declared_relevance: FrozenList[RuleRow]


class ReportRow(TypedDict, closed=True):
    format: Annotated[int, Range(least=1, most=1)]
    purpose: str
    index_lock: str
    case: FrozenList[CaseViewRow]


FIRST_RULE: Final = """
id = "movement/Travel"
targets = [
    {role = "model", path = "src/travel.rs"},
    {role = "adapter", path = "src/adapter.rs"},
]

"""
MAP: Final = f"""format = 1

[[rule]]{FIRST_RULE}[[rule]]
id = "movement/Contact"
targets = [
    {{role = "model", path = "src/contact.rs"}},
    {{role = "adapter", path = "src/adapter.rs"}},
    {{role = "navigation", path = "docs/contact.md"}},
]
"""

TRAVEL: Final = "movement/Travel"
CONTACT: Final = "movement/Contact"
WITNESS: Final = "scoped/travel"
HELD: Final = "integrated/held"
EMPTY: Final = "integrated/unavailable"


CATALOG: Final = Path(__file__).with_name("fixtures") / "report-catalog.toml"
REPORT: Final = "from sm_tools.shell.interfaces.repository.report import main; raise SystemExit(main())"
REPLAY: Final = rf"""#!{executable}
from pathlib import Path
from sys import argv, stdout

_, operation, index, baseline = argv
assert operation == "catalog"
with Path("calls.log").open("a") as log:
    _ = log.write(f"{{index}} {{baseline}}\n")
_ = stdout.buffer.write(Path("catalog.toml").read_bytes())
"""


@final
@record
class Inventory:
    root: Path
    binary: Path

    def call(
        self,
        *flags: str,
        index: str = "replay/index.toml",
    ) -> ProcessResult:
        return run(
            executable,
            "-c",
            REPORT,
            "map",
            index,
            *flags,
            cwd=str(self.root),
            env=FrozenOrderedDict.of({
                "SM_REPLAY_BIN": str(self.binary),
                "PYTHONPATH": str(ROOT / "tools/src"),
            }),
        )

    def query(self, *flags: str, index: str = "replay/index.toml") -> ReportRow:
        result = self.call(*flags, index=index)
        assert result.returncode == 0, result.stderr
        assert not result.stderr
        return decoded(
            "map report", data=result.stdout.encode(), schema=ReportRow
        )

    def refused(self, *flags: str) -> None:
        result = self.call(*flags)
        assert result.returncode != 0
        assert not result.stdout
        assert result.stderr

    def calls(self) -> str:
        return (self.root / "calls.log").read_text(encoding="utf-8")


@pytest.fixture
def catalog() -> CatalogRow:
    return decoded(
        "catalog fixture", data=CATALOG.read_bytes(), schema=CatalogRow
    )


@pytest.fixture
def inventory(tmp_path: Path) -> Inventory:
    for name in ("src", "docs", "replay"):
        (tmp_path / name).mkdir()
    targets = (
        "src/travel.rs",
        "src/contact.rs",
        "src/adapter.rs",
        "docs/contact.md",
    )
    for target in targets:
        (tmp_path / target).touch()
    _ = (tmp_path / "replay/code-map.toml").write_text(MAP, encoding="utf-8")
    _ = (tmp_path / "catalog.toml").write_bytes(CATALOG.read_bytes())
    binary = tmp_path / "replay-fixture"
    _ = binary.write_text(REPLAY, encoding="utf-8")
    binary.chmod(0o755)
    return Inventory(root=tmp_path, binary=binary)


def case_ids(rows: OrderedSequence[CaseViewRow]) -> OrderedSequence[str]:
    declarations = (row.get("declaration") for row in rows)
    return FrozenList.of(declaration.get("id") for declaration in declarations)


def test_inventory_preserves_declarations_floors_and_mapping_order(
    catalog: CatalogRow,
    inventory: Inventory,
) -> None:
    found = inventory.query()
    assert inventory.calls() == "replay/index.toml replay/baseline.toml\n"
    assert found.get("format") == 1
    assert found.get("index_lock") == catalog.get("index_lock")
    assert FrozenList.of(
        row.get("declaration") for row in found.get("case")
    ) == FrozenList.of(row.get("declaration") for row in catalog.get("case"))
    floor = catalog.get("floor")
    assert FrozenList.of(
        row.get("reviewed_requirement") for row in found.get("case")
    ) == FrozenList.of(reversed(floor))
    witness, held, empty = found.get("case")
    assert witness.get("first_compared_cut") == 8
    assert held.get("first_compared_cut") == 0
    assert "first_compared_cut" not in empty
    assert not empty.get("declared_relevance")
    assert FrozenList.of(
        rule.get("id") for rule in witness.get("declared_relevance")
    ) == (TRAVEL, CONTACT)
    travel, _ = witness.get("declared_relevance")
    assert FrozenList.of(
        (target.get("role"), target.get("path"))
        for target in travel.get("targets")
    ) == (
        ("model", "src/travel.rs"),
        ("adapter", "src/adapter.rs"),
    )


def test_rule_path_and_repeated_case_filters_keep_held_rows_in_index_order(
    inventory: Inventory,
) -> None:
    by_rule = inventory.query("--rule", TRAVEL).get("case")
    witness, _ = by_rule
    assert case_ids(by_rule) == (WITNESS, HELD)
    floors = (row.get("reviewed_requirement") for row in by_rule)
    passed, unsupported = (floor.get("expected") for floor in floors)
    match (passed, unsupported):
        case (
            {"status": "pass"},
            {"status": "unsupported", "cut": 1, "dependency": "room"},
        ):
            pass
        case other:
            pytest.fail(str(other))
    assert inventory.query("--path", "src/travel.rs").get("case") == by_rule
    assert FrozenList.of(
        inventory.query("--path", "docs/contact.md").get("case")
    ) == (witness,)
    assert FrozenList.of(inventory.query("--rule", CONTACT).get("case")) == (
        witness,
    )
    assert FrozenList.of(
        inventory.query("--rule", CONTACT, "--path", "src/travel.rs").get(
            "case"
        )
    ) == (witness,)
    assert (
        inventory.query(
            "--case",
            HELD,
            "--case",
            EMPTY,
            "--case",
            WITNESS,
            "--rule",
            TRAVEL,
            "--path",
            "src/travel.rs",
        ).get("case")
        == by_rule
    )


@pytest.mark.parametrize(
    ("source", "coordinates"),
    FrozenList(
        ("cache-cut", "row-local-cache"),
        ("played-continuation", "row-local-cache"),
        ("native-opportunity", "within-video-native-opportunity"),
        ("native-record", "native-fixture"),
        ("native-seed", "native-fixture"),
        ("native-sender-offer", "native-sender-offer-cut"),
        ("constructed-sender-offer", "constructed-sender-offer-cut"),
    ),
)
def test_coordinates_follow_the_declared_start(
    inventory: Inventory,
    source: Source,
    coordinates: str,
) -> None:
    raw = CATALOG.read_text(encoding="utf-8").replace(
        '"cache-cut"', f'"{source}"'
    )
    _ = (inventory.root / "catalog.toml").write_text(raw, encoding="utf-8")
    [row] = inventory.query("--case", WITNESS).get("case")
    assert row.get("coordinates") == coordinates


def test_explicit_paths_resolve_from_working_directory(
    inventory: Inventory,
    tmp_path: Path,
) -> None:
    repo = tmp_path / "other-repo"
    repo.mkdir()
    for name in ("src", "docs"):
        _ = (tmp_path / name).rename(repo / name)
    _ = (tmp_path / "replay/code-map.toml").rename(tmp_path / "custom-map.toml")

    rows = inventory.query(
        "--repo",
        "other-repo",
        "--mapping",
        "custom-map.toml",
        "--baseline",
        "custom-floor.toml",
        "--case",
        WITNESS,
        index="replay/custom-index.toml",
    ).get("case")
    assert inventory.calls() == "replay/custom-index.toml custom-floor.toml\n"
    assert case_ids(rows) == (WITNESS,)


@pytest.mark.parametrize(
    "flags",
    FrozenList(
        ("--case", WITNESS, "--case", WITNESS),
        ("--case", "unknown/case"),
        ("--case", HELD, "--rule", CONTACT),
        ("--case", HELD, "--path", "src/contact.rs"),
        ("--rule", "unknown/rule"),
        ("--path", "src/unmapped.rs"),
        ("--rule",),
        ("--rule", TRAVEL, "--rule", CONTACT),
        ("--path", "src/travel.rs", "--path", "src/contact.rs"),
        ("--repo", ".", "--repo", "."),
        ("--mapping", "custom.toml", "--mapping", "custom.toml"),
        ("--baseline", "custom.toml", "--baseline", "custom.toml"),
    ),
)
def test_invalid_filters_emit_no_report(
    inventory: Inventory,
    flags: OrderedSequence[str],
) -> None:
    inventory.refused(*flags)


@pytest.mark.parametrize(
    "mapping",
    FrozenList(
        pytest.param("extra = true\n" + MAP, id="unknown-field"),
        pytest.param(MAP + "\n{", id="invalid-toml"),
        pytest.param(
            MAP.replace("format = 1", "format = 2"), id="unsupported-format"
        ),
        pytest.param(
            MAP.replace("[[rule]]" + FIRST_RULE, ""), id="missing-rule"
        ),
        pytest.param(MAP + "[[rule]]" + FIRST_RULE, id="duplicate-rule"),
        pytest.param(MAP.replace(TRAVEL, "unknown/rule"), id="unknown-rule"),
        pytest.param(
            MAP.replace('path = "src/adapter.rs"', 'path = "src/travel.rs"', 1),
            id="conflicting-target",
        ),
        pytest.param(
            MAP.replace('role = "adapter"', 'role = "navigation"', 1),
            id="missing-role",
        ),
    ),
)
def test_invalid_mappings_emit_no_report(
    inventory: Inventory,
    mapping: str,
) -> None:
    _ = (inventory.root / "replay/code-map.toml").write_text(
        mapping, encoding="utf-8"
    )
    inventory.refused("--case", WITNESS)


@pytest.mark.parametrize(
    "path_text",
    FrozenList(
        "",
        "../outside.rs",
        "/absolute.rs",
        "src/missing.rs",
        "src",
        "src//travel.rs",
        "./src/travel.rs",
    ),
)
def test_invalid_target_paths_emit_no_report(
    inventory: Inventory,
    path_text: str,
) -> None:
    _ = (inventory.root / "replay/code-map.toml").write_text(
        MAP.replace("src/travel.rs", path_text), encoding="utf-8"
    )
    inventory.refused("--case", EMPTY)


def test_symlink_may_target_a_file_inside_the_repository_only(
    inventory: Inventory,
    tmp_path: Path,
) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    for name in ("src", "docs"):
        _ = (tmp_path / name).rename(repo / name)
    travel = repo / "src/travel.rs"
    travel.unlink()
    travel.symlink_to("contact.rs")
    _ = inventory.query("--repo", str(repo))
    outside = tmp_path / "outside.rs"
    outside.touch()
    travel.unlink()
    travel.symlink_to(outside)
    inventory.refused("--repo", str(repo), "--case", EMPTY)
