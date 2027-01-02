from json import dumps
from typing import Final

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.proof import CI, SUCCESS, Target

HEAD: Final = "a" * 40
BASE: Final = "b" * 40
LAND: Final = Target(
    repository="repo/name", head=HEAD, base=BASE, number=21, branch="lane"
)


def listing(
    *,
    workflow: str = CI,
    source: str = "repo/name",
    base: str = BASE,
    number: int = 21,
    attempt: int = 2,
) -> bytes:
    return dumps(
        FrozenOrderedDict.of({
            "total_count": 1,
            "workflow_runs": (
                FrozenOrderedDict.of({
                    "id": 57,
                    "event": "pull_request",
                    "path": f".github/workflows/{workflow}",
                    "run_attempt": attempt,
                    "status": "completed",
                    "conclusion": SUCCESS,
                    "repository": FrozenOrderedDict.of({
                        "id": 1,
                        "full_name": "repo/name",
                    }),
                    "head_repository": FrozenOrderedDict.of({
                        "id": 1,
                        "full_name": source,
                    }),
                    "head_branch": "lane",
                    "head_sha": HEAD,
                    "display_title": f"PR #{number} on main at {base}",
                    "pull_requests": FrozenList[int](),
                }),
            ),
        }),
        default=dict,
    ).encode()


def jobs(*names: str) -> bytes:
    return dumps(
        FrozenOrderedDict.of({
            "total_count": len(names),
            "jobs": FrozenList.of(
                FrozenOrderedDict.of({
                    "name": name,
                    "status": "completed",
                    "conclusion": SUCCESS,
                    "run_id": 57,
                    "run_attempt": 2,
                    "head_sha": HEAD,
                })
                for name in names
            ),
        }),
        default=dict,
    ).encode()


VALID: Final = listing()
REPORT: Final = "codebase-report / build"
FULL: Final = jobs("checks", "replay", REPORT)
