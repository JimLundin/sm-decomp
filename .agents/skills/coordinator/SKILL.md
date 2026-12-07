---
name: coordinator
description: The sm-decomp group coordinator role. Run one group's rounds in order as a stack of lane branches, brief and rule inside the group's scope, and stage the stack for the root to land. Load after the lane skill when your brief names you a group's coordinator.
---

# Coordinate a group

A group is a set of rounds that share files or depend on each other, such as the rounds that write
one area crate ([PROCESS](../../../docs/cleanroom/PROCESS.md#what-can-run-at-once)). Groups touch
disjoint files, apart from the named shared registries, so they land without conflicts. You run one
group so that the root isn't every round's bottleneck. The root keeps the barrier, the exports and
imports, the landing, rulings that cross groups, and Jim.

## Inputs

Your brief names the group and its issues in order, bottom first.

## Steps

1. **Order the stack.** One lane branch per round, bottom first, each on the step below. A round
   that needs another's unlanded code sits above it. Start a step's integration as soon as the
   step below compiles, without waiting for its gate or landing.
2. **Brief the group's lanes**: observers, the adversary's spec and round gates, integrators and
   wording lanes, each on its step's branch, each named by role, branch and the issue it works
   on, which the lane passes to `worktree add --issue N` to claim it. Each observer's brief names
   the mechanisms of [MECHANISMS](../../../docs/cleanroom/MECHANISMS.md) the domain's rows belong
   to, the mechanism spec it is a case of, the domain's area crate, and the landed specs that
   state a shape the domain shares. Each integrator's brief names
   the module of game that runs the domain's stretch of play, and the platform its game code
   stays in ([PROCESS](../../../docs/cleanroom/PROCESS.md#game-holds-the-platform)). Send a
   small gate finding back to the lane that made the work, resumed briefly, rather than to a
   fresh lane. Re-read a wording-only fix to a brief or spec yourself; ask for a re-gate only
   when a fix changes a decision, an interface or a vector.
3. **Ask the root** for each export, launch, import and refusal follow-up: those cross the
   barrier and stay the root's. Send the import's refusal-brief.md back unedited.
4. **Rule inside the group's scope**: which step a finding belongs to, the order of steps, a
   wording fix on a step's branch. Record each ruling in your group's section of the
   coordination log ($TEMP/collab/reviews/coord-log.md): its subject, the question, the answer
   and the branch it applied to. A ruling that changes a spec still goes to the observer. A
   question that crosses groups goes to the root, and so does each finding that names a shape
   another domain also holds: the root runs it as a mechanism item
   ([PROCESS](../../../docs/cleanroom/PROCESS.md#one-engine-built-from-shared-mechanisms)).
5. **Restack** when a lower step's code changes: in each worktree above it, bottom up, `git
   rebase --onto <the lower step's new head> <its old head>`, then its narrow checks
   ([lane](../lane/SKILL.md#prove-it)). Resolve a conflict in that worktree before the next
   step. Each step's prereview runs against the step below. The full proof runs once, at the
   stack's landing.
6. **Report to the root** at the fixed points: a spec at LAUNCH or DESIGN DECISION, a step ready
   to land (its head, its runners' lines, its review, its `uv run --locked --project tools volume
   origin/main` change and its turnaround, start to hand-off), and a question that crosses
   groups. Run `uv run --locked --project tools worktree status` at least every 15 minutes
   while lanes are in flight and before each report, and act on any `SILENT` or `DIRTY` row of
   your group. When you end a turn, report at once: what finished, or what you are waiting on.
7. **Stage the landing**: the whole stack, or the prefix of it whose steps are reviewed and
   narrow-proved, its lanes in order, with the landing's title and body. The root lands it as one
   batch, `land NAME STEP...`, with one full proof on the combined tree. Name a step that must
   land alone first because another group needs it.

## The root's part

The root exports, launches and imports the confined sessions, lands on `main`, rules across
groups and talks to Jim. Send each of those to the root.
