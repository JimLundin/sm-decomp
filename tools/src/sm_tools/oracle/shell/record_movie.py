from argparse import ArgumentParser
from hashlib import sha256
from pathlib import Path
from shutil import copyfile
from subprocess import CalledProcessError
from subprocess import run as process
from sys import stderr, stdout
from tempfile import TemporaryDirectory
from typing import TypedDict, final
from zipfile import BadZipFile

from std.collections import FrozenOrderedDict, ReadableSequence
from std.result import Err, catching, raised
from std.schema import TomlValue

from sm_tools.ci.shell.replay_data import (
    cipher_env,
    held_installation,
    installed,
)
from sm_tools.ci.shell.replay_data import (
    sha256 as file_sha256,
)
from sm_tools.oracle.core.movie_inputs import inputs_text
from sm_tools.oracle.core.record_caches import ROW
from sm_tools.oracle.shell.movie_inputs import load
from sm_tools.oracle.shell.recording import (
    INDEX,
    Segment,
    build,
    lock_header,
    private_run,
    write_toml,
)
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.repository_data import read


@final
class Arguments:
    movie: Path = Path()
    row: str = ""
    pads_sha256: str = ""
    check_through: int | None = None
    played_sha256: str | None = None


class Played(TypedDict, extra_items=TomlValue):
    row: str
    start: int
    end: int
    held: int
    stop: FrozenOrderedDict[str, TomlValue]


def check_window(segment: Segment, through: int, *, pin: str | None) -> int:
    index = segment.folder / INDEX.relative_to(ROOT)
    index.parent.mkdir(parents=True, exist_ok=True)
    _ = copyfile(INDEX, index)
    receipt = segment.folder / "played.toml"
    result = process(
        (
            segment.tools / "replay",
            "played",
            segment.row,
            "0",
            str(through),
            "--cache",
            segment.cache,
            "--rom",
            segment.data / "sm.smc",
            "--lock",
            segment.lock,
            "--native",
            segment.data / "native",
            "--write",
            receipt,
        ),
        check=False,
    )
    if result.returncode:
        return result.returncode
    observed = read(receipt, schema=Played)
    if (
        observed["row"] != segment.row
        or observed["start"] != 0
        or observed["end"] != through
        or observed["held"] != through
        or observed["stop"].get("status") != "end"
    ):
        raise ValueError(f"movie_played_window ({receipt})")
    digest = file_sha256(receipt)
    if pin is not None and digest != pin:
        raise ValueError("movie_played_pin")
    _ = stdout.write(f"Played receipt: {receipt} (SHA-256 {digest})\n")
    return 0


def record(options: Arguments, *, data: Path | None) -> int:
    if data is None:
        raise ValueError("Install replay data or set SM_REPLAY_DATA")
    row = options.row
    if ROW.fullmatch(row) is None:
        raise ValueError("invalid recording row")
    rom = data / "sm.smc"
    _ = cipher_env(rom)
    samples = load(options.movie, rom=rom)
    available = len(samples) - 1
    if available < 1:
        raise ValueError("movie must include a frame and a look-ahead sample")
    full_pad_digest = sha256(inputs_text(samples).encode("ascii")).hexdigest()
    if full_pad_digest != options.pads_sha256:
        raise ValueError(f"movie_pad_pin (imported SHA-256 {full_pad_digest})")
    through = options.check_through
    if through is not None and not 0 < through < available:
        raise ValueError("checked cut must be within the captured movie")
    frames = through + 1 if through is not None else available
    pads = inputs_text(samples[: frames + 1]).encode("ascii")
    digest = sha256(pads).hexdigest()
    folder = private_run(row)
    template = ROOT / "scenarios/locks/lsnes.toml"
    header = lock_header(template)
    lock = folder / template.relative_to(ROOT)
    lock.parent.mkdir(parents=True, exist_ok=True)
    _ = lock.write_text(
        header
        + f'\n\n[[row]]\nid = "{row}"\nstart = "power-on"\n'
        + f'pads = "{digest}"\nframes = {frames}\n',
        encoding="utf-8",
    )
    pad_file = folder / "pads" / f"{row}.pads"
    pad_file.parent.mkdir()
    _ = pad_file.write_bytes(pads)
    segment = Segment(
        row=row,
        lock=lock,
        data=data,
        tools=build(targets="oracle" if through is None else "oracle-and-replay"),
        folder=folder,
    )
    with TemporaryDirectory(dir=folder) as temp:
        segment.record(lock=lock, bundle=folder, temp=Path(temp), row=row)
    receipt = folder / "reference.toml"
    raised(
        write_toml(
            receipt,
            FrozenOrderedDict.of(
                {
                    "row": row,
                    "start": "power-on",
                    "frames": frames,
                    "pads_sha256": digest,
                    "movie_pads_sha256": full_pad_digest,
                    "movie_sha256": file_sha256(options.movie),
                }
            ),
        )
    )
    _ = stdout.write(f"Reference: {receipt}\n")
    return (
        0
        if through is None
        else check_window(segment, through, pin=options.played_sha256)
    )


def run(args: ReadableSequence[str]) -> int:
    parser = ArgumentParser(prog="oracle record-movie")
    _ = parser.add_argument("movie", type=Path)
    _ = parser.add_argument("--row", required=True)
    _ = parser.add_argument("--pads-sha256", required=True)
    _ = parser.add_argument("--check-through", type=int, metavar="CUT")
    _ = parser.add_argument("--played-sha256", metavar="HASH")
    options = parser.parse_args(args, namespace=Arguments())
    if options.played_sha256 is not None and options.check_through is None:
        parser.error("--played-sha256 requires --check-through")
    with held_installation(installed()) as data:
        result = catching(OSError, ValueError, CalledProcessError, BadZipFile)(record)(
            options, data=data
        )
    if isinstance(result, Err):
        _ = stderr.write(f"record-movie: {result.error}\n")
        return 1
    return result.value
