import subprocess
from dataclasses import dataclass
from hashlib import sha256 as bytes_sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Literal, NotRequired, TypedDict

from plan import effective_pads
from sm_tools.ci.shell.replay_data import sha256
from sm_tools.oracle.shell.native_pair import (
    Edit,
    Lock,
    branch_pads,
    copy_pinned,
)
from sm_tools.oracle.shell.record_camera import (
    Index,
    Recipe,
    Reference,
    follow_case,
    stock_case,
)
from sm_tools.oracle.shell.recording import INDEX, LockRow, capture, write_lock
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.repository_data import read, seed_start
from std.collections import FrozenList, FrozenOrderedDict
from tomli_w import dumps

INDEX_PATH = INDEX.relative_to(ROOT)
LOCK_PATH = Path("scenarios/locks/lsnes.toml")
RECIPE = ROOT / "scenarios/replay/authoring/camera-follow.toml"
REFERENCE_PATH = "camera-reference.toml"
Status = Literal["match", "difference", "unsupported", "insufficient-evidence"]


class ReferenceWindow(TypedDict, closed=True):
    reference_sha256: str
    cuts: FrozenList[Reference]


class OriginalCut(TypedDict):
    cut: int
    changes: dict[str, str]


class CaseManifest(TypedDict, closed=True):
    cases: FrozenList[str]
    input_sha256: str
    recording_sha256: str
    files: FrozenOrderedDict[str, str]


class ReplayOutcome(TypedDict):
    status: str
    cut: NotRequired[int]
    field: NotRequired[str]
    dependency: NotRequired[str]
    source: NotRequired[str]


class ReplayCase(TypedDict):
    id: str
    end_cut: int
    counts: FrozenOrderedDict[str, int]
    observation_sha256: str
    outcome: ReplayOutcome


class ReplayReceipt(TypedDict):
    cases: FrozenList[ReplayCase]


@dataclass(frozen=True)
class CutResult:
    status: Status
    cut: int
    field: str | None = None
    reason: str | None = None
    observation_sha256: str | None = None
    counts: dict[str, int] | None = None


@dataclass(frozen=True)
class CameraResult:
    status: Status
    cut: int | None
    field: str | None
    reason: str | None
    folder: Path
    input_sha256: str
    reference_sha256: str
    recording_sha256: str
    cuts: tuple[CutResult, ...]
    original: list[OriginalCut]


def recipe() -> Recipe:
    return read(RECIPE, schema=Recipe)


def edit_for(value: Recipe) -> Edit:
    edit = value.get("edit")
    if edit is None:
        raise ValueError("camera variation requires an embedded controller edit")
    return edit


def source_row(value: Recipe) -> LockRow:
    (row,) = (
        row
        for row in read(ROOT / LOCK_PATH, schema=Lock)["row"]
        if row["id"] == value["control_row"]
    )
    return row


def read_inputs(source: Path, value: Recipe, row: LockRow) -> tuple[bytes, bytes]:
    stock = (source / "pads" / f"{row['id']}.pads").read_bytes()
    if bytes_sha256(stock).hexdigest() != row["pads"]:
        raise ValueError("camera source pad pin differs")
    if len(stock.splitlines()) != row["frames"] + 1:
        raise ValueError("camera source preview is absent")
    edited = branch_pads(stock, edit_for(value))
    if bytes_sha256(edited).hexdigest() != value["candidate_pad_sha256"]:
        raise ValueError("camera candidate pad pin differs")
    return stock, edited


def inputs(source: Path) -> tuple[bytes, bytes]:
    value = recipe()
    return read_inputs(source, value, source_row(value))


def prepare_capture(
    source: Path,
    folder: Path,
    value: Recipe,
    row: LockRow,
    pads: bytes,
    end: int,
) -> Path:
    if "seed_words" in row:
        raise ValueError("camera seed edits require separate evidence")
    name, number = seed_start(ROOT / LOCK_PATH, identity=row["id"], start=row["start"])
    seed = Path("seeds") / name / f"{number:04d}.lss"
    pin = row.get("seed_record")
    if pin is None:
        raise ValueError("camera variation requires a native seed")
    copy_pinned(source, folder, part=seed, digest=pin, reason="camera seed pin differs")
    copy_pinned(
        source,
        folder,
        part=seed.with_suffix(".record"),
        digest=value["preceding_record_sha256"],
        reason="camera seed record pin differs",
    )
    identity = value["candidate_row"]
    folder.joinpath("pads").mkdir()
    bounded = b"".join(pads.splitlines(keepends=True)[: end + 2])
    folder.joinpath("pads", f"{identity}.pads").write_bytes(bounded)
    return write_lock(
        folder / LOCK_PATH,
        template=ROOT / LOCK_PATH,
        rows=(
            {
                **row,
                "id": identity,
                "pads": bytes_sha256(bounded).hexdigest(),
                "frames": end + 1,
            },
        ),
    )


def read_reference(folder: Path) -> ReferenceWindow:
    return read(folder / REFERENCE_PATH, schema=ReferenceWindow)


def capture_reference(
    folder: Path, replay: Path, row: str, start: int, end: int
) -> ReferenceWindow:
    path = folder / REFERENCE_PATH
    with path.open("wb") as output:
        subprocess.run(
            [
                replay.resolve(),
                "camera-reference",
                "--window",
                LOCK_PATH,
                "cache",
                row,
                str(start),
                str(end),
            ],
            cwd=folder,
            check=True,
            stdout=output,
        )
    reference = read_reference(folder)
    if [row["cut"] for row in reference["cuts"]] != list(range(start, end + 1)):
        raise ValueError("camera reference cuts differ")
    return reference


def verify_reference_pin(
    value: Recipe, reference: ReferenceWindow, input_sha256: str
) -> None:
    if input_sha256 != value["candidate_pad_sha256"]:
        return
    pinned_cut = next(
        (cut for cut in reference["cuts"] if cut["cut"] == value["cut"]),
        None,
    )
    if pinned_cut is None:
        return
    predecessor = value.get("predecessor_wram_sha256")
    floor = value.get("trial_floor")
    if predecessor is not None and pinned_cut["preceding_wram_sha256"] != predecessor:
        raise ValueError("camera authored predecessor pin differs")
    if (
        floor is not None
        and pinned_cut["observation_sha256"] != floor["observation_sha256"]
    ):
        raise ValueError("camera authored observation pin differs")


def catalogue(
    folder: Path, value: Recipe, reference: ReferenceWindow
) -> FrozenList[str]:
    index = read(INDEX, schema=Index)
    stock = stock_case(index, value["case"])
    if stock["row"] != value["control_row"]:
        raise ValueError("camera catalogue source differs")
    cases = [
        follow_case(
            stock,
            identity=f"{value['case']}-{point['cut']}",
            row=value["candidate_row"],
            cut=point["cut"],
            predecessor=point["preceding_wram_sha256"],
        )
        for point in reference["cuts"]
    ]
    index_path = folder / INDEX_PATH
    index_path.parent.mkdir(parents=True)
    index_path.write_text(dumps({**index, "case": cases}))
    return FrozenList(str(case["id"]) for case in cases)


def verdict(case: ReplayCase, reference: Reference) -> CutResult:
    outcome = case["outcome"]
    cut = outcome.get("cut", case["end_cut"])
    if cut != reference["cut"]:
        raise ValueError("camera replay cut differs")
    match outcome["status"]:
        case "pass":
            counts = case["counts"]
            if counts["cuts"] != 1 or counts["fields"] != reference["fields"]:
                return CutResult(
                    "insufficient-evidence", cut, reason="camera comparison coverage"
                )
            if case["observation_sha256"] != reference["observation_sha256"]:
                return CutResult(
                    "insufficient-evidence",
                    cut,
                    reason="camera observation digest differs",
                )
            return CutResult(
                "match",
                cut,
                observation_sha256=case["observation_sha256"],
                counts=dict(counts),
            )
        case "difference":
            return CutResult("difference", cut, outcome["field"])
        case "unsupported":
            return CutResult("unsupported", cut, reason=outcome["dependency"])
        case "data-failure":
            return CutResult("insufficient-evidence", cut, reason=outcome["source"])
        case "checkpoint-failure":
            return CutResult("insufficient-evidence", cut, reason="checkpoint failure")
        case _:
            raise ValueError("unknown camera replay outcome")


def replay_case(folder: Path, data: Path, replay: Path) -> CameraResult:
    folder = folder.resolve()
    manifest = read(folder / "case.toml", schema=CaseManifest)
    if REFERENCE_PATH not in manifest["files"]:
        raise ValueError("camera reference pin is absent")
    for name, digest in manifest["files"].items():
        part = folder / name
        if not part.resolve().is_relative_to(folder) or sha256(part) != digest:
            raise ValueError("camera recording artifact pin differs")
    reference = read_reference(folder)
    original: list[OriginalCut] = [
        {"cut": cut["cut"], "changes": dict(cut["changes"])}
        for cut in reference["cuts"]
    ]
    case_flags = [part for name in manifest["cases"] for part in ("--case", name)]
    with TemporaryDirectory(dir=folder.parent) as temporary:
        path = Path(temporary) / "receipt.toml"
        completed = subprocess.run(
            [
                replay.resolve(),
                "run",
                INDEX_PATH,
                *case_flags,
                "--rom",
                data.resolve() / "sm.smc",
                "--cache",
                "cache",
                "--native",
                data.resolve() / "native",
                "--bundle",
                ".",
                "--write",
                path,
            ],
            cwd=folder,
            check=False,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        if not path.is_file():
            return CameraResult(
                "insufficient-evidence",
                None,
                None,
                "replay did not produce a receipt",
                folder,
                manifest["input_sha256"],
                reference["reference_sha256"],
                manifest["recording_sha256"],
                (),
                original,
            )
        receipt = read(path, schema=ReplayReceipt)
    reports = {case["id"]: case for case in receipt["cases"]}
    if len(reports) != len(receipt["cases"]) or set(reports) != set(manifest["cases"]):
        raise ValueError("camera replay receipt cases differ")
    cuts = tuple(
        verdict(reports[name], cut)
        for name, cut in zip(manifest["cases"], reference["cuts"], strict=True)
    )
    match_only = all(case["outcome"]["status"] == "pass" for case in reports.values())
    if (completed.returncode == 0) != match_only:
        raise ValueError("camera replay exit differs")
    first = next((cut for cut in cuts if cut.status == "difference"), None)
    if first is None:
        first = next((cut for cut in cuts if cut.status != "match"), None)
    return CameraResult(
        "match" if first is None else first.status,
        None if first is None else first.cut,
        None if first is None else first.field,
        None if first is None else first.reason,
        folder,
        manifest["input_sha256"],
        reference["reference_sha256"],
        manifest["recording_sha256"],
        cuts,
        original,
    )


def validate_window(
    duration: int, start: int, end: int, *, edit: tuple[int, int], frames: int
) -> None:
    first, stop = edit
    if not 0 <= duration <= stop - first:
        raise ValueError("camera edit duration outside recipe")
    if not first + duration < start <= end < frames:
        raise ValueError("camera window outside recipe")


def check(
    source: Path,
    output: Path,
    data: Path,
    tools: Path,
    duration: int,
    start: int,
    end: int,
    replay: Path | None = None,
) -> CameraResult:
    value = recipe()
    row = source_row(value)
    edit = edit_for(value)["edit_samples"]
    validate_window(duration, start, end, edit=edit, frames=row["frames"])
    first, _ = edit
    stock, edited = read_inputs(source, value, row)
    effective = effective_pads(stock, edited, first, duration)
    folder = output.resolve()
    folder.mkdir(parents=True, mode=0o700)
    lock = prepare_capture(source, folder, value, row, effective, end)
    cache = folder / "cache"
    identity = value["candidate_row"]
    with TemporaryDirectory(dir=folder) as temporary:
        capture(
            [
                str(tools.resolve() / "oracle"),
                "corpus",
                str(data.resolve() / "sm.smc"),
                str(lock),
                str(folder),
                "--only",
                identity,
                "--cache",
                str(cache),
            ],
            temp=Path(temporary),
            row=identity,
        )
    reference = capture_reference(folder, tools / "replay", identity, start, end)
    input_sha256 = bytes_sha256(effective).hexdigest()
    verify_reference_pin(value, reference, input_sha256)
    cases = catalogue(folder, value, reference)
    manifest: CaseManifest = {
        "cases": cases,
        "input_sha256": input_sha256,
        "recording_sha256": sha256(cache / identity / "lean.bin"),
        "files": FrozenOrderedDict(
            (str(part.relative_to(folder)), sha256(part))
            for part in sorted(folder.rglob("*"))
            if part.is_file()
        ),
    }
    (folder / "case.toml").write_text(dumps(manifest))
    return replay_case(folder, data, replay or tools / "replay")
