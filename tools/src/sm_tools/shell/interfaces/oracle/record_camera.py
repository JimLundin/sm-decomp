from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NotRequired, TypedDict

from std.codec import TomlValue
from std.collections import FrozenList, FrozenOrderedDict
from std.record import amend, to
from std.result import raised

from sm_tools.core.repository.data import ReplayCaseId
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    temporary_directory,
)
from sm_tools.shell.application.process import output
from sm_tools.shell.application.repository_data import read
from sm_tools.shell.interfaces.ci.replay_data import sha256
from sm_tools.shell.interfaces.oracle.native_pair import Edit, prepare
from sm_tools.shell.interfaces.oracle.recording import (
    BASELINE,
    INDEX,
    ReplayCatalogue,
    Segment,
    write_toml,
)


class Floor(TypedDict, closed=True):
    observation_sha256: str
    counts: FrozenOrderedDict[str, int]


class Criterion(TypedDict, closed=True):
    first_control_difference: str
    first_step_difference: str


class Recipe(TypedDict, closed=True):
    candidate_row: str
    preceding_record_sha256: str
    candidate_pad_sha256: str
    edit: NotRequired[Edit]
    case: str
    control_row: str
    candidate_case: str
    description: str
    cut: int
    predecessor_wram_sha256: NotRequired[str]
    criterion: Criterion
    trial_floor: NotRequired[Floor]


class Case(TypedDict, extra_items=TomlValue):
    id: ReplayCaseId
    row: str
    ordinary_witness: NotRequired[FrozenOrderedDict[str, TomlValue]]


class Index(TypedDict, extra_items=TomlValue):
    case: FrozenList[Case]


class Baseline(TypedDict, extra_items=TomlValue):
    case: FrozenList[FrozenOrderedDict[str, TomlValue]]


def stock_case(index: Index, identity: str) -> Case:
    [stock] = FrozenList.of(
        case for case in index.get("case") if case.get("id") == identity
    )
    return stock


def follow_case(
    stock: Case,
    *,
    identity: str,
    row: str,
    cut: int,
    predecessor: str,
) -> FrozenOrderedDict[str, TomlValue]:
    witness = stock.get("ordinary_witness")
    if witness is None or witness.get("kind") != "camera-follow":
        message = "camera_follow_provider_required"
        raise ValueError(message)
    if cut < 1:
        message = "camera_predecessor_required"
        raise ValueError(message)
    return FrozenOrderedDict.of({
        **stock,
        "id": identity,
        "row": row,
        "start": FrozenOrderedDict.of({
            "source": "cache-cut",
            "frame": cut - 1,
        }),
        "end": FrozenOrderedDict.of({"cut_inclusive": cut}),
        "ordinary_witness": FrozenOrderedDict.of({
            "kind": "camera-follow",
            "source": FrozenOrderedDict.of({
                "row": row,
                "cut": cut,
                "preceding_wram_sha256": predecessor,
            }),
        }),
    })


def catalogue(
    folder: Path,
    recipe: Recipe,
    *,
    cut: int,
    predecessor: str,
) -> tuple[Path, Path | None]:
    index = read(INDEX, schema=Index)
    cases = index.get("case")
    stock = stock_case(index, recipe.get("case"))
    candidate_case = recipe.get("candidate_case")
    if any(case.get("id") == candidate_case for case in cases):
        message = "duplicate_case"
        raise ValueError(message)
    authored = follow_case(
        stock,
        identity=candidate_case,
        row=recipe.get("candidate_row"),
        cut=cut,
        predecessor=predecessor,
    )
    named = authored | FrozenOrderedDict.of({
        "description": recipe.get("description")
    })
    index_path = folder / INDEX.relative_to(ROOT)
    ensure_directory(index_path.parent)
    document: FrozenOrderedDict[str, TomlValue] = FrozenOrderedDict.of({
        **index,
        "case": FrozenList(*cases, named),
    })
    raised(
        write_toml(
            index_path,
            document,
        )
    )
    match recipe.get("trial_floor"):
        case None:
            return index_path, None
        case trial_floor:
            pass
    return index_path, write_floor(
        index_path, candidate_case=candidate_case, trial_floor=trial_floor
    )


def write_floor(
    index_path: Path,
    *,
    candidate_case: str,
    trial_floor: Floor,
) -> Path:
    baseline = read(BASELINE, schema=Baseline)
    observation_sha256 = trial_floor.get("observation_sha256")
    floor = FrozenOrderedDict.of({
        "id": candidate_case,
        "claim": "behaviour",
        "expected": FrozenOrderedDict.of({"status": "pass"}),
        "observation_sha256": observation_sha256,
        "counts": trial_floor.get("counts"),
    })
    baseline_path = index_path.with_name("trial-baseline.toml")
    document: FrozenOrderedDict[str, TomlValue] = FrozenOrderedDict.of({
        **baseline,
        "index_sha256": sha256(index_path),
        "case": FrozenList(*baseline.get("case"), floor),
    })
    raised(
        write_toml(
            baseline_path,
            document,
        )
    )
    return baseline_path


class Reference(TypedDict, closed=True):
    cut: int
    preceding_wram_sha256: str
    observation_sha256: str
    fields: int
    changes: FrozenOrderedDict[str, str]
    step_refusal: NotRequired[FrozenOrderedDict[str, TomlValue]]
    changed_from_control: NotRequired[str]
    changed_from_predecessor: NotRequired[str]


def qualify_reference(reference: Path, recipe: Recipe) -> str:
    observed = read(reference, schema=Reference)
    predecessor = observed.get("preceding_wram_sha256")
    predecessor_wram_sha256 = recipe.get("predecessor_wram_sha256")
    criterion = recipe.get("criterion")
    trajectory_changed = "changed_from_control" in observed
    matches_control = observed.get("changed_from_control") == criterion.get(
        "first_control_difference"
    )
    matches_step = observed.get("changed_from_predecessor") == criterion.get(
        "first_step_difference"
    )
    pinned = (
        predecessor_wram_sha256 is None
        or predecessor == predecessor_wram_sha256
    )
    admissible = "step_refusal" not in observed
    refusal = next(
        (
            reason
            for matched, reason in (
                (pinned, "predecessor_pin"),
                (admissible, "camera_step_refused"),
                (matches_control, "camera_control_difference"),
                (matches_step, "camera_step_difference"),
            )
            if not matched
        ),
        None,
    )
    document: FrozenOrderedDict[str, TomlValue] = FrozenOrderedDict.of({
        **observed,
        "known_case_reproduced": True,
        "trajectory_diverged": trajectory_changed,
        "criterion_satisfied": refusal is None,
    })
    raised(
        write_toml(
            reference,
            document,
        )
    )
    if refusal is not None:
        raise ValueError(refusal)
    return predecessor


def capture_pair(segment: Segment, lock: Path, *, candidate: str) -> None:
    def capture_row(row: str) -> None:
        with temporary_directory(parent=segment.folder) as temp:
            _ = amend(segment, to(Segment, lock=lock, row=row)).record(
                bundle=segment.folder, temp=temp
            )

    with ThreadPoolExecutor(max_workers=2) as pool:
        stock = pool.submit(capture_row, segment.row)
        changed = pool.submit(capture_row, candidate)
        stock.result()
        changed.result()


def record(
    segment: Segment,
    source: Path,
    *,
    recipe: Recipe,
    pads: Path | None,
) -> int:
    control_row = recipe.get("control_row")
    if control_row != segment.row:
        message = "control_row"
        raise ValueError(message)
    edit = recipe.get("edit")
    if edit is not None:
        _, stop = edit.get("edit_samples")
        if stop >= recipe.get("cut"):
            message = "edit_overlaps_cut"
            raise ValueError(message)
    lock = prepare(
        segment,
        source,
        recipe=recipe,
        pads=pads,
        output=segment.folder / segment.lock.relative_to(ROOT),
    )
    capture_pair(segment, lock, candidate=recipe.get("candidate_row"))
    return check_pair(segment, lock, recipe=recipe)


def check_pair(segment: Segment, lock: Path, *, recipe: Recipe) -> int:
    return segment.replay(
        FrozenList(recipe.get("case")),
        bundle=segment.folder,
        receipt="control.toml",
    ) or check_reference(segment, lock, recipe=recipe)


def check_reference(segment: Segment, lock: Path, *, recipe: Recipe) -> int:
    candidate = recipe.get("candidate_row")
    reference = segment.folder / "camera-reference.toml"
    cut = str(recipe.get("cut"))
    result = output(
        str(segment.tools / "replay"),
        "camera-reference",
        str(lock),
        str(segment.cache),
        segment.row,
        candidate,
        cut,
        capture_stderr=False,
    )
    return result.returncode or register_reference(
        segment, reference, recipe=recipe, evidence=result.stdout
    )


def register_reference(
    segment: Segment,
    reference: Path,
    *,
    recipe: Recipe,
    evidence: bytes,
) -> int:
    _ = file_task(reference.write_bytes, evidence)
    predecessor = qualify_reference(reference, recipe)
    index, baseline = catalogue(
        segment.folder, recipe, cut=recipe.get("cut"), predecessor=predecessor
    )
    return segment.replay(
        FrozenList(recipe.get("candidate_case")),
        bundle=segment.folder,
        receipt="candidate.toml",
        catalogue=ReplayCatalogue(
            index=index, baseline=baseline, cwd=segment.folder
        ),
    )
