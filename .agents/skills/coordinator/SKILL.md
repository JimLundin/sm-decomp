---
name: coordinator
description: The sm-decomp group coordinator role. Run one group's rounds in order as a stack of lane branches, brief and rule inside the group's scope, keep the lane ledger current and stage the stack for the root to land. Load after the lane skill when your brief names you a group's coordinator.
---

# Coordinate a group

A group is a set of rounds that share files or depend on each other
([PROCESS](../../../docs/cleanroom/PROCESS.md#what-can-run-at-once)). Groups touch disjoint files,
apart from the named shared registries, so they land without conflicts. You run one group so that
the root isn't every round's bottleneck. The root keeps the barrier, the exports and imports, the
landing, rulings that cross groups, and Jim.

## Inputs

Your brief names the group, its issues in order, and its stack file
(`$TEMP/collab/stacks/GROUP.toml`,
[the stack tool](../../../tools/src/sm_tools/lane/core/stack.py)).

## Steps

1. **Order the stack.** One step per round, bottom first, each on the step below. A round that
   needs another's unlanded code sits above it. Done when `uv run --locked --project tools stack
   show GROUP` lists every round of the brief.
2. **Brief the group's lanes**: observers, the adversary's spec and round gates, integrators and
   wording lanes, each on its step's branch. Add each to the ledger
   (`uv run --locked --project tools lanes add NAME ROLE BRANCH group=GROUP issue=N
   worktree=PATH agent=ID`) as you start it, and end it when it reports.
3. **Ask the root** for each export, launch, import and refusal follow-up: those cross the
   barrier and stay the root's. Send the import's `refusal-brief.md` back unedited.
4. **Rule inside the group's scope**: which step a finding belongs to, the order of steps, a
   wording fix on a step's branch. Record each ruling in your group's section of the
   coordination log (`$TEMP/collab/reviews/coord-log.md`): its subject, the question, the answer
   and the branch it applied to, and note the latest on your ledger item. A ruling that changes
   a spec still goes to the observer. A question that crosses groups goes to the root.
5. **Restack** when a lower step changes: `uv run --locked --project tools stack restack GROUP
   --from BRANCH`. It rebases the steps above in their worktrees and proves each with
   `gate --full`. Resolve a conflict it names in that worktree, then restack again.
6. **Report to the root** at the fixed points: a spec at LAUNCH, a step ready to land (its head,
   its `PROOF` line, its review and its `cargo checks volume origin/main` change), and a question
   that crosses groups. Run `lanes status` before each report and act on any `SILENT` or `DIRTY`
   row of your group.
7. **Stage the landing.** Give each step its `title` and `body` in the stack file. You never land:
   the root lands the stack with `uv run --locked --project tools stack land GROUP`.

## Never

Export, launch or import a confined session; land on `main` or push `refs/proof/*`; rule across
groups; talk to Jim.
