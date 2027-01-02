from os import environ
from pathlib import Path, PurePosixPath
from sys import stdout
from typing import Final, NotRequired, TypedDict, final

from std.codec import TomlValue
from std.collections import FrozenList, FrozenOrderedDict, OrderedMapping
from std.record import record

from sm_tools.core.ci.replay_selection import INDEX
from sm_tools.core.repository.data import ReplayCaseId, Status
from sm_tools.shell.application.io import is_file, resolved, temporary_directory
from sm_tools.shell.application.process import output
from sm_tools.shell.application.repository_data import read, unique_ids
from sm_tools.shell.interfaces.ci.replay_data import (
    held_installation,
    installed,
    sha256,
)
from sm_tools.shell.interfaces.oracle.record_camera import Reference
from sm_tools.shell.interfaces.repository.report import catalog_binary

REFERENCE: Final = PurePosixPath("camera-reference.toml")


@final
@record
class Manifest:
    cases: FrozenList[str]
    input_sha256: str
    recording_sha256: str
    files: FrozenOrderedDict[PurePosixPath, str]


class Window(TypedDict, closed=True):
    reference_sha256: str
    cuts: FrozenList[Reference]


class Outcome(TypedDict, extra_items=TomlValue):
    status: Status
    cut: NotRequired[int]
    field: NotRequired[str]


class ResultRow(TypedDict, extra_items=TomlValue):
    id: ReplayCaseId
    end_cut: int
    outcome: Outcome
    counts: FrozenOrderedDict[str, int]
    observation_sha256: str


class Receipt(TypedDict, extra_items=TomlValue):
    cases: FrozenList[ResultRow]


def verified(folder: Path) -> FrozenOrderedDict[str, Reference]:
    path = folder / "case.toml"
    manifest = read(path, schema=Manifest)
    ids = manifest.cases
    if not ids:
        message = f"{path}: no replay cases"
        raise ValueError(message)
    unique_ids(path, ids=ids)
    check_files(folder, manifest)
    window = read(folder / REFERENCE, schema=Window)
    reference_sha256 = window.get("reference_sha256")
    if not (
        manifest.input_sha256 and manifest.recording_sha256 and reference_sha256
    ):
        message = f"{path}: missing recording identity"
        raise ValueError(message)
    cuts = window.get("cuts")
    return FrozenOrderedDict(source=map(case_reference, ids, cuts, strict=True))


def check_files(folder: Path, manifest: Manifest) -> None:
    path = folder / "case.toml"
    files = manifest.files
    if REFERENCE not in files:
        message = f"{path}: missing camera reference pin"
        raise ValueError(message)
    for name, pin in files.items():
        source = resolved(folder / name)
        if (
            name.is_absolute()
            or not source.is_relative_to(folder)
            or sha256(source) != pin
        ):
            message = f"{path}: recording pin differs for {name}"
            raise ValueError(message)
    if any(
        digest != manifest.recording_sha256
        for part, digest in files.items()
        if part.name == "lean.bin"
    ):
        message = f"{path}: recording digest differs from the pinned cache"
        raise ValueError(message)


def case_reference(name: str, point: Reference) -> tuple[str, Reference]:
    return name, point


def verdict(row: ResultRow, expected: Reference) -> tuple[str, str]:
    outcome = row.get("outcome")
    cut = outcome.get("cut", row.get("end_cut"))
    if cut != expected.get("cut"):
        message = f"{row.get('id')}: unexpected replay cut {cut}"
        raise ValueError(message)
    match outcome.get("status"):
        case "difference" if field := outcome.get("field"):
            return "difference", f"{field} {cut}"
        case "unsupported":
            return "unsupported", str(cut)
        case "pass":
            counts = row.get("counts")
            if (
                counts.get("cuts") == 1
                and counts.get("fields") == expected.get("fields")
                and row.get("observation_sha256")
                == expected.get("observation_sha256")
            ):
                return "match", ""
        case "data-failure" | "checkpoint-failure":
            pass
        case _:
            message = f"{row.get('id')}: invalid replay outcome"
            raise ValueError(message)
    return "insufficient-evidence", str(cut)


def report(
    path: Path,
    *,
    expected: OrderedMapping[str, Reference],
    status: int,
) -> int:
    cases = read(path, schema=Receipt).get("cases")
    rows = FrozenOrderedDict.of_pairs((row.get("id"), row) for row in cases)
    if len(rows) != len(cases) or rows.keys() != expected.keys():
        message = "replay receipt case IDs differ"
        raise ValueError(message)
    outcomes = (row.get("outcome") for row in cases)
    if (status == 0) != all(
        outcome.get("status") == "pass" for outcome in outcomes
    ):
        message = "replay exit status disagrees with the receipt"
        raise ValueError(message)
    results = FrozenList.of(
        verdict(row, point)
        for name, point in expected.items()
        if (row := rows.get(ReplayCaseId(name))) is not None
    )
    kind, detail = min(results, key=priority)
    _ = stdout.write(f"{kind} {detail}".rstrip() + "\n")
    if kind == "match":
        return 0
    return 1 if kind == "difference" else 2


def priority(result: tuple[str, str]) -> int:
    kind, _ = result
    if kind == "difference":
        return 0
    return 2 if kind == "match" else 1


def replay_binary(scratch: Path, *, tools: Path | None) -> Path:
    if tools is not None:
        return tools / "replay"
    if configured := environ.get("SM_REPLAY_BIN"):
        return Path(configured)
    environment = FrozenOrderedDict(source=environ.items())
    return Path(catalog_binary(scratch, environment=environment))


def check(folder: Path, *, binary: Path | None, tools: Path | None) -> int:
    source = resolved(folder)
    expected = verified(source)
    selection = FrozenList.of(
        flag for name in expected for flag in ("--case", name)
    )
    with (
        temporary_directory() as scratch,
        held_installation(installed()) as data,
    ):
        if data is None:
            message = "Install replay data or set SM_REPLAY_DATA"
            raise ValueError(message)
        receipt = scratch / "receipt.toml"
        executable = resolved(binary or replay_binary(scratch, tools=tools))
        result = output(
            str(executable),
            "run",
            INDEX,
            *selection,
            "--rom",
            str(data / "sm.smc"),
            "--cache",
            "cache",
            "--native",
            str(data / "native"),
            "--bundle",
            ".",
            "--write",
            str(receipt),
            cwd=source,
        )
        if not is_file(receipt):
            reason = result.stderr.decode(errors="replace").strip() or (
                f"replay exited with status {result.returncode} without a receipt"
            )
            message = f"{source}: {reason}"
            raise ValueError(message)
        return report(receipt, expected=expected, status=result.returncode)
