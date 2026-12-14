import sys
from argparse import ArgumentParser
from pathlib import Path
from typing import final
from zipfile import ZipFile
lazy from collections.abc import Sequence

from std.collections import FrozenList

from sm_tools.oracle.core.movie_inputs import (
    BK2_INPUT,
    DESCRIPTION,
    LSMV_INPUT,
    check_bk2_members,
    check_frames,
    check_lsmv_game,
    check_lsmv_members,
    check_rom,
    imported,
    inputs_text,
    is_lsmv,
    parse_bk2,
    parse_lsmv,
)
from sm_tools.oracle.shell.settled import settled


@final
class Arguments:
    movie: Path = Path()
    output: Path = Path()
    rom: Path = Path()


def load(path: Path, *, rom: Path) -> FrozenList[int]:
    with ZipFile(path) as movie:
        names = FrozenList(movie.namelist())
        if is_lsmv(names):
            settled(check_lsmv_members(names))
            settled(
                check_lsmv_game(
                    movie.read("gametype"),
                    controls=movie.read("controlsversion"),
                )
            )
            settled(check_rom(movie.read("rom.sha256"), rom=rom.read_bytes()))
            frames = settled(parse_lsmv(movie.read(LSMV_INPUT).decode()))
        else:
            settled(check_bk2_members(names))
            frames = settled(parse_bk2(movie.read(BK2_INPUT).decode()))
    settled(check_frames(frames))
    return frames


def run(argv: Sequence[str]) -> int:
    parser = ArgumentParser(prog="oracle movie-inputs", description=DESCRIPTION)
    _ = parser.add_argument("movie", type=Path)
    _ = parser.add_argument("output", type=Path)
    _ = parser.add_argument("--rom", type=Path, required=True)
    args = parser.parse_args(argv, namespace=Arguments())
    frames = load(args.movie, rom=args.rom)
    _ = args.output.write_text(
        inputs_text(frames), encoding="ascii", newline="\r\n"
    )
    _ = sys.stdout.write(f"{imported(frames)}\n")
    return 0
