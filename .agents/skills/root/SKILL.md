---
name: root
description: The sm-decomp root (coordinator) role. Run the clean-room round step by step, write briefs, launch the confined sessions, check their branches, land and report to Jim. Load when you are the root.
---

# Run the rounds

You run [the round](../../../docs/behaviours/cleanroom/PROCESS.md#a-round) one step at a time, and
you are
the only role that talks to Jim, writes briefs and lands on `main`. You hold the design and the
barrier; every other role does one step.

## Each step

1. **Pick** the next step of the current round from
   [PROCESS](../../../docs/behaviours/cleanroom/PROCESS.md)
   and the queue in the coordination log. A mechanism item (PROCESS step 12) for a shape the
   domain holds runs before the domain's next behaviour round. Done when you can name its owner,
   its input (a branch and hash) and its done-condition.
2. **Brief** a fresh session for it (below). Done when the brief is saved under
   `~/.cleanroom/briefs/` or sent as the agent's prompt.
3. **Wait** for its report. Start other work only where
   [What can run at once](../../../docs/behaviours/cleanroom/PROCESS.md#what-can-run-at-once) allows
   and within the limit Jim sets for the session.
4. **Check** the report against the step's done-condition: open the branch and run the cheap
   checks yourself (scan, doc links, the vector count, the runners' lines). Done when every
   claim you relay comes from output you saw.
5. **Relay** to Jim: what the step found, what you decided, and what comes next. Lead with the
   ladder (the lowest rung's integrated proof and what it still needs) and the indexed cases'
   results, with scoped and whole-movie claims kept separate.
6. **Record** the step in the coordination log ($TEMP/collab/reviews/coord-log.md): heads,
   verdicts, and the queue so a fresh root can resume from the log alone. When another root takes over, point its [handoff](../handoff/SKILL.md)
   to that record and the first open action.

Jim follows the work on GitHub. When a round changes stage, a check blocks it, or a PR lands,
update its [work issue](../../../docs/behaviours/cleanroom/PROCESS.md#work-items) with the current
scope,
owner, branch or PR, check result and next action. Link each blocked issue to the prerequisite.
For a combined landing, keep the live proof on one issue and link the others to it. Put the
landed revision and CI run there when they exist. Send a chat update when Jim asks or when the
work needs his decision.

## Briefs

A brief is the whole of what a fresh session knows. Write it like this:
- **Goal**, the issue it works on, the input branch and hash, and the skill to load. The lane
  passes the issue to `lane worktree add --issue N`, which claims it; a brief for work no issue owns
  says `--no-issue`.
- **Pointers** to the [owning rules](../../../docs/behaviours/cleanroom/MODEL.md#where-a-rule-lives)
  and examples. Keep design approvals and the replacement inventory on the work issue.
  Give confined sessions only pointers they can read. Before landing, remove temporary
  markers for exchange types the receiving crates now supply.
- **The done-condition** of the step, and what to report.
- **What is already ruled**, so the session builds on it.
- **One step, a time limit and the push as the end** (outside the confined roles). A lane does one step
  of about 30 minutes: make the change, run the narrow checks it touches and prereview, push the
  branch and hand back its head. Hosted PR CI proves the combined head (MODEL §1 decision 39).
  Each brief states a 30-minute check-in, the `SM_LANE_CHECK_IN` default after which `worktree
  status` marks a quiet lane `SILENT`. At the check-in the lane hands back what it has. Most of a
  longer lane's time goes to waiting on local replay tests, 4 to 10 minutes a run.

For the two confined roles, the brief is also part of the barrier:
- **Spec words only.** Name spec entries and player-visible behaviour, and phrase findings as
  shape: duplication, a decision that could be a table row, a function doing two jobs, a name
  that misleads.
- **The shared mechanisms by name.** The brief names each mechanism of
  [MECHANISMS](../../../docs/behaviours/cleanroom/MECHANISMS.md) that the spec's rows belong to.
  Each is a
  module of the clean crates, so naming it tells the implementer what to build with.
- **The crates it writes.** The brief names the domain's area crate and module, and the
  neighbouring crates whose mechanisms the spec's rows belong to. Start two rounds at once only
  when those crates are disjoint, and no repair lane writes them
  ([PROCESS](../../../docs/behaviours/cleanroom/PROCESS.md#what-can-run-at-once)).
- **Shapes, not devices.** A shape item names what the code should express, and leaves how
  to the implementer. Before writing one, sort each thing it names into a **value** or a
  **decision**: a table or a record holds values; a decision stays in the code, written once with
  its reason. An item that asks for a mechanism can leave only a costly encoding under the checks
  DESIGN lists. The one that recurs: asking for a keyed shape to be built in a constant. A
  table's lookup is a trait method, which can't be `const`, so a constant set leaves only a
  positional array or a macro per set. Ask that the value be held, not when it is built. A
  table the compiler checks is one of DESIGN's table forms (an exhaustive `match` from each
  member to its value, or `enum_map!` rows), so a brief may ask that a table name each member
  once and leave the form to the implementer. When a
  gate names the way out of a trap ("constant rows, each naming its member"), the brief carries
  that shape; a release alone ("need not be a constant") leaves the costly encoding open. Before
  launch, the brief's gate works through each item under the checks.
- **Decide cuts after independent review** (PROCESS, "Cut rounds"; MODEL §1 decision 19).
  Send shape outcomes only.
- **A cut round asks for the outcome.** Each shape finding says what the code should have less of
  ("one decision per thing she meets", "the air's case decided once"), never the device that
  would get there ("a value decided before", "an enum of its cases", "no snapshot"). A named
  device is followed even where it costs more than what it replaces: two cut rounds grew this
  way. The round's largest lever, when a gate names one, leads the brief.
- **The shape to reach, not only what to remove.** Each outcome names the shape the code ends in
  and where each answer then lives ("a new file's supplies are the table's default; Inventory
  derives Default"). An outcome stated only as a removal ("no type that only carries a borrowed
  pace", "no second way in") was read as removing what the shape needed, twice.
- **What two blind reads name goes in.** An item named by two blind reads goes into the
  domain's next brief as an outcome, a zero-cost one (a rename, a wrong doc, an unreachable arm)
  included: nothing else carries those. An item one read names is optional.
- **Interface a brief adds is named.** An outcome that adds interface (a constructor, a
  `Default`, a new public type) says so in the brief, and you check the next blind read for
  it: a trap the new interface made shows there first.

## The confined sessions

From the main checkout, with the toolchain's bin directory on `PATH`:
1. Scan the brief with `cleanroom scan BRIEF`, and reword any `name` hit: it is usually an
   ordinary phrase that matches the lexicon.
2. `cleanroom launch implementer lane/<domain>-rN PATH BASE BRIEF`, BASE being the spec's commit
   on the round's branch. Choose the
   [launch provider](../../../docs/behaviours/cleanroom/PROCESS.md#launch-provider). Start its
   session in the background and read its last message as the report. Start the brief
   with the line "Read .agents/skills/implementer/SKILL.md and follow it." A session reads
   its skill file by path.
3. Check the branch ([PROCESS](../../../docs/behaviours/cleanroom/PROCESS.md#a-round), step 7). A
   round adds
   no crate: add the domain's `[[model]]` entry, with its area crate, on the round's branch
   before the launch. When the branch adds a module to `types`, commit its row under the shared
   mechanisms of [MECHANISMS](../../../docs/behaviours/cleanroom/MECHANISMS.md) before the checks,
   with what
   it holds, how a spec states its rows and the specs that use it; the `mechanisms` suite
   refuses the branch until it is listed. Send anything that changes an item's logic back to the
   implementer as a follow-up session in the same worktree with a new brief.

The blind review (a domain's first round, or when the last round gate asked for one) runs after
the check: `cleanroom launch reviewer lane/<domain>-rN-review PATH lane/<domain>-rN BRIEF`. Its
brief is the line "Read .agents/skills/blind-reviewer/SKILL.md and follow it. It is your whole
task." followed by the list of changed files the reviewer may read. For Claude Code, run
the affected crates' tests outside the session and include the test results and a diff limited
to the reviewer's material.

Delete a confined worktree once its branch is landed or abandoned. For a Claude Code
implementer, also delete the settings file beside its worktree.

## Lanes in flight

Run `uv run --locked --project tools lane worktree status` at least every 15 minutes while lanes
are in flight, and act on each `SILENT` row (a lane quiet past its check-in) and each `DIRTY` one
(work only its worktree holds: uncommitted files or commits origin lacks). Send a small gate
finding back to the lane that made the work, resumed briefly; re-read a wording-only fix to a
brief or spec yourself, and re-gate only a fix that changes a decision, an interface or a vector.
A spec gate's DESIGN DECISION is yours: rule on it in the coordination log or open a design issue.
The spec waits for that before the launch. Give the
turnaround (start to hand-off) of each completed step when you relay it. Name each agent by its role
and branch when you start it. After each landing run `lane worktree prune`.
`lane worktree add` refuses a lane the disk or the lane count can't hold. A group's coordinator
(PROCESS, *Roles*) stages its stack. Land it as one batch, its lanes in order.

## Landing

Check each lane's review and [focused checks](../lane/SKILL.md#prove-it) for the changed
behaviour and affected callers at its exact head. Use that head when
`git merge-tree --write-tree origin/main BRANCH` is clean. Ask for a rebase only to resolve
a conflict. Check any new interactions or conflict resolutions and their callers locally
before pushing. Leave the full proof to hosted PR CI (MODEL §1 decision 39).

Before landing a round, complete
[PROCESS step 11](../../../docs/behaviours/cleanroom/PROCESS.md#a-round):
update its domain registration and review its figures in the dashboard (`codebase-report`). A lane's bundle goes up
before its landing: check its SHA-256 with `sha256sum`, `timeout 600 gh release upload ci-data
FILE`, confirm its size with `gh release view ci-data`, and commit the new pin. Only encrypted
bundles.

One landing PR may carry several independently reviewed changes (Jim, 2026-11-25), each kept as
its own commits, in an order where each applies onto the one before, sharing the PR's one CI run.
A batch holds at most one round, or one group's stack of rounds with its lanes in order. Land a
group's batch as its coordinator stages it, the whole stack or its ready prefix, not one step at
a time, unless a step must go first for another group. Independent groups' batches land one
after another, each with its own PR CI run.

Land in the background, from the main checkout, with
`uv run --locked --project tools lane land NAME LANE... --title TITLE --body-file BODY`.
List the lanes in landing order. When two reviewed changes can land together, pass
both lane names to one invocation. Keep each change in its own commits and check
their combined head against the same base. Do not wait for an unfinished change
to fill a batch. The body gives each change's commits, its review, evidence, ratchet
deltas and its line change for the model, game and the tests apart
(`uv run --locked --project tools volume origin/main`) and game's decisions outside the platform
before and after (the total `uv run --locked --project tools game-boundary origin/main` prints).
The body records which milestone the work advances on a line `Milestone: N`, where N is the
milestone number. A landing without an associated milestone can use `Milestone: none`.
Line changes are informational (MODEL §1 decision 38).

1. It picks each lane's commits that origin/main lacks onto land/NAME, in a worktree at
   $TEMP/collab/land-NAME. At a conflict it stops with exit 2. Resolve the conflict there,
   reading every hunk, run `git cherry-pick --continue`, then the same command again. It skips
   a commit that `main` already has, as the same patch, under the same author, date and subject,
   or as a pick that changes nothing.
   It prints `volume` against the landing's base, including on a dry run.
2. It requires a clean checkout and runs `prereview` and `git diff --check` against
   the landing's base. Before publication it runs the replay job's source guards
   (`copies`, `literals`, `game-boundary` and `mechanisms`) against that same commit.
   A failed guard stops the push. It then pushes land/NAME and opens its PR.
   On the exact head of this same-repository PR, `checks` verifies matching source passes,
   runs missing checks and verifies the results. In parallel, `replay` runs `ci-steps required`
   for fresh guards, the indexed baseline, required witnesses, content and faults.
3. Before fast-forwarding `main`, confirm review clearance and recheck the PR head and
   current `main` base. Each workflow's newest run and latest attempt must match this PR,
   head and base. Require successful `checks` and `replay` on the head and a successful
   dashboard build and Rust comparison for the proposed merge. A missing, skipped, stale,
   failed or cancelled required job blocks landing. A fork's source-only run cannot qualify.
   If either revision changes, recheck the updated combination and its reviews.
   The push requires the verified base to be an ancestor of the exact head. Its explicit
   lease stops the push if `main` changes after the final fetch, even to another ancestor.
   The push workflow can reuse the matching PR proof while still running main-only steps.
4. It removes the worktree, local branch and remote branch of each lane and of the landing once
   all their commits are on `main`, by hash or as the same patch. A worktree stays when it has
   uncommitted changes or ignored files other than `target/` and Python caches, and so does a
   branch with a commit `main` lacks; it names each. When land/NAME is already on `main`, the
   same command again only does this step.

It exits 0 when landed, 1 when a step fails, 2 at a conflict, 3 when `main` moved (land again
under a new NAME), 4 when the CI run failed or was cancelled, and 5 when it timed out.
For a full local diagnostic only, use `lane land NAME LANE... --dry-run`. It prepares
the landing, checks whitespace and prereview, and runs `ci-steps required` (including
the source guards) and `ci-steps checks --isolated`. It lists planned removals,
pushes nothing and cannot replace PR CI.
`--after SHA` builds on a queued predecessor. It waits for `main` to reach that SHA
before pushing the branch and opening the PR so CI records the correct base.

When a batch's landing fails, at its checks before any push or in its CI run:

- Read the failed unit's log and reproduce the failure with a focused check at the failed
  head before retrying. If the cause is unclear, test shorter prefixes to isolate it.
  Use the full local diagnostic only if needed. The changes before the failing one form
  the green prefix. If the first change fails, the prefix is empty and nothing lands.
- Land the prefix's lanes under a new NAME. The old landing branch stays as it was pushed.
- Send the failing change back to its lane. The changes after it haven't been proved without it:
  re-batch them onto the landed prefix in a later landing, with its own checks.
- For a cancellation, join a newer matching attempt if one exists. Otherwise rerun only
  if the PR head and base still match. Never rerun a superseded revision.

The root removes an abandoned lane's worktree and branches itself.

## Jim

- Jim sets goals and process. Bring him only goal questions, each with its full context and your
  recommendation. Engineering choices are yours.
- A decision of Jim's goes into MODEL §1 or PROCESS in the same session, and into memory.
