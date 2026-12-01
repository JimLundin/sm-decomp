import argparse
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Annotated, cast

import msgspec
from ordered import FrozenList

from sm_tools.ci.core.required_witnesses import (
    BUILD,
    DESCRIPTION,
    NAME,
    NAME_ERROR,
    TEST_HELP,
    available,
    build_failure,
    discovery_failure,
    inclusion,
    missing,
    passed,
    required,
    single_test,
    verdict_without_output,
)
from sm_tools.core.engine_runner import CargoTarget
from sm_tools.shell import process
from sm_tools.shell.engine_runner import (
    messages,
    reported_executable,
    workspace_packages,
)
from sm_tools.shell.repository_data import read

ROOT = Path(__file__).resolve().parents[5]
VERIFY = ROOT / "crates/verify"
MANIFEST = VERIFY / "required-witnesses.toml"


class Arguments(argparse.Namespace):
    test: str | None = None


def libtest(binary: str, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        (binary, *args),
        cwd=VERIFY,
        encoding="utf-8",
        errors="replace",
        capture_output=True,
        check=False,
    )


def witness_names(path: Path) -> FrozenList[str]:
    schema = cast(
        "type[dict[str, list[str]]]",
        Annotated[
            dict[
                str,
                Annotated[
                    list[
                        Annotated[
                            str, msgspec.Meta(pattern=rf"\A{NAME.pattern}\Z")
                        ]
                    ],
                    msgspec.Meta(min_length=1),
                ],
            ],
            msgspec.Meta(min_length=1),
        ],
    )
    groups = read(path, schema)
    try:
        return required(
            FrozenList(name for group in groups.values() for name in group)
        )
    except ValueError as error:
        message = f"{path}: {error}"
        raise ValueError(message) from error


def run(target: str) -> int:
    selected = bool(target)
    names = FrozenList((target,)) if selected else witness_names(MANIFEST)
    included = inclusion(selected=selected)
    built = subprocess.run(
        BUILD, cwd=ROOT, encoding="utf-8", stdout=subprocess.PIPE, check=False
    )
    if built.returncode:
        print(build_failure(built.returncode), file=sys.stderr)
        return 2
    packages = workspace_packages(ROOT)
    target_artifact = CargoTarget(packages[VERIFY], "verify", "lib", test=True)
    binary = str(
        reported_executable(ROOT, messages(built.stdout), target_artifact)
    )
    listing = libtest(binary, "--list", included)
    if listing.returncode:
        raise ValueError(discovery_failure(listing.returncode))
    absent = missing(names, available(listing.stdout), selected=selected)
    if absent:
        print("\n".join(absent), file=sys.stderr)
        return 4
    results: list[bool] = []

    def witness(name: str) -> subprocess.CompletedProcess[str]:
        return libtest(binary, *single_test(name, included))

    with ThreadPoolExecutor(os.process_cpu_count()) as pool:
        finished = pool.map(witness, names)
        for name, result in zip(names, finished, strict=True):
            done = verdict_without_output(
                name, result.returncode, result.stdout
            )
            print("\n".join(done.lines), flush=True)
            results.append(done.passed)
    print(passed(FrozenList(results), selected=selected))
    return 0 if all(results) else 5


def main() -> int:
    parser = argparse.ArgumentParser(description=DESCRIPTION)
    _ = parser.add_argument("test", nargs="?", help=TEST_HELP)
    target = parser.parse_args(namespace=Arguments()).test or ""
    if target and not NAME.fullmatch(target):
        parser.error(NAME_ERROR)
    try:
        return run(target)
    except (
        OSError,
        TypeError,
        ValueError,
        KeyError,
        process.CommandError,
    ) as error:
        print(f"INFRASTRUCTURE FAILURE: {error}", file=sys.stderr)
        return 3
