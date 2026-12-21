lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping

from sm_tools.core.collections import first_duplicate
from sm_tools.repository.core.behaviours import SPECS, is_spec


def spec_paths(root: Path) -> OrderedMapping[str, Path]:
    paths = FrozenList(
        path
        for path in sorted((root / SPECS).glob("*/*.md"))
        if is_spec(path.relative_to(root).as_posix()) and path.is_file()
    )
    duplicate = first_duplicate(path.stem for path in paths)
    if duplicate is not None:
        message = f"{SPECS}: duplicate behaviour spec {duplicate}"
        raise ValueError(message)
    return FrozenOrderedDict((path.stem, path) for path in paths)
