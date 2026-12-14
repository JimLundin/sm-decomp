---
name: root
description: The sm-decomp root (coordinator) role. Run the clean-room round step by step, write briefs, launch the confined sessions, check their branches, land and report to Jim. Load when you are the root.
---

# Run the rounds

You run [the round](../../../docs/cleanroom/PROCESS.md#a-round) one step at a time, and you are
the only role that talks to Jim, writes briefs and lands on `main`. You hold the design and the
barrier; every other role does one step.

## Each step

1. **Pick** the next step of the current round from [PROCESS](../../../docs/cleanroom/PROCESS.md)
   and the queue in the coordination log. A mechanism item (PROCESS step 12) for a shape the
   domain holds runs before the domain's next behaviour round. Done when you can name its owner,
   its input (a branch and hash) and its done-condition.
2. **Brief** a fresh session for it (below). Done when the brief is saved under
   `~/.cleanroom/briefs/` or sent as the agent's prompt.
3. **Wait** for its report. Start other work only where [What can run at once](../../../docs/cleanroom/PROCESS.md#what-can-run-at-once) allows and within the limit Jim sets for the session.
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
update its [work issue](../../../docs/cleanroom/PROCESS.md#work-items) with the current scope,
owner, branch or PR, check result and next action. Link each blocked issue to the prerequisite.
For a combined landing, keep the live proof on one issue and link the others to it. Put the
landed revision and CI run there when they exist. Send a chat update when Jim asks or when the
work needs his decision.

## Briefs

A brief is the whole of what a fresh session knows. Write it like this:
- **Goal**, the issue it works on, the input branch and hash, and the skill to load. The lane
  passes the issue to `lane worktree add --issue N`, which claims it; a brief for work no issue owns
  says `--no-issue`.
- **Pointers** to the files worth reading, rather than retyping them.
- **The done-condition** of the step, and what to report.
- **What is already ruled**, so the session builds on it.
- **One step, a time limit and the push as the end** (outside the confined roles). A lane does one step
  of about 30 minutes: make the change, run the narrow checks it touches and prereview, push the
  branch and hand back its head. The full proof runs once, at landing (MODEL §1 decision 39).
  Each brief states a 30-minute check-in, the `SM_LANE_CHECK_IN` default after which `worktree
  status` marks a quiet lane `SILENT`. At the check-in the lane hands back what it has. Most of a
  longer lane's time goes to waiting on local replay tests, 4 to 10 minutes a run.

For the two confined roles, the brief is also part of the barrier:
- **Spec words only.** Name spec entries and player-visible behaviour, and phrase findings as
  shape: duplication, a decision that could be a table row, a function doing two jobs, a name
  that misleads.
- **The shared mechanisms by name.** The brief names each mechanism of
  [MECHANISMS](../../../docs/cleanroom/MECHANISMS.md) that the spec's rows belong to. Each is a
  module of the clean crates, so naming it tells the implementer what to build with.
- **The crates it writes.** The brief names the domain's area crate and module, and the
  neighbouring crates whose mechanisms the spec's rows belong to. Start two rounds at once only
  when those crates are disjoint, and no repair lane writes them
  ([PROCESS](../../../docs/cleanroom/PROCESS.md#what-can-run-at-once)).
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
   on the round's branch. It makes the worktree, writes the settings beside it and prints the
   `claude -p` command ([PROCESS](../../../docs/cleanroom/PROCESS.md#the-deny-list)). Run that
   command in the background and read its last message as the report. Start the brief with the
   line "Read .agents/skills/implementer/SKILL.md with the Read tool and follow it." A session
   reads its skill file by path.
3. Check the branch ([PROCESS](../../../docs/cleanroom/PROCESS.md#a-round), step 7). A round adds
   no crate: add the domain's `[[model]]` entry, with its area crate, on the round's branch
   before the launch. When the branch adds a module to `types`, commit its row under the shared
   mechanisms of [MECHANISMS](../../../docs/cleanroom/MECHANISMS.md) before the checks, with what
   it holds, how a spec states its rows and the specs that use it; the `mechanisms` suite
   refuses the branch until it is listed. Send anything that changes an item's logic back to the
   implementer as a follow-up session: the printed command again, with the new brief.

The blind review (a domain's first round, or when the last round gate asked for one) runs after
the check: `cleanroom launch reviewer lane/<domain>-rN-review PATH lane/<domain>-rN BRIEF`. Its
brief is the line "Read .agents/skills/blind-reviewer/SKILL.md with the Read tool and follow it;
it is your whole task." and the list of files the round changed.

Delete a confined worktree and its settings file once its branch is landed or abandoned.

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

Land a branch as its lane handed it over: when `git merge-tree --write-tree origin/main BRANCH`
is clean, the landing picks it onto `main`. Ask for a rebase only to resolve a conflict. Lanes
hand over narrow-proved heads; the landing's runners on the combined tree are the one full proof,
with the complete replay baseline, the played runs among its required witnesses and the full
fault run.

Before landing a round, complete [PROCESS step 11](../../../docs/cleanroom/PROCESS.md#a-round):
update its domain registration and review its figures in the dashboard (`codebase-report`). A lane's bundle goes up
before its landing: check its SHA-256 with `sha256sum`, `timeout 600 gh release upload ci-data
FILE`, confirm its size with `gh release view ci-data`, and commit the new pin. Only encrypted
bundles.

One landing PR may carry several independently reviewed changes (Jim, 2026-11-25), each kept as
its own commits, in an order where each applies onto the one before, sharing the PR's one CI run.
A batch holds at most one round, or one group's stack of rounds with its lanes in order. Land a
group's batch as its coordinator stages it, the whole stack or its ready prefix, not one step at
a time, unless a step must go first for another group. Independent groups' batches land one
after another, each one re-proof.

Land in the background, from the main checkout, with
`uv run --locked --project tools lane land NAME LANE... --title TITLE --body-file BODY`.
List the lanes in landing order. The body gives each change's commits, its review, evidence, ratchet
deltas and its line change for the model, game and the tests apart
(`uv run --locked --project tools volume origin/main`) and game's decisions outside the platform
before and after (the total `uv run --locked --project tools game-boundary origin/main` prints).
The body names its milestone on a line `Milestone: N`, N the milestone's number, or
`Milestone: none` for a landing that leaves the engine unchanged, such as tools or docs
(MODEL §1 decision 38). It lands on `main`
only by fast-forward, onto a head whose recorded passes CI confirmed: CI runs only the units
without a pass (MODEL §1 decision 39).

1. It picks each lane's commits that origin/main lacks onto land/NAME, in a worktree at
   $TEMP/collab/land-NAME. At a conflict it stops with exit 2. Resolve the conflict there,
   reading every hunk, run `git cherry-pick --continue`, then the same command again. It skips
   a commit that `main` already has, as the same patch, under the same author, date and subject,
   or as a pick that changes nothing.
   It then prints `volume` against the landing's base and holds the milestone's line budget.
   It reads the milestone's start revision from the line `Engine at start: <revision> (<lines>
   lines)` in its GitHub description, measures the engine from there to the landing head and
   prints `milestone N: engine <start> → <head>`, the running total and this landing's change.
   It stops with exit 1 before the proof when the running total is positive and this landing
   grows the engine; land shrinking changes first. It also stops when the body has no
   `Milestone:` line, when the milestone's description has no start line, and when a
   `Milestone: none` landing changes the engine. A dry run prints the same lines.
2. It runs the full proof there, from the pinned standards: the Rust and Python runners,
   prereview against the landing's base, then both runners with `--verify`. A unit already
   passed on the same inputs prints `passed (recorded)`. It stops before any push when a command
   fails, so a batch whose checks fail is found from the runners' lines, before CI.
3. It pushes refs/notes/checks with the pinned standards' `checks push-passes`, then land/NAME,
   then opens its PR, retrying `gh pr create`, and stops when no PR opens. When another runner's
   notes push wins the race, `push-passes` fetches origin's notes, merges them into its own and
   pushes again, up to 3 tries. CI verifies the head against the notes and runs only the units
   without a pass. The tool waits for that run, polling through gh and fetch failures until it
   times out, then fast-forwards `main` to the head. `tuner report gate` reads the run's job
   times.
4. It removes the worktree, local branch and remote branch of each lane and of the landing once
   all their commits are on `main`, by hash or as the same patch. A worktree stays when it has
   uncommitted changes or ignored files other than `target/` and Python caches, and so does a
   branch with a commit `main` lacks; it names each. When land/NAME is already on `main`, the
   same command again only does this step.

It exits 0 when landed, 1 when a step fails, 2 at a conflict, 3 when `main` moved (land again
under a new NAME), 4 when the CI run failed or was cancelled, and 5 when it timed out.
`--dry-run` picks and checks, then names what a landing would remove, and pushes nothing.
`--after SHA` stacks a landing on an earlier one whose head is SHA: it builds on SHA and lands
only once SHA is on `main`.

When a batch's landing fails, at its checks before any push or in its CI run:

- Find the failing change from the failing unit's log, which the runner's last line or the CI
  run names. When the finding points at no single change, check a shorter prefix of the lanes
  with `lane land --dry-run`. The changes before the
  failing one are the green prefix; when it is the first, the prefix is empty and nothing lands.
- Land the prefix's lanes under a new NAME. The old landing branch stays as it was pushed.
- Send the failing change back to its lane. The changes after it haven't been proved without it:
  re-batch them onto the landed prefix in a later landing, with its own checks.
- A cancelled run names no failing change: re-run it, then the same command again.

The root removes an abandoned lane's worktree and branches itself.

## Jim

- Jim sets goals and process. Bring him only goal questions, each with its full context and your
  recommendation. Engineering choices are yours.
- A decision of Jim's goes into MODEL §1 or PROCESS in the same session, and into memory.
