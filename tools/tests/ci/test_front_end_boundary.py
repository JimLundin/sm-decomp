from pathlib import PurePosixPath
from typing import Final

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.crate_rules import front_end_findings
from sm_tools.shell.application.repository.cargo_graph import read_graph

METADATA: Final = """{
    "packages": [
        {"id": "protected", "name": "ROOT", "manifest_path": "crates/ROOT/Cargo.toml"},
        {"id": "app", "name": "app", "manifest_path": "crates/app/Cargo.toml"},
        {"id": "desktop", "name": "desktop", "manifest_path": "crates/app/adapters/desktop/Cargo.toml"},
        {"id": "known", "name": "serde", "source": "registry+https://github.com/rust-lang/crates.io-index"},
        {"id": "unknown", "name": "presenter", "source": "registry+https://github.com/rust-lang/crates.io-index"}
    ],
    "workspace_members": ["protected", "app", "desktop"],
    "resolve": {"nodes": [
        {"id": "protected", "deps": [DIRECT]},
        {"id": "app", "deps": [{"pkg": "desktop", "dep_kinds": [{"kind": null}]}]},
        {"id": "desktop", "deps": [{"pkg": "unknown", "dep_kinds": [{"kind": null}]}]},
        {"id": "known", "deps": [TRANSITIVE]},
        {"id": "unknown", "deps": []}
    ]}
}"""

APPROVED: Final = FrozenOrderedDict[str, str]((("serde", "Serialization"),))
UNLISTED_EDGE: Final = '{"pkg": "unknown", "dep_kinds": [{"kind": null}]}'
APPROVED_EDGE: Final = '{"pkg": "known", "dep_kinds": [{"kind": "build"}]}'
ADAPTER_EDGE: Final = '{"pkg": "desktop", "dep_kinds": [{"kind": "dev"}]}'


@pytest.mark.parametrize(
    "root", FrozenList(("canonical", "data", "game", "verify"))
)
@pytest.mark.parametrize(
    ("direct", "transitive"),
    FrozenList(((UNLISTED_EDGE, ""), (APPROVED_EDGE, UNLISTED_EDGE))),
)
def test_protected_crates_reject_unapproved_registry_packages(
    root: str,
    direct: str,
    transitive: str,
) -> None:
    metadata = METADATA.replace("DIRECT", direct).replace(
        "TRANSITIVE", transitive
    )
    graph = read_graph(metadata.replace("ROOT", root))
    [finding] = front_end_findings(graph, approved=APPROVED)
    assert finding.detail == f"{root} reaches unapproved package unknown"
    assert finding.path == PurePosixPath(f"crates/{root}/Cargo.toml")


def test_app_adapters_are_outside_the_protected_dependency_tree() -> None:
    graph = read_graph(
        METADATA
        .replace("DIRECT", APPROVED_EDGE)
        .replace("TRANSITIVE", "")
        .replace("ROOT", "game")
    )
    assert not FrozenList(front_end_findings(graph, approved=APPROVED))


def test_verify_cannot_depend_on_an_app_adapter() -> None:
    graph = read_graph(
        METADATA
        .replace("DIRECT", ADAPTER_EDGE)
        .replace("TRANSITIVE", "")
        .replace("ROOT", "verify")
    )
    assert FrozenList(
        finding.detail
        for finding in front_end_findings(
            graph,
            approved=FrozenOrderedDict((("presenter", "Host renderer"),)),
        )
    ) == ("verify reaches unapproved package desktop",)


def test_an_approved_crate_name_does_not_allow_another_source() -> None:
    graph = read_graph(
        METADATA
        .replace("DIRECT", APPROVED_EDGE)
        .replace("TRANSITIVE", "")
        .replace("ROOT", "verify")
        .replace(
            "registry+https://github.com/rust-lang/crates.io-index",
            "git+https://example.org/serde",
        )
    )
    assert FrozenList(
        finding.detail
        for finding in front_end_findings(graph, approved=APPROVED)
    ) == ("verify reaches unapproved package known",)
