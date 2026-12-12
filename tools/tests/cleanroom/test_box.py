from ast import Import, ImportFrom, Module, parse, walk
from sys import stdlib_module_names
from typing import Final

import pytest
from std.collections import FrozenList

from sm_tools.shell.checkout import ROOT
from sm_tools.shell.process import run

BOX: Final = ROOT / "tools/src/sm_tools/cleanroom/shell/box.py"
BOX_PYTHON: Final = (3, 12)
IMPORT_ALONE: Final = """import importlib.util, sys
spec = importlib.util.spec_from_file_location("box", sys.argv[1])
spec.loader.exec_module(importlib.util.module_from_spec(spec))
"""


def top_level(module: str) -> str:
    package, _, _ = module.partition(".")
    return package


def imported(tree: Module) -> FrozenList[str]:
    return FrozenList(
        name
        for node in walk(tree)
        for name in (
            (alias.name for alias in node.names)
            if isinstance(node, Import)
            else (
                ("." * node.level + (node.module or ""),)
                if isinstance(node, ImportFrom)
                else ()
            )
        )
    )


def test_the_box_runs_on_python_3_12_with_the_standard_library_alone() -> None:
    tree = parse(BOX.read_text(encoding="utf-8"), feature_version=BOX_PYTHON)
    modules = imported(tree)
    assert modules
    outside = FrozenList(
        name for name in modules if top_level(name) not in stdlib_module_names
    )
    assert not outside, f"box.py imports {outside}, which the box lacks"
    lazy = FrozenList(
        node.lineno
        for node in walk(tree)
        if isinstance(node, Import | ImportFrom) and node.is_lazy
    )
    assert not lazy, f"box.py imports lazily on lines {lazy}, which 3.12 lacks"


def test_python_3_12_imports_the_box_without_site_packages() -> None:
    found = run(("uv", "python", "find", "--no-project", "3.12"))
    if found.status:
        pytest.skip(f"uv finds no Python 3.12 here: {found.output().strip()}")
    python = found.stdout.decode().strip()
    imported_alone = run((python, "-I", "-S", "-c", IMPORT_ALONE, str(BOX)))
    assert not imported_alone.status, imported_alone.output()
