from typing import Final
lazy from collections.abc import Iterator

import pytest
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSet,
)

from sm_tools.core.ci.mechanisms import findings, listed
from sm_tools.core.repository.behaviours import is_spec
from sm_tools.core.repository.rust import top_level_modules

LIB: Final = (
    "pub mod light;\nmod random;\npub use random::Number;\npub mod title {\n"
    "    pub mod inner {}\n}\n#[cfg(test)]\nmod tests;\n"
)
LIST: Final = """# The shared mechanisms

## Shared mechanisms

| Mechanism | Holds |
| --- | --- |
| `render::light` | the screen's light |
| `types::random` (root) | a number |

## Domain modules

| Module | Domain |
| --- | --- |
| `types::title` | the title |

## Elsewhere

| `types::ignored` | |
"""
AREA_LIST: Final = """
## Area crate modules

| Module | Holds |
| --- | --- |
| `actors::population` | the station's actors |
| `types::random` | a number |
"""
TYPES_LIB: Final = "mod random;\npub mod title {}\n"
SPEC_PATH: Final = "docs/behaviours/screens/screens-flight.md"
POPULATION: Final = "pub mod population;\n"


def qualified(crate: str, lib: str) -> Iterator[str]:
    return (
        f"{crate}::{name}" for name in top_level_modules(lib) if name != "tests"
    )


def both(types: str, actors: str = "") -> FrozenOrderedSet[str]:
    return FrozenOrderedSet((
        *qualified("types", types),
        "render::light",
        *qualified("actors", actors),
    ))


def check(
    declared: OrderedSet[str],
    text: str = LIST,
    spec: str | None = None,
) -> FrozenList[str]:
    specs: FrozenOrderedDict[str, str] = (
        FrozenOrderedDict.of({SPEC_PATH: spec})
        if spec is not None
        else FrozenOrderedDict()
    )
    return findings(
        FrozenOrderedSet(declared), text=text, at_base=LIST, specs=specs
    )


def test_the_types_root_declares_its_top_level_modules_without_tests() -> None:
    assert FrozenList(qualified("types", LIB)) == (
        "types::light",
        "types::random",
        "types::title",
    )


def test_the_list_names_each_section_s_modules_by_their_first_cell() -> None:
    rows = listed(LIST)
    assert FrozenList(rows.shared) == ("render::light", "types::random")
    assert FrozenList(rows.domain) == ("types::title",)
    assert not rows.area


def test_an_area_crate_s_own_module_is_listed_under_its_section() -> None:
    area_list = LIST + AREA_LIST
    assert FrozenList(listed(area_list).area) == ("actors::population",)
    declared = both(TYPES_LIB, POPULATION)
    assert check(declared, area_list) == FrozenList()
    (found,) = check(declared)
    assert "`actors::population`" in found


def test_an_area_crate_s_own_module_is_no_shared_mechanism() -> None:
    spec = "# Flight\n\nMechanisms: actors::population\n"
    (found,) = check(both(TYPES_LIB, POPULATION), LIST + AREA_LIST, spec)
    assert "must name a shared mechanism" in found


def test_a_list_that_matches_the_types_passes() -> None:
    assert check(both(TYPES_LIB)) == FrozenList()


def test_a_new_module_of_types_needs_its_row() -> None:
    (found,) = check(both(f"{TYPES_LIB}pub mod fade;\n"))
    assert "`types::fade`" in found


def test_a_row_for_a_gone_module_fails() -> None:
    (found,) = check(both("mod random;\n"))
    assert "doesn't declare" in found


def test_the_domain_modules_only_shrink() -> None:
    declared = both(f"{TYPES_LIB}pub mod fade;\n")
    grown = LIST.replace(
        "| `types::title` | the title |",
        "| `types::title` | the title |\n| `types::fade` | a fade |",
    )
    (found,) = check(declared, grown)
    assert "only shrink" in found
    shared = grown.replace("| `types::fade` | a fade |", "").replace(
        "| `types::random` (root) | a number |",
        "| `types::random` (root) | a number |\n| `types::fade` | a fade |",
    )
    assert check(declared, shared) == FrozenList()


def test_the_spec_names_listed_shared_mechanisms_or_none() -> None:
    header = (
        "# Flight\n\n## Header\n\nMechanisms: `render::light`, types::random\n"
    )
    assert check(both(TYPES_LIB), spec=header) == FrozenList()
    assert (
        check(both(TYPES_LIB), spec="# Flight\n\nMechanisms: none\n")
        == FrozenList()
    )


def test_a_long_list_checks_every_name_on_wrapped_lines() -> None:
    header = "# Flight\n\nMechanisms: render::light,\n  types::random\n"
    assert check(both(TYPES_LIB), spec=header) == FrozenList()
    unknown = header.replace("types::random", "types::missing")
    (found,) = check(both(TYPES_LIB), spec=unknown)
    assert "types::missing" in found


def test_a_missing_header_line_fails_even_if_the_body_names_one() -> None:
    header = "# Flight\n\n## Header\n\n````text\n```\nMechanisms: render::light\n````\n"
    body = "## Flight\n\nMechanisms: render::light\n"
    (found,) = check(both(TYPES_LIB), spec=header + body)
    assert "add a `Mechanisms:` line" in found


def test_a_second_line_fails() -> None:
    spec = "# Flight\n\nMechanisms: none\nMechanisms: render::light\n"
    (found,) = check(both(TYPES_LIB), spec=spec)
    assert "use one" in found


@pytest.mark.parametrize(
    "name",
    FrozenList((
        "types::missing",
        "types::title",
        "types::light",
        "none, render::light",
        "",
    )),
)
def test_only_shared_mechanism_names_are_accepted(name: str) -> None:
    spec = f"# Flight\n\n## Header\n\nMechanisms: {name}\n"
    sources = both(TYPES_LIB)
    assert len(check(sources, spec=spec)) == 1


def test_only_domain_pages_are_specs() -> None:
    assert is_spec(SPEC_PATH)
    for path in (
        "docs/behaviours/flight.md",
        "docs/behaviours/README.md",
        "docs/behaviours/screens/README.md",
        "docs/behaviours/screens/.md",
        "docs/behaviours/screens/flight.gaps.md",
        "docs/behaviours/research/flight.md",
        "docs/behaviours/research/screens/flight.decode.md",
        "docs/behaviours/cleanroom/process.md",
        "docs/behaviours/screens/flight.toml",
        "docs/flight.md",
    ):
        assert not is_spec(path), path


@pytest.mark.parametrize("wrap", FrozenList(("\n ", "\n  ", "\n\t", "  \n  ")))
def test_mechanism_names_can_wrap_on_the_next_line(wrap: str) -> None:
    spec = f"Mechanisms: render::light,{wrap}types::random"
    assert check(both(TYPES_LIB), spec=spec) == FrozenList()


@pytest.mark.parametrize(
    "gap", FrozenList(("\n", "```text\n```\n", "~~~\n  types::random\n~~~\n"))
)
def test_a_wrapped_declaration_stops_at_a_gap(gap: str) -> None:
    spec = f"Mechanisms: render::light,\n{gap}  types::random"
    (found,) = check(both(TYPES_LIB), spec=spec)
    assert "must name a shared mechanism" in found


def test_indented_text_after_a_complete_list_is_prose() -> None:
    spec = "Mechanisms: render::light\n  This is ordinary prose."
    assert check(both(TYPES_LIB), spec=spec) == FrozenList()
