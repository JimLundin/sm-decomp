---
name: lane
description: Set up, prove and hand off a repository lane in sm-decomp.
---

## Set up

Use the branch, base and issue in the brief. The lane command claims the issue and creates a
worktree with the pinned standards and available seed build. Use `--no-issue` for unowned work.

```sh
git fetch -q origin
uv run --locked --project tools lane worktree add BRANCH PATH BASE --issue N
uv run --locked --project tools lane worktree status
```

Resolve a failed claim using the printed reason. Report an open blocker to the root.
Check the starting commit and clean status. Follow the assigned [task route](../../../AGENTS.md).

## Commit rules

Keep one coherent change per commit. Start its title with the area and what changed, ending
with `[exact]` or `(behaviour: WHAT)`. Use UTF-8 and LF. Store structured data as TOML or Rust.
Keep ROM-derived data out of commits, reports and logs. Fix differences from the original or
record them in the affected domain's [research notes](../../../docs/behaviours/research/README.md).

## Prove it

Run `uv run --locked --project tools prereview BASE` against the assigned base. Test the
changed behaviour and affected callers locally, including across crates or tools. Run the
relevant formatting, lint and role checks. Use `uv run --locked --project tools ci-steps part
PART` when the change needs checks for a whole part (`.`, `tools` or `dashboard`).

- Run affected crate tests, indexed replay cases and required witnesses by exact name. Changes
  to game or shared clean types also run `game-boundary BASE` and `mechanisms BASE`.
- Run `run case ID` or `run witnesses NAME` through the tools project. For hosted fixtures,
  dispatch CI on your branch with `target=ID` and retain the run ID. An expected Unsupported
  result must hold its reviewed boundary. Record outcomes, counts and the first differing cut.
- A new check must detect a planted fault. Revert the fault. Reproduce a failure at the same
  row, frame and field before attempting a second fix. Check the adapter before sending a
  spec gap to the observer or a model change to a confined implementer.
- Review design changes with `design BASE`. Report informational engine line changes with
  `volume BASE`. Record the tested head, checks and results for review. Leave the full
  combined proof to [hosted PR CI](../root/SKILL.md#landing).

## Guardrails and traps

Push only your lane branch. The root alone updates main, publishes landing branches, posts to
issues and uploads ci-data. Keep shared Git config and stashes alone. Rebase only to resolve
conflicts reported by `git merge-tree --write-tree origin/main HEAD`. Use explicit hashes.
Keep about 30 GB of disk free. Put TEMP on the worktree filesystem for seed hard links.
Use an independent build target per worktree. Remove only your own outputs and processes.

## Report and hand off

Report each batch of about five commits and the final branch, worktree, base and tested tip.
Give turnaround, commit titles, exact checks, relevant case results, faults, blockers and
outstanding decisions. Follow [handoff](../handoff/SKILL.md) when transferring or resuming.
The [root landing](../root/SKILL.md#landing) removes landed branches and worktrees.
