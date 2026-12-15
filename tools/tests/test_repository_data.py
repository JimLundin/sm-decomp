from typing import Final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.shell import repository_data

INDEX: Final = """format = 2
engine_api = "production-v1"
observation_schema = "semantic-v1"

[[case]]
id = "test/case"
inputs = "replay-cache-inputs"
responsibilities = ["audio"]
rules = ["audio.once"]
row = "recorded-capture"
start = { frame = 0 }
"""


def test_receipt_rejects_an_unknown_field_in_a_job(tmp_path: Path) -> None:
    path = tmp_path / "played.toml"
    _ = path.write_text(
        """revision = "0123456789abcdef0123456789abcdef01234567"
selection = "played"
passed = true
inputs = {}
[[job]]
name = "played"
outcome = "passed"
receipt = "misspelled"
"""
    )
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.read_receipt(path)


@pytest.mark.parametrize(
    ("field", "replacement"),
    FrozenList((
        ("format = 2", "format = 1"),
        ("format = 2", "format = 2.0"),
        ('engine_api = "production-v1"', 'engine_api = "other"'),
        ('observation_schema = "semantic-v1"', 'observation_schema = "other"'),
        ('id = "test/case"', 'id = ""'),
        ('id = "test/case"', 'identity = "test/case"'),
        ('responsibilities = ["audio"]', "responsibilities = []"),
        (
            'responsibilities = ["audio"]',
            'responsibilities = ["audio", "audio"]',
        ),
        ('rules = ["audio.once"]', "rules = []"),
        ('rules = ["audio.once"]', "rules = [1]"),
    )),
)
def test_index_rejects_invalid_consumed_fields(
    tmp_path: Path, field: str, replacement: str
) -> None:
    path = tmp_path / "index.toml"
    _ = path.write_text(INDEX)
    assert len(repository_data.index(path)) == 1
    _ = path.write_text(INDEX.replace(field, replacement))
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.index(path)


@pytest.mark.parametrize(
    ("format_number", "start"),
    FrozenList((
        (1, "capture:1"),
        (2, "capture:4294967296"),
        (2, "capture:+1"),
    )),
)
def test_lock_rejects_invalid_consumed_fields(
    tmp_path: Path, format_number: int, start: str
) -> None:
    path = tmp_path / "lock.toml"
    _ = path.write_text(
        'format = 2\n[[row]]\nid = "one"\nstart = "capture:4294967295"\n'
    )
    assert FrozenList(repository_data.seed_starts(path).values()) == (
        ("capture", 4294967295),
    )
    _ = path.write_text(
        f'format = {format_number}\n[[row]]\nid = "one"\nstart = "{start}"\n'
    )
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.seed_starts(path)


def test_lock_rejects_repeated_ids_even_at_power_on(tmp_path: Path) -> None:
    path = tmp_path / "lock.toml"
    rows = ("first", "second", "second", "first")
    _ = path.write_text(
        "format = 2\n"
        + "".join(
            f'[[row]]\nid = "{identity}"\nstart = "power-on"\n'
            for identity in rows
        )
    )
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.seed_starts(path)


@pytest.mark.parametrize("format_number", FrozenList(("-1", "65536", "true")))
def test_baseline_format_has_the_rust_integer_width(
    tmp_path: Path, format_number: str
) -> None:
    path = tmp_path / "baseline.toml"
    _ = path.write_text("format = 65535\ncase = []\n")
    assert not FrozenList(repository_data.baseline(path))
    _ = path.write_text(f"format = {format_number}\ncase = []\n")
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.baseline(path)


def test_a_model_entry_names_its_crate_or_takes_its_own_name(
    tmp_path: Path,
) -> None:
    path = tmp_path / "domains.toml"
    assert repository_data.model_crates(path) == FrozenOrderedDict()
    assert repository_data.crate_domains(path, crate="demo_one") == (
        "demo-one",
    )
    _ = path.write_text(
        """[[model]]
name = "demo-one"

[[model]]
name = "demo-two"
crate = "area"

[[model]]
name = "demo-three"
crate = "area"
"""
    )
    assert FrozenList(repository_data.domains(path)) == (
        "demo-one",
        "demo-two",
        "demo-three",
    )
    assert repository_data.model_crates(path) == FrozenOrderedDict.of({
        "demo-one": "demo_one",
        "demo-two": "area",
        "demo-three": "area",
    })
    assert repository_data.crate_domains(path, crate="area") == (
        "demo-two",
        "demo-three",
    )
    assert repository_data.crate_domains(path, crate="demo_one") == (
        "demo-one",
    )
