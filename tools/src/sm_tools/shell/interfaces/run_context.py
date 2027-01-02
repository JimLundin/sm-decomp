from typing import final
lazy from pathlib import Path

from std.collections import FrozenOrderedDict, OrderedMapping, OrderedSequence
from std.record import record

from sm_tools.core.ci.replay_data import NATIVE_FOLDER, PINS, ROM_LINK
from sm_tools.shell.application.engine_runner import Selection, run_selection
from sm_tools.shell.application.io import ensure_directory, resolved
from sm_tools.shell.interfaces.ci.replay_data import current
from sm_tools.shell.interfaces.git import git
lazy from sm_tools.core.engine_runner import Receipt
lazy from sm_tools.shell.application.engine_runner import Job


@final
@record
class SourceIdentity:
    revision: str
    tree: str


def source_identity(root: Path) -> SourceIdentity | None:
    checkout = str(root)
    status = git(
        checkout,
        "status",
        "--porcelain=v1",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    )
    if (
        status.returncode
        or has_hidden_paths(checkout)
        or any(line[1:2] != " " for line in status.stdout.splitlines())
    ):
        return None
    head = git(checkout, "rev-parse", "HEAD")
    tree = git(checkout, "write-tree")
    if head.returncode or tree.returncode:
        return None
    return SourceIdentity(
        revision=head.stdout.strip(), tree=tree.stdout.strip()
    )


def has_hidden_paths(checkout: str) -> bool:
    found = git(checkout, "ls-files", "-v", "-z")
    return bool(found.returncode) or any(
        entry.startswith("S ") or entry[:1].islower()
        for entry in found.stdout.split("\0")
    )


def installed_inputs(
    root: Path,
    environment: OrderedMapping[str, str],
) -> OrderedMapping[str, str]:
    cache = environment.get("SM_CACHE")
    if not cache:
        return FrozenOrderedDict()
    install = resolved(root / cache).parent
    if current(install) is not None:
        return FrozenOrderedDict()
    rom = environment.get("SM_ROM")
    native = environment.get("SM_AUDIO_NATIVE")
    return FrozenOrderedDict.of_pairs(
        (key, pin)
        for key, pin, installed in (
            (
                "rom_sha256",
                PINS.rom,
                rom and resolved(root / rom) == resolved(install / ROM_LINK),
            ),
            (
                "asset_sha256",
                PINS.asset,
                native and resolved(root / native) == install / NATIVE_FOLDER,
            ),
        )
        if installed
    )


def pinned_playback(inputs: OrderedMapping[str, str]) -> bool:
    return (
        inputs.get("rom_sha256") == PINS.rom
        and inputs.get("asset_sha256") == PINS.asset
    )


def receipt_path(
    name: str,
    *,
    root: Path,
    environment: OrderedMapping[str, str],
) -> Path:
    folder = environment.get("SM_RUN_RECEIPTS") or "target/engine-runs"
    return root / (environment.get("SM_RUN_RECEIPT") or f"{folder}/{name}.toml")


def revision_of(root: Path) -> str:
    head = git(str(root), "rev-parse", "HEAD")
    head.check_returncode()
    return head.stdout.strip()


def execute(
    name: str,
    jobs: OrderedSequence[Job],
    *,
    root: Path,
    environment: OrderedMapping[str, str],
    inputs: OrderedMapping[str, str] | None = None,
) -> Receipt:
    pins = (
        inputs
        if inputs is not None
        else installed_inputs(root, environment=environment)
    )
    selection = Selection(
        revision=revision_of(root),
        name=name,
        inputs=pins,
        jobs=jobs,
    )
    return execute_selection(selection, root=root, environment=environment)


def execute_selection(
    selection: Selection,
    *,
    root: Path,
    environment: OrderedMapping[str, str],
) -> Receipt:
    output = receipt_path(selection.name, root=root, environment=environment)
    ensure_directory(output.parent)
    return run_selection(
        selection, output=output, log=print, environment=environment
    )
