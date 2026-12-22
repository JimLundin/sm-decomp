import hashlib
from pathlib import Path
from shutil import copyfile
from subprocess import CalledProcessError
from sys import stderr, stdout
from typing import Annotated, TypedDict, final
from zipfile import BadZipFile

import standards_cli.arguments
from standards_cli.schema import Help, Positional
from std.codec import TomlValue
from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence
from std.record import record
from std.result import Err, catching, raised

from sm_tools.core.ci.replay_data import ROW
from sm_tools.core.oracle.movie_inputs import inputs_text
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    temporary_directory,
)
from sm_tools.shell.application.process import foreground
from sm_tools.shell.application.repository_data import read
from sm_tools.shell.interfaces.ci.replay_data import (
    cipher_env,
    held_installation,
    installed,
    sha256,
)
from sm_tools.shell.interfaces.oracle.movie_inputs import load
from sm_tools.shell.interfaces.oracle.recording import (
    INDEX,
    Segment,
    build,
    private_run,
    write_lock,
    write_toml,
)


@final
@record
class Arguments:
    movie: Annotated[Path, Positional()]
    row: str
    pads_sha256: str
    check_through: Annotated[int | None, Help(metavar="CUT")] = None
    played_sha256: Annotated[str | None, Help(metavar="HASH")] = None


class Played(TypedDict, extra_items=TomlValue):
    row: str
    start: int
    end: int
    held: int
    stop: FrozenOrderedDict[str, TomlValue]


def check_window(segment: Segment, through: int, *, pin: str | None) -> int:
    index = segment.folder / INDEX.relative_to(ROOT)
    ensure_directory(index.parent)
    _ = file_task(copyfile, INDEX, index)
    receipt = segment.folder / "played.toml"
    result = foreground(
        FrozenList((
            str(segment.tools / "replay"),
            "played",
            segment.row,
            "0",
            str(through),
            "--cache",
            str(segment.cache),
            "--rom",
            str(segment.data / "sm.smc"),
            "--lock",
            str(segment.lock),
            "--native",
            str(segment.data / "native"),
            "--write",
            str(receipt),
        )),
        check=False,
    )
    return result.returncode or verify_played(
        receipt, row=segment.row, through=through, pin=pin
    )


def verify_played(
    receipt: Path,
    *,
    row: str,
    through: int,
    pin: str | None,
) -> int:
    observed = read(receipt, schema=Played)
    stop = observed.get("stop")
    if (
        observed.get("row") != row
        or observed.get("start") != 0
        or observed.get("end") != through
        or observed.get("held") != through
        or stop.get("status") != "end"
    ):
        message = f"movie_played_window ({receipt})"
        raise ValueError(message)
    digest = sha256(receipt)
    if pin is not None and digest != pin:
        message = "movie_played_pin"
        raise ValueError(message)
    _ = stdout.write(f"Played receipt: {receipt} (SHA-256 {digest})\n")
    return 0


@final
@record
class MoviePrefix:
    frames: int
    pads: bytes
    digest: str
    full_digest: str


def pinned_prefix(options: Arguments, rom: Path) -> MoviePrefix:
    samples = load(options.movie, rom=rom)
    available = len(samples) - 1
    if available < 1:
        message = "movie must include a frame and a look-ahead sample"
        raise ValueError(message)
    full_pad_digest = hashlib.sha256(
        inputs_text(samples).encode("ascii")
    ).hexdigest()
    if full_pad_digest != options.pads_sha256:
        message = f"movie_pad_pin (imported SHA-256 {full_pad_digest})"
        raise ValueError(message)
    through = options.check_through
    if through is not None and not 0 < through < available:
        message = "checked cut must be within the captured movie"
        raise ValueError(message)
    frames = through + 1 if through is not None else available
    pads = inputs_text(samples[: frames + 1]).encode("ascii")
    digest = hashlib.sha256(pads).hexdigest()
    return MoviePrefix(
        frames=frames, pads=pads, digest=digest, full_digest=full_pad_digest
    )


def capture_movie(
    options: Arguments,
    data: Path,
    *,
    movie: MoviePrefix,
) -> Segment:
    row = options.row
    folder = private_run(row)
    template = ROOT / "scenarios/locks/lsnes.toml"
    lock = write_lock(
        folder / template.relative_to(ROOT),
        template=template,
        rows=FrozenList((
            FrozenOrderedDict.of({
                "id": row,
                "start": "power-on",
                "pads": movie.digest,
                "frames": movie.frames,
            }),
        )),
    )
    pad_file = folder / "pads" / f"{row}.pads"
    pad_file.parent.mkdir()
    _ = pad_file.write_bytes(movie.pads)
    segment = Segment(
        row=row,
        lock=lock,
        data=data,
        tools=build(
            targets="oracle-and-replay"
            if options.check_through is not None
            else "oracle"
        ),
        folder=folder,
    )
    with temporary_directory(parent=folder) as temp:
        _ = segment.record(bundle=folder, temp=temp)
    return segment


def record_movie(options: Arguments, *, data: Path | None) -> int:
    if data is None:
        message = "Install replay data or set SM_REPLAY_DATA"
        raise ValueError(message)
    row = options.row
    if ROW.fullmatch(row) is None:
        message = "invalid recording row"
        raise ValueError(message)
    rom = data / "sm.smc"
    _ = cipher_env(rom)
    movie = pinned_prefix(options, rom)
    segment = capture_movie(options, data, movie=movie)
    receipt = segment.folder / "reference.toml"
    document: FrozenOrderedDict[str, TomlValue] = FrozenOrderedDict.of({
        "row": row,
        "start": "power-on",
        "frames": movie.frames,
        "pads_sha256": movie.digest,
        "movie_pads_sha256": movie.full_digest,
        "movie_sha256": sha256(options.movie),
    })
    raised(
        write_toml(
            receipt,
            document,
        )
    )
    _ = stdout.write(f"Reference: {receipt}\n")
    through = options.check_through
    return (
        check_window(segment, through, pin=options.played_sha256)
        if through is not None
        else 0
    )


def run(args: OrderedSequence[str]) -> int:
    parser = standards_cli.arguments.build(
        Arguments, program="oracle record-movie"
    )
    options = parser.parse(args)
    if options.played_sha256 is not None and options.check_through is None:
        parser.program.error("--played-sha256 requires --check-through")
    with held_installation(installed()) as data:
        result = catching(OSError, ValueError, CalledProcessError, BadZipFile)(
            record_movie
        )(options, data=data)
    match result:
        case Err():
            _ = stderr.write(f"record-movie: {result.error}\n")
            return 1
        case _:
            return result.value
