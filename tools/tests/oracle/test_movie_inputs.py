from zipfile import ZipFile
lazy from pathlib import Path

from std.collections import FrozenList
lazy import pytest

from sm_tools.oracle.core.movie_inputs import BK2_INPUT, BUTTON_BITS
from sm_tools.shell import oracle


def bk2_movie(path: Path, *frames: str) -> Path:
    key = "".join(f"P1 {name}|" for name in BUTTON_BITS)
    log = "\n".join((f"LogKey:#{key}", *(f"|{frame}|" for frame in frames)))
    with ZipFile(path, "w") as movie:
        movie.writestr(BK2_INPUT, f"[Input]\n{log}\n[/Input]\n")
    return path


def test_import_keeps_crlf_hex_bytes(
    tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    movie = bk2_movie(
        tmp_path / "movie.bk2", "............", ".......R....", "BYsSudlrAXLR"
    )
    output = tmp_path / "inputs"
    arguments = FrozenList((
        "movie-inputs",
        str(movie),
        str(output),
        "--rom",
        str(tmp_path / "rom"),
    ))
    assert oracle.dispatch(arguments) == 0
    _ = capsys.readouterr()
    assert output.read_bytes() == b"0000\r\n0100\r\nFFF0\r\n"
