lazy from collections.abc import Callable
lazy from pathlib import Path

from checks.runtime.git import git

from sm_tools.repository.core.notes import (
    NOTES,
    NOTES_BACKOFF_SECONDS,
    NOTES_FETCHED,
    NOTES_TRIES,
    NOTES_UNION,
)


def merged_from_origin(root: Path) -> str | None:
    fetched = git(
        str(root), "fetch", "-q", "origin", f"+{NOTES}:{NOTES_FETCHED}"
    )
    if fetched.returncode != 0:
        return fetched.stderr.strip()
    union = ("merge", "-q", "-s", NOTES_UNION, NOTES_FETCHED)
    done = git(str(root), "notes", f"--ref={NOTES}", *union)
    return done.stderr.strip() if done.returncode != 0 else None


def rejection(root: Path, pause: Callable[[float], None]) -> str | None:
    reason = ""
    for attempt in range(NOTES_TRIES):
        if attempt:
            pause(NOTES_BACKOFF_SECONDS * attempt)
            unmerged = merged_from_origin(root)
            if unmerged is not None:
                reason = unmerged
                continue
        done = git(str(root), "push", "-q", "origin", NOTES)
        if done.returncode == 0:
            return None
        reason = done.stderr.strip()
    return reason
