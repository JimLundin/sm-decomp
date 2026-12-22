from pathlib import Path

import pytest

from sm_tools.shell.application.checkout import checkout_of


def test_mutation_copy_in_a_nested_checkout_uses_the_nearest_lock(
    tmp_path: Path,
) -> None:
    checkout = tmp_path / "inner"
    copied = checkout / "tools" / "mutants" / "src" / "sm_tools" / "shell"
    copied.mkdir(parents=True)
    for root in (tmp_path, checkout):
        (root / "Cargo.lock").touch()
    assert checkout_of(copied / "checkout.py") == checkout


def test_tools_outside_a_workspace_name_the_missing_marker(
    tmp_path: Path,
) -> None:
    with pytest.raises(FileNotFoundError, match=r"Cargo[.]lock"):
        _ = checkout_of(Path(tmp_path.anchor))
