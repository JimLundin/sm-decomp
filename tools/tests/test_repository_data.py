lazy from pathlib import Path

import pytest

from sm_tools.shell import repository_data

INDEX = """format = 2
engine_api = "production-v1"
observation_schema = "semantic-v1"

[[case]]
id = "test/case"
inputs = "replay-cache-inputs"
responsibilities = ["audio"]
rules = ["audio.once"]
"""


@pytest.mark.parametrize(
    ("field", "replacement"),
    [
        ("format = 2", "format = 1"),
        ("format = 2", "format = 2.0"),
        ('engine_api = "production-v1"', 'engine_api = "other"'),
        ('observation_schema = "semantic-v1"', 'observation_schema = "other"'),
        ('id = "test/case"', 'id = ""'),
        ('responsibilities = ["audio"]', "responsibilities = []"),
        (
            'responsibilities = ["audio"]',
            'responsibilities = ["audio", "audio"]',
        ),
        ('rules = ["audio.once"]', "rules = []"),
    ],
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
    [(1, "capture:1"), (2, "capture:4294967296"), (2, "capture:+1")],
)
def test_lock_rejects_invalid_consumed_fields(
    tmp_path: Path, format_number: int, start: str
) -> None:
    path = tmp_path / "lock.toml"
    _ = path.write_text(
        'format = 2\n[[row]]\nid = "one"\nstart = "capture:4294967295"\n'
    )
    assert tuple(repository_data.seed_starts(path).values()) == (
        ("capture", 4294967295),
    )
    _ = path.write_text(
        f'format = {format_number}\n[[row]]\nid = "one"\nstart = "{start}"\n'
    )
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.seed_starts(path)


@pytest.mark.parametrize("format_number", ["-1", "65536", "true"])
def test_baseline_format_has_the_rust_integer_width(
    tmp_path: Path, format_number: str
) -> None:
    path = tmp_path / "baseline.toml"
    _ = path.write_text("format = 65535\ncase = []\n")
    assert not repository_data.baseline(path)
    _ = path.write_text(f"format = {format_number}\ncase = []\n")
    with pytest.raises(repository_data.RepositoryDataError):
        _ = repository_data.baseline(path)
