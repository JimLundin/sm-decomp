from pathlib import Path
from typing import Final
lazy from collections.abc import Mapping

from std.collections import FrozenList

from sm_tools.core.engine_runner import BuildContext, BuildRequest, CargoTarget
from sm_tools.shell.engine_runner import workspace_packages

VERIFY: Final = Path("crates/verify")


def cargo_command(environment: Mapping[str, str]) -> str:
    return environment.get("CARGO") or "cargo"


def replay_build(
    checkout: Path, *, package: str, environment: Mapping[str, str]
) -> FrozenList[BuildRequest]:
    if environment.get("SM_REPLAY_BIN"):
        return FrozenList()
    return FrozenList((
        BuildRequest(
            context=BuildContext(
                checkout=checkout,
                target_dir=Path(
                    environment.get("CARGO_TARGET_DIR") or "target"
                ),
                profile="verify",
                cargo=cargo_command(environment),
            ),
            target=CargoTarget(
                package_id=package, name="replay", kind="bin", test=False
            ),
        ),
    ))


def verify_package(checkout: Path, environment: Mapping[str, str]) -> str:
    directory = checkout / VERIFY
    packages = workspace_packages(checkout, cargo=cargo_command(environment))
    match packages.get(directory):
        case str() as package:
            return package
        case _:
            raise KeyError(directory)
