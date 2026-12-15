lazy from pathlib import Path

from std.collections import (
    FrozenOrderedDict,
    OrderedMapping,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.ci.core.replay_data import PINS, ROM_LINK
from sm_tools.ci.shell.replay_data import current
from sm_tools.shell.engine_runner import Job, Selection, run_selection
from sm_tools.shell.git import git
lazy from sm_tools.core.engine_runner import Receipt


def installed_inputs(
    root: Path, environment: ReadableMapping[str, str]
) -> OrderedMapping[str, str]:
    cache = environment.get("SM_CACHE")
    if not cache:
        return FrozenOrderedDict()
    install = (root / cache).resolve().parent
    if current(install) is not None:
        return FrozenOrderedDict()
    rom = environment.get("SM_ROM")
    native = environment.get("SM_AUDIO_NATIVE")
    return FrozenOrderedDict(
        (key, pin)
        for key, pin, installed in (
            (
                "rom_sha256",
                PINS.rom,
                rom
                and (root / rom).resolve() == (install / ROM_LINK).resolve(),
            ),
            (
                "asset_sha256",
                PINS.asset,
                native and (root / native).resolve() == install / "native",
            ),
        )
        if installed
    )


def execute(
    name: str,
    jobs: ReadableSequence[Job],
    *,
    root: Path,
    environment: ReadableMapping[str, str],
    inputs: ReadableMapping[str, str] | None = None,
) -> Receipt:
    receipt = environment.get("SM_RUN_RECEIPT")
    folder = root / (environment.get("SM_RUN_RECEIPTS") or "target/engine-runs")
    output = root / receipt if receipt else folder / f"{name}.toml"
    output.parent.mkdir(parents=True, exist_ok=True)
    head = git(str(root), "rev-parse", "HEAD")
    head.check_returncode()
    pins = (
        inputs
        if inputs is not None
        else installed_inputs(root, environment=environment)
    )
    selection = Selection(
        revision=head.stdout.strip(),
        name=name,
        inputs=pins,
        jobs=jobs,
    )
    return run_selection(
        selection, output=output, log=print, environment=environment
    )
