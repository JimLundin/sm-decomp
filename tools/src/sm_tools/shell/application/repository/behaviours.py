lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping

from sm_tools.core.collections import first_duplicate
from sm_tools.core.repository.behaviours import SPECS, is_spec
from sm_tools.shell.application.io import matching_files


def spec_paths(root: Path) -> OrderedMapping[str, Path]:
    paths = FrozenList.of(
        path
        for path in sorted(matching_files(root / SPECS, "*/*.md"))
        if is_spec(path.relative_to(root).as_posix()) and path.is_file()
    )
    duplicate = first_duplicate(path.stem for path in paths)
    if duplicate is not None:
        message = f"{SPECS}: duplicate behaviour spec {duplicate}"
        raise ValueError(message)
    return FrozenOrderedDict.of_pairs((path.stem, path) for path in paths)
