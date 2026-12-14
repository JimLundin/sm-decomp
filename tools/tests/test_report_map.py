import tomllib
from pathlib import Path
from typing import cast

import pytest
from sm_tools.repository.core.report import Catalog, Report, Source
from sm_tools.repository.shell import report

MAP = """format = 1

[[rule]]
id = "movement/Travel"
targets = [
    {role = "model", path = "src/travel.rs"},
    {role = "adapter", path = "src/adapter.rs"},
]

[[rule]]
id = "movement/Contact"
targets = [
    {role = "model", path = "src/contact.rs"},
    {role = "adapter", path = "src/adapter.rs"},
    {role = "navigation", path = "docs/contact.md"},
]
"""

TRAVEL = "movement/Travel"
CONTACT = "movement/Contact"
WITNESS = "scoped/travel"
HELD = "integrated/held"
EMPTY = "integrated/unavailable"


@pytest.fixture
def catalog() -> Catalog:
    return {
        "index_lock": "scenarios/locks/test.toml",
        "case": [
            {
                "declaration": {
                    "id": WITNESS,
                    "start": {"source": "cache-cut", "frame": 7},
                    "end": {"cut_inclusive": 8},
                    "rules": [CONTACT, TRAVEL],
                    "expectations": {"fields": ["position"], "outputs": ["contact"]},
                    "borrowed": [
                        {
                            "dependency": "room/geometry",
                            "provider": "pinned test input",
                            "fields": ["wall"],
                            "phase": "before movement",
                        },
                    ],
                },
                "first_compared_cut": 8,
            },
            {
                "declaration": {
                    "id": HELD,
                    "start": {"source": "native-seed"},
                    "rules": [TRAVEL],
                },
                "first_compared_cut": 0,
            },
            {
                "declaration": {
                    "id": EMPTY,
                    "start": {"source": "native-record"},
                    "rules": [],
                },
            },
        ],
        "floor": [
            {
                "id": EMPTY,
                "claim": "boundary",
                "expected": {"status": "unsupported", "dependency": "unavailable"},
            },
            {
                "id": HELD,
                "claim": "boundary",
                "expected": {"status": "unsupported", "cut": 1, "dependency": "room"},
                "counts": {"cuts": 1},
                "observation_sha256": "a" * 64,
            },
            {
                "id": WITNESS,
                "claim": "behaviour",
                "expected": {"status": "pass"},
                "counts": {"cuts": 2},
                "observation_sha256": "b" * 64,
            },
        ],
    }


@pytest.fixture
def calls(
    monkeypatch: pytest.MonkeyPatch, catalog: Catalog, tmp_path: Path
) -> list[tuple[str, str]]:
    observed: list[tuple[str, str]] = []

    def read_catalog(index: str, baseline: str) -> Catalog:
        observed.append((index, baseline))
        return catalog

    monkeypatch.setattr(report, "read_catalog", read_catalog)
    monkeypatch.chdir(tmp_path)
    for name in ("src", "docs", "replay"):
        Path(name).mkdir()
    for name in (
        "src/travel.rs",
        "src/contact.rs",
        "src/adapter.rs",
        "docs/contact.md",
    ):
        Path(name).touch()
    _ = Path("replay/code-map.toml").write_text(MAP, encoding="utf-8")
    return observed


def query(
    capsys: pytest.CaptureFixture[str], *flags: str, index: str = "replay/index.toml"
) -> Report:
    assert report.main(["map", index, *flags]) == 0
    captured = capsys.readouterr()
    assert not captured.err
    document = cast(object, tomllib.loads(captured.out))
    return cast(Report, document)


def test_inventory_preserves_declarations_floors_and_mapping_order(
    calls: list[tuple[str, str]], catalog: Catalog, capsys: pytest.CaptureFixture[str]
) -> None:
    inventory = query(capsys)
    assert calls == [("replay/index.toml", "replay/baseline.toml")]
    assert inventory["format"] == 1
    assert inventory["index_lock"] == catalog["index_lock"]
    assert [row["declaration"] for row in inventory["case"]] == [
        row["declaration"] for row in catalog["case"]
    ]
    assert [row["reviewed_requirement"] for row in inventory["case"]] == list(
        reversed(catalog["floor"])
    )
    witness, held, empty = inventory["case"]
    assert witness.get("first_compared_cut") == 8
    assert held.get("first_compared_cut") == 0
    assert "first_compared_cut" not in empty
    assert empty["declared_relevance"] == []
    assert [rule["id"] for rule in witness["declared_relevance"]] == [TRAVEL, CONTACT]
    assert witness["declared_relevance"][0]["targets"] == [
        {"role": "model", "path": "src/travel.rs"},
        {"role": "adapter", "path": "src/adapter.rs"},
    ]


@pytest.mark.usefixtures("calls")
def test_rule_path_and_repeated_case_filters_keep_held_rows_in_index_order(
    capsys: pytest.CaptureFixture[str],
) -> None:
    by_rule = query(capsys, "--rule", TRAVEL)["case"]
    assert [row["declaration"]["id"] for row in by_rule] == [WITNESS, HELD]
    assert [row["reviewed_requirement"]["expected"] for row in by_rule] == [
        {"status": "pass"},
        {"status": "unsupported", "cut": 1, "dependency": "room"},
    ]
    assert query(capsys, "--path", "src/travel.rs")["case"] == by_rule
    assert query(capsys, "--path", "docs/contact.md")["case"] == [by_rule[0]]
    assert query(capsys, "--rule", CONTACT)["case"] == [by_rule[0]]
    assert query(capsys, "--rule", CONTACT, "--path", "src/travel.rs")["case"] == [
        by_rule[0]
    ]
    assert (
        query(
            capsys,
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
        )["case"]
        == by_rule
    )


@pytest.mark.usefixtures("calls")
@pytest.mark.parametrize(
    ("source", "coordinates"),
    [
        ("cache-cut", "row-local-cache"),
        ("played-continuation", "row-local-cache"),
        ("native-opportunity", "within-video-native-opportunity"),
        ("native-record", "native-fixture"),
        ("native-seed", "native-fixture"),
        ("native-sender-offer", "native-sender-offer-cut"),
        ("constructed-sender-offer", "constructed-sender-offer-cut"),
    ],
)
def test_coordinates_follow_the_declared_start(
    catalog: Catalog,
    capsys: pytest.CaptureFixture[str],
    source: Source,
    coordinates: str,
) -> None:
    catalog["case"][0]["declaration"]["start"]["source"] = source
    (row,) = query(capsys, "--case", WITNESS)["case"]
    assert row["coordinates"] == coordinates


def test_explicit_paths_resolve_from_working_directory(
    calls: list[tuple[str, str]], capsys: pytest.CaptureFixture[str], tmp_path: Path
) -> None:
    repo = tmp_path / "other-repo"
    repo.mkdir()
    for name in ("src", "docs"):
        _ = Path(name).rename(repo / name)
    _ = Path("replay/code-map.toml").rename("custom-map.toml")

    rows = query(
        capsys,
        "--repo",
        "other-repo",
        "--mapping",
        "custom-map.toml",
        "--baseline",
        "custom-floor.toml",
        "--case",
        WITNESS,
        index="replay/custom-index.toml",
    )["case"]
    assert calls == [("replay/custom-index.toml", "custom-floor.toml")]
    assert [row["declaration"]["id"] for row in rows] == [WITNESS]


@pytest.mark.usefixtures("calls")
@pytest.mark.parametrize(
    "flags",
    [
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
    ],
)
def test_invalid_filters_emit_no_report(
    capsys: pytest.CaptureFixture[str], flags: tuple[str, ...]
) -> None:
    refused(capsys, *flags)


def refused(capsys: pytest.CaptureFixture[str], *flags: str) -> None:
    assert report.main(["map", "replay/index.toml", *flags]) != 0
    captured = capsys.readouterr()
    assert not captured.out
    assert captured.err


FIRST_RULE = MAP.split("[[rule]]")[1]


@pytest.mark.usefixtures("calls")
@pytest.mark.parametrize(
    "mapping",
    [
        pytest.param("extra = true\n" + MAP, id="unknown-field"),
        pytest.param(MAP + "\n{", id="invalid-toml"),
        pytest.param(MAP.replace("format = 1", "format = 2"), id="unsupported-format"),
        pytest.param(MAP.replace("[[rule]]" + FIRST_RULE, ""), id="missing-rule"),
        pytest.param(MAP + "[[rule]]" + FIRST_RULE, id="duplicate-rule"),
        pytest.param(MAP.replace(TRAVEL, "unknown/rule"), id="unknown-rule"),
        pytest.param(
            MAP.replace('path = "src/adapter.rs"', 'path = "src/travel.rs"', 1),
            id="conflicting-target",
        ),
        pytest.param(
            MAP.replace('role = "adapter"', 'role = "navigation"', 1), id="missing-role"
        ),
    ],
)
def test_invalid_mappings_emit_no_report(
    capsys: pytest.CaptureFixture[str], mapping: str
) -> None:
    _ = Path("replay/code-map.toml").write_text(mapping, encoding="utf-8")
    refused(capsys, "--case", WITNESS)


@pytest.mark.usefixtures("calls")
@pytest.mark.parametrize(
    "path",
    [
        "",
        "../outside.rs",
        "/absolute.rs",
        "src/missing.rs",
        "src",
        "src//travel.rs",
        "./src/travel.rs",
    ],
)
def test_invalid_target_paths_emit_no_report(
    capsys: pytest.CaptureFixture[str], path: str
) -> None:
    _ = Path("replay/code-map.toml").write_text(
        MAP.replace("src/travel.rs", path), encoding="utf-8"
    )
    refused(capsys, "--case", EMPTY)


@pytest.mark.usefixtures("calls")
def test_symlink_may_target_a_file_inside_the_repository_only(
    capsys: pytest.CaptureFixture[str], tmp_path: Path
) -> None:
    repo = tmp_path / "repo"
    repo.mkdir()
    for name in ("src", "docs"):
        _ = Path(name).rename(repo / name)
    travel = repo / "src/travel.rs"
    travel.unlink()
    travel.symlink_to("contact.rs")
    _ = query(capsys, "--repo", str(repo))
    outside = tmp_path / "outside.rs"
    outside.touch()
    travel.unlink()
    travel.symlink_to(outside)
    refused(capsys, "--repo", str(repo), "--case", EMPTY)
