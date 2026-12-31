# The clean-room process

How one domain of the game goes from the original to a model on `main`. Each domain is rebuilt in
**rounds**: a spec, a model built from that spec alone as a module of its area crate, and proof
that the model matches the real game. This file is the single source of truth for the order of a
round, who does each step, and who sees what. The rules it relies on live elsewhere, and are
linked where they are used:
- [MODEL §1 decision 43](MODEL.md#1-the-goal-and-what-is-exact): the clean
  workspace, area crates, exchanges, mechanism-first specs and the per-round duplication rule;
- [MODEL §5](MODEL.md#5-how-the-work-is-planned): what a leak is, and the spec
  template;
- [DESIGN](DESIGN.md): the coding standards;
- [MECHANISMS](MECHANISMS.md): the mechanisms the models share, which every spec states its rows
  of and every implementer builds with;
- [MODEL §4](MODEL.md#4-gates-and-lints): the gates and
  lints the clean crates are held to.

## Repair lanes

A change to the clean crates that keeps every behaviour needs no round
([MODEL §1 decision 42](MODEL.md#1-the-goal-and-what-is-exact)). It runs as a
**repair lane**: one type for a concept two crates each define, a domain's State moved out of
`types`, two copies of a mechanism made one, modules or crates merged, a decision moved from game
into the clean crate that owns it. A change that needs a new spec entry, a changed vector or a
new rule is a round. A repair lane is an engineer lane under the
[lane](../../../.agents/skills/lane/SKILL.md) skill, and it:

- reads every clean crate, the specs and the vectors, and never the bank logs, the decode notes
  or verify's addresses;
- takes one finding: a mechanism written more than once, near-duplicate types, one domain's
  State held in `types`, crates that are one crate, or a decision game holds for a clean owner;
- builds to [DESIGN](DESIGN.md), and writes a shape two crates share once, in the crate that
  receives it or in `types`;
- changes no behaviour. Its proof is every clean crate's tests and vectors unchanged, the
  workspace building, and CI's replay holding each indexed case's outcome, digest and counts.
  A changed State encoding needs no regeneration; if only observation digests move, the lane
  repins the `id=hash` pairs CI's replay lists, in the same change;
- writes no area crate a round in flight writes;
- reports the code lines it removed from the clean crates and from game.

A repair that can't keep a vector or a replay digest has found a behaviour question. It stops,
and the question goes to Jim with the entry, the vector and both values.

## Replay transition


[MODEL §1 decisions 32 and 33](MODEL.md#1-the-goal-and-what-is-exact) are the
source of truth for indexed production replay and removal policy. Add or retire cases in
the replay index and update the reviewed baseline in the same change. Git history keeps the
former comparisons and the review records any loss of coverage.

A replacement of production or acceptance requires a bounded work plan and independent review of:

- the inventory of previous gameplay owners, their state and fallback routes, and the reviewed
  content, codec, exact encoding, scheduling and rendering services to retain;
- the indexed replay cases and their behaviour witnesses, declared scopes and dependency
  contracts, showing that scoped replay calls the same production model and adapter entries
  as integrated replay and carries owned State without oracle next-state feedback;
- the old-code-dependent results to retire, the independent records and witnesses to preserve,
  and replacement coverage for each retired claim, including cross-domain contracts;
- the proposed cutover of acceptance checks and ratchets, with explicit before/after claims and
  any coverage loss identified for review rather than hidden by deleting a check.

Current indexed requirements remain in force until an explicit replacement is reviewed and
landed. The change records which claims remain, which are replaced or retired and why,
and the measured replacement proof. Scoped cases
prove only their stated scope; full-engine and milestone claims still need integrated replay.
Vectors, unit tests and localisation checks remain useful development evidence. Required
missing behaviour is reported as `Unsupported`, so removing an old owner cannot silently turn
its responsibility into a successful no-op.

## Roles

Each role is its own session with its own skill, and is never combined with another role in one
session. Each session starts with a brief: a group's coordinator briefs its group's sessions, and
the root briefs the rest.

| Role | Does | Skill |
| --- | --- | --- |
| root | runs the rounds outside groups: briefs them and the coordinators, keeps one writer per area crate, launches the confined sessions, checks their branches, lands every change, reports to Jim | [root](../../../.agents/skills/root/SKILL.md) |
| coordinator | runs one group's rounds as a stack: briefs and rules inside the group, stages its stack for the root to land | [coordinator](../../../.agents/skills/coordinator/SKILL.md) |
| observer | reads the original; writes the mechanism spec before a domain's first spec, then the domain's spec naming the receiving crate's type for each exchange, the vectors, the decode notes and the reference model; answers gaps | [observer](../../../.agents/skills/observer/SKILL.md) |
| adversary | gates a spec before a round, on its leaks, its exchanges, its mechanism and its names, and a round before it lands | [adversary](../../../.agents/skills/adversary/SKILL.md) |
| implementer | builds the domain from the specs alone in its area crate, extending neighbouring clean crates where the rule is a row of theirs, with only the material in its column | [implementer](../../../.agents/skills/implementer/SKILL.md) |
| blind reviewer | reads the round's visible changes cold, including edits in neighbouring crates, and reviews them as code | [blind-reviewer](../../../.agents/skills/blind-reviewer/SKILL.md) |
| integrator | wires the model into the engine with wiring only, so game gains no decision; wires its indexed replay witnesses; deletes the old code | [integrator](../../../.agents/skills/integrator/SKILL.md) |
| engineer | changes tools, CI or docs outside a round, runs [repair lanes](#repair-lanes), maintains the implementer's development environment, or reviews an assigned architecture question | [engineering task routes](../../../AGENTS.md#start-by-task) |

**Groups** (Jim, 2026-11-29). A Feature's rounds that share files or depend on each other form
a group, and so do the rounds that write one area crate. Rounds in different groups touch
disjoint files, apart from the shared registries the
group plan names with their single writer per landing. Inside a group the rounds are one stack
of lane branches, each on the one below, so a shared file changes once per step. A step starts
integrating on the step below as soon as that step compiles, without waiting for its gate or
landing. When a lower step's code changes, each step above it rebases onto it (`git rebase
--onto`) and runs its narrow checks again. The coordinator stages the whole stack, or its ready
prefix, and the root lands it bottom-up as one batch, its lanes in order (`lane land NAME STEP...`),
with one PR CI run. A single step lands alone only when another group needs it first.
Independent groups' batches land in order, each with its own PR CI run. A coordinator runs each
group and records its rulings in the group's section of the coordination log; the root keeps the
barrier, launches the confined sessions, lands every stack, and rules across groups.

Every role except the confined two (implementer, blind reviewer) also follows the
[lane](../../../.agents/skills/lane/SKILL.md) skill for its worktree, commits, proof and report.

The implementer can't configure its own environment, so the engineer maintains it. That
includes making logic-free, mechanical edits to clean crates: manifests, lint configuration,
test harness plumbing, crate attributes and comment removal that preserves the approved
links to specs. These edits land in an ordinary engineer lane. A change that reshapes a
model's logic, State or Rules and keeps every behaviour is a [repair lane](#repair-lanes).
A change to behaviour, or to what a vector test asserts, goes through a round.

Use `gpt-6.2-sol` for lane sub-agents unless Jim selects another model for the task.

## Who sees what

The **barrier** is the reason the clean room exists: the model is shaped by what a player sees, not
by the original's code. The implementer and blind reviewer run in confined sessions. Each sees
only the material in its column. Every other role works in the repository.

| Material | observer | adversary | implementer | blind reviewer | integrator | root |
| --- | :-: | :-: | :-: | :-: | :-: | :-: |
| the original (bank logs, ROM, records, decode notes, gap notes, `verify`'s addresses) | yes | yes | - | - | yes | yes |
| every behaviour spec | yes | yes | yes | - | yes | yes |
| every vector file | yes | yes | yes | yes | yes | yes |
| every clean crate's code and tests | after the check | yes | writes them | yes | yes | yes |
| `game`, `data`, `import` and the old engine code | yes | yes | - | - | wires and deletes | yes |

The implementer's material states coding standards only, and feedback carries concrete shape
findings from review.

### The deny list

[confined.toml](../../../tools/cleanroom/confined.toml) lists the paths each confined role may not
read. The implementer reads the clean crates, `vector_file`, the vector files, the behaviour specs
and their [index](../README.md), DESIGN, MECHANISMS and its own skill. Both roles are
denied the entire [research tree](../research/README.md), including gap notes,
decode notes, surveys and source files. The
blind reviewer reads the same crates and vector files and its own skill, and no spec or design
document. Both read the manifests, `Cargo.lock` and the toolchain, lint and format configuration,
which cargo reads.

For a Claude Code implementer, `cleanroom launch` writes the worktree's settings beside it
with the suffix .settings.json and makes each path a `Read` deny rule in those settings.
Claude Code applies each rule to its file tools. The settings enable the Bash sandbox, which
enforces the same paths on every command and its child processes. The settings also block reads
outside the worktree, so the main checkout and other lanes stay unread, refuse unsandboxed
commands, remove WebFetch and WebSearch, and deny the git commands that print history, such as
`git show` and `git log`. Git sees each hidden file as deleted, so the settings also deny `git add
-A` and `git commit -a`; a session stages its files by path.

The root runs the round's code checks outside the session on the lane branch (step 7).

### Launch provider

Omitting `--provider` selects Claude Code. The standard Claude Code implementer command
creates the worktree and prints the command the root runs on the brief using its usual
Claude Code configuration. The Claude Code reviewer uses the guarded launcher below.

The confined Codex launcher requests `gpt-6.3-astra` for both roles. It runs a separate
Codex CLI process so each role sees only its permitted files. If the provider cannot
serve that model, stop and report the failure.

For Codex, create the linked lane worktree first with
`lane worktree add BRANCH PATH BASE --no-issue` or its issue-claim form. The lane branch
must be checked out at BASE with tracked and staged files clean. The Claude Code reviewer
launch creates the lane worktree if needed. Run the corresponding preflight from the main
checkout:

```text
cleanroom launch reviewer BRANCH PATH BASE BRIEF
cleanroom launch --provider codex implementer BRANCH PATH BASE BRIEF --write-crate crates/clean/NAME
cleanroom launch --provider codex reviewer BRANCH PATH BASE BRIEF
```

Repeat `--write-crate crates/clean/NAME` for each assigned Codex implementer crate.
Both preflights require bubblewrap and the local Rust toolchain and Cargo registry
cache used by the sandbox. Codex requires CLI 0.180.0 with its matching
`codex-code-mode-host` executable beside the native Codex binary. The launcher mounts
that helper read-only. Claude Code review requires the native CLI 2.1.357.

Use the same branch, base, role and brief for preflight and launch. Preflight selects
the role's readable and writable paths and runs synthetic sandbox checks. On success,
it prints the operator command ending in `--run`. Run that command from the main
checkout with a dedicated credential and its trusted HTTPS API base URL supplied together
in the operator's environment:

- Codex uses `SM_CLEANROOM_OPENAI_API_KEY` and `SM_CLEANROOM_OPENAI_BASE_URL`.
  The launcher selects a Responses provider for that URL and gives the client the
  key through its environment. The configuration names the variable. It contains
  no key, and model commands inherit neither the key nor the endpoint.
- Claude Code review uses `SM_CLEANROOM_ANTHROPIC_BASE_URL` with exactly one of
  `SM_CLEANROOM_ANTHROPIC_API_KEY` or `SM_CLEANROOM_ANTHROPIC_AUTH_TOKEN`. Both modes
  require Linux x86_64, Landlock ABI 1 or later and bubblewrap. Both use restricted
  startup with Read, Grep and Glob. The launcher disables tool discovery and background
  activity and blocks access to process files. Preflight verifies these file restrictions
  and checks that the client recognizes each credential type using synthetic inputs.
  The launcher stops if any check fails.

Set the base URL authorized for the credential. The guarded launcher stops before opening
a provider session if the credential or base URL is missing, the base URL is invalid, or
both Claude Code credential variables are nonempty. Use an HTTPS hostname
with an optional API path. The launcher rejects custom ports, user information, queries
and fragments. It isolates the provider from ambient credentials, routing and proxy
settings. Preflight uses synthetic data and requires no live credentials. The launcher
repeats the checks before sending the brief on standard input. Read the session's final
response as the report.

The Codex session has no Git metadata. It can write the named crates' manifests, source
and tests in the lane worktree. New source and test files go in existing granted directories.
Both reviewer projections mount source read-only and omit Git metadata. A Codex reviewer can
run tests with private build and temporary output. Use `cargo test --locked --offline` in
a Codex session. A Claude Code reviewer uses Read, Grep and Glob. The root supplies a
clean-only diff and test results in the approved brief. The reviewer reads the current
source and vectors and gives its report on standard output. Temporary session state and
test outputs are removed on exit. The root checks the lane and records Codex implementer
changes in step 7.

Before using one of these launch paths for a round, test the authenticated launcher with
a synthetic brief for that provider and role. Check that the authenticated provider starts
with the intended tools and configuration. Exercise allowed operations and verify denied
reads and writes through agent tools and available subprocesses. Include synthetic canaries
outside the worktree and in Git history. Check that the reviewer can use the test results
and report without changing source, and that the root can record an implementer's allowed
changes. Record the CLI version, launcher revision, provider, role, authentication mode
and result. A local synthetic API can verify the protocol and tool policy. Only an
authorized live test can establish that the provider accepts the route.

## One engine, built from shared mechanisms

Each round builds one domain, and every domain is part of one engine. Each role works from the
engine's shared parts, so the tenth domain of a shape adds rows, not a tenth copy:

- **The mechanisms the models share** are listed in [MECHANISMS](MECHANISMS.md), each a module of
  `crates/clean/types` or `crates/clean/render`. The observer states a domain's quantities, clocks
  and schedules as rows of a listed mechanism wherever one has their shape, and names the
  mechanisms in the spec's header. The implementer reads the list and builds with those mechanisms.
- **Specs are cut by mechanism first.** A domain that is a case of a larger mechanism (the room
  loader, the draw list, the music request, the actor) has that mechanism's spec before its own
  first spec. The mechanism spec names the area crate that owns the mechanism, and the domain's
  spec states its rows. A shape two domains share that no mechanism holds becomes a mechanism
  item: its spec first, then a round in the crate that owns it, or a repair lane when moving the
  copies together keeps every behaviour. The `mechanisms` suite holds the list to the modules
  of `types` and `render`, and the domain modules of `types` only shrink.
- **An exchange has one type, the receiver's.** A request, offer, report or event one domain
  gives another is the receiving crate's type, and a reply is the type of the crate that receives
  its request, or `types` where that would make the two crates depend on each other. The
  spec names it by its path; the round that first needs one adds it to the receiving crate
  before it uses it.
- **The engine's design doc** in `docs/architecture` names the engine's parts and seams. The
  spec gate checks a spec's fit against it and against the mechanisms.

### Game holds the platform

`crates/game` holds four kinds of code: the content loader, the loop runner over the clean
schedule, the encoders and the outputs. Every rule of what the player sees or hears, and when,
comes from a clean model, the order of a frame and the sequence of scenes included. The
integrator writes game code only of those four kinds. Where a model's output or a schedule row
the wiring needs is missing, the integration returns a typed Unsupported and reports a finding,
which goes back to a clean round through the observer. The `game-boundary` suite refuses a
module added to game outside the platform and a decision added to a module outside it. Its
ledger, `tools/ledgers/game_boundary.toml`, counts the decisions of each module there today. A
change that adds decisions rewrites the ledger in the same commit, so the rise is reviewed in its
diff; it is taken only when the code is better for it.

## A round

Each step names its owner, what it waits for, and its done-condition.

```
1 spec ─ 2 brief ─ 3 spec gate ─ 4 hold spec ─ 5 launch ─ 6 implement ─ 7 check ──┬─ 8 blind review ─┬─ 10 round gate ─ 11 land ─ 12 queue
                                                                                  └─ 9 integrate ────┘
```

1. **Spec** (observer). Done when:
   - where the domain is a case of a mechanism (the room loader, the draw list, the music
     request, the actor), that mechanism's spec exists, on `main` or on the round's branch below
     the domain's spec, and names its area crate;
   - the [owning spec](MODEL.md#where-a-rule-lives) states its rules in arm form and
     links to the owners of shared rules. Its header names the
     mechanisms of [MECHANISMS](MECHANISMS.md) its rows belong to, and each quantity, clock or
     schedule that a listed mechanism, a mechanism spec or a landed spec already has is stated
     as rows of it;
   - its header names each type the domain gives to or takes from another domain by its path in
     the receiving crate, and marks each one the round must add there first;
   - `scenarios/vectors/<domain>.toml` holds recorded and constructed vectors;
   - each entry whose switch is `Parameter` has at least one vector at a value other than the
     reference one: a vector that names the entry and overrides the reference rules (the
     vector's `rules` table), so adjusting the behaviour is proven, not assumed.
     The `adjusted-missing` suite holds every domain to this rule, through
     `uv run --locked --project tools adjusted-vectors-run --missing`.
     Once the model exists, `uv run --locked --project tools run vectors` checks that each
     such vector depends on its rules. It builds the vector test once and passes each probe
     to that test through `SM_VECTOR_FILE`;
   - the restricted decode notes hold sources and the harness note. The work issue
     identifies replaced code and any design approvals. The clean spec links to examples
     and states the limits of their proof without depending on these records.
   - the observer's reference model agrees with every vector;
   - `cleanroom scan` finds 0 on the spec and vectors;
   - the doc links pass.
2. **Brief** (root), after 1. Done when the brief:
   - names only spec entries and shape findings;
   - names the domain's area crate and module, and the neighbouring crates whose mechanisms the
     spec's rows belong to;
   - names what the round deletes: for a new mechanism, the copies it replaces and roughly their
     lines (MODEL §1 decision 38);
   - passes `cleanroom scan`.
3. **Spec gate** (adversary), after 1 and 2, on a domain's first spec and on a spec delta that
   adds a mechanism (a new table, interpreter or kind of state) or crosses into another domain
   (MODEL §1 decision 20). It gates the spec and the brief together, checks that each entry and
   type is a game concept or a rule rather than a machine resource or a routine's step (decision
   44), and checks its design fit,
   the mechanism its quantities and schedules are rows of. That is a landed mechanism of
   [MECHANISMS](MECHANISMS.md), a mechanism spec or a planned one of
   [shared mechanisms](MECHANISMS.md). A spec with its own stage machine, fade, list
   interpreter, slot store, cue or bounded wait uses the shared mechanism unless the
   work issue links an approved design decision. A second sequence for something a mechanism spec
   covers gets REWORK. The gate also checks each exchange the header names is the receiving crate's
   type, not restated, and that the types the spec names follow decision 43's names and ranges.
   Done on a verdict of LAUNCH. DESIGN
   DECISION sends the spec to the root, who rules or opens a design issue before the launch.
   LAUNCH AFTER FIXES sends numbered findings to their owners (the observer for the spec, the
   root for the brief). The adversary re-gates the delta only when a fix changes a decision, an
   interface or a vector; the root or the coordinator re-reads a wording-only fix and launches.
   Any other amendment skips this step: its scans still pass before the launch, and the round
   gate (step 10) reviews the spec delta with the code.
4. **Hold the spec** (root). A round lands whole (step 11), so the spec stays on the
   round's branch, a new domain's first spec as much as an amendment, and the round's worktree
   starts from that branch's commit. An amendment couldn't land alone anyway: it changes what the
   landed model must do, so the model's own vector test fails on it until the round implements it.
5. **Launch** (root): from the main checkout, `cleanroom launch implementer lane/<domain>-rN
   PATH BASE BRIEF`, BASE being the spec's commit on the round's branch. Choose the
   [launch provider](#launch-provider) and start its session in the background.
   A new domain is named `<area>-<name>` with its area from `domains.toml`. It is a module of an
   existing area crate. The root adds its `[[model]]` entry with that `crate` on the round's
   branch before the launch.
   Done when the session reports.
6. **Implement** (implementer, confined), in the domain's module of its area crate. Where the
   spec's rule is a row of something a neighbouring crate does, the implementer extends that
   crate's mechanism and makes both use it; where the spec marks an exchange type to add, it
   adds it to the receiving crate first. Done when every vector of the domain passes or is
   listed as a gap, every vector of each other domain the round touched still passes,
   and `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
   `cargo test` pass on each clean crate it changed.
7. **Check** (root), on the lane branch. If the session had no Git access, inspect its
   changes and new files. Stage only the permitted paths and commit them with the
   `Role: implementer` trailer. Then check:
   - `git diff --name-only BASE..lane/<domain>-rN` names only manifests and Rust files under
     `src/` and `tests/` of existing clean crates, and each commit ends with `Role: implementer`;
   - `cleanroom check` passes: the code rules of [MODEL
     §4](MODEL.md#4-gates-and-lints) on every clean crate;
   - `cleanroom scan` finds nothing new in the files the branch changed;
   - `cargo clippy --all-targets -- -D warnings` passes on every clean crate.

   The root reviews the implementer's report under the [design rules](DESIGN.md), records
   approved links in the [mirror ledger](../../../tools/ledgers/mirrors.toml) and updates the
   specs' source references. A new dependency between clean crates gets its `deny.toml` rows,
   `Cargo.lock` and its row in
   [the dependency ledger](../../../tools/ledgers/crate-dependencies.toml) in the root's commit
   after the
   implementer's. When the spec has Parameter entries and the domain has no rule owners file in
   `tools/cleanroom/adjusted_rule_owners/`, the root commits one, with an owner for each rule.
   A finding goes back to the implementer as a follow-up session in the same worktree. Use
   the provider's session command with a new brief quoting each finding (file, line, the rule
   it breaks) in the coding standards' words. For a Codex follow-up, preflight again using the
   lane's current commit as BASE after recording the previous changes. Step 7 still checks
   the diff from the round's original base.
   A clippy failure is handled by its kind:
   - a **mechanical** fix (a parameter by value instead of by reference, a derive, `assert_eq!`
     for `assert!(a == b)`, an import path; no item's logic changed) is the root's own commit,
     titled `[exact]` and naming the lint it answers. The round gate checks it;
   - anything else goes back to this round's implementer;
   - an integrator never edits a clean crate. A fix it finds it needs is a finding for the root.
8. **Blind review** (blind reviewer, confined), after 7, on a domain's first round and when the
   last round gate asked for one (MODEL §1 decision 20). The root runs `cleanroom launch reviewer
   lane/<domain>-rN-review PATH lane/<domain>-rN BRIEF` using the
   [launch provider](#launch-provider) procedure.
   The brief lists every changed file the reviewer may read, including files in neighbouring
   crates. For a Claude Code reviewer, include a diff limited to its material and the results
   of the affected crates' tests. The reviewer reads those files
   as one change. Done on its report.
   The root compares the review's "what the code does" with the spec. If the
   reviewer misread the code, it needs to explain itself more clearly.
9. **Integrate** (integrator), after 7. Done when:
   - the engine runs the model through an adapter, which holds the model's State as the
     engine's, a plain value the one codec writes (MODEL §1 decisions 21 and 29); unavailable
     durable codecs are explicit, never partial saved state;
   - indexed cases compare the actual production entry with independent records, with carried
     State, declared observations and inputs, null evidence and available complete continuations;
   - the old code it replaces is deleted;
   - the game code it adds is platform code ([Game holds the platform](#game-holds-the-platform)),
     and `uv run --locked --project tools game-boundary origin/main` passes, so game gains no
     decision; it adds no `match` that converts one clean type into another, which no check counts
     yet and the round gate reads for;
   - the narrow checks pass at the head the integrator hands to the gate
     ([lane](../../../.agents/skills/lane/SKILL.md#prove-it)): the relevant part or checks,
     the affected crates' tests and replay cases, prereview, the required witnesses whose code
     reads a changed item, and the played runs or faults only when the change touches them.
     PR CI verifies the combined head (step 11);
   - the report gives `crates/game`'s net lines from `uv run --locked --project tools volume
     origin/main`, with a reason for each piece of wiring it adds, and names any conversion or
     second copy of state a shared type or a model output would remove (decision 38).

   Missing neighbours can be independently observed inputs of a scoped production case, with
   their ownership and timing explicitly unproved. Required missing integrated producers remain
   Unsupported and are named in the domain's gaps. Previous gameplay never supplies them. A
   constant that game supplies in place of a missing producer becomes an observed input of the
   scoped case, or a typed Unsupported (Jim, 2026-11-28).
10. **Round gate** (adversary), in two parts so that review stays off the critical path. Done on a
    verdict of MERGE.
    1. The spec-and-model part starts after step 7's check, alongside integration. It reads the spec
       delta, the model's leaks and shape, and the blind review when it ran.
    2. The integration part reads the integration's diff at the narrow-proved head the
       integrator reports.
    3. Together the two parts read the leaks, the spec delta when step 3 didn't gate it, replay
       provider independence, carried production State, case outcomes and first differences
       against `main`, and the blind review.
    4. Both parts review code for readability (decision 38). The model part reads each new type and
       step for a game concept or a rule, and gives a finding for one that mirrors a machine
       resource or a routine's steps (decision 44). It reads the model for
       duplication, near-duplicate types and code larger than an explicit form needs, and for a
       shape the [shared mechanisms](MECHANISMS.md) hold. The integration
       part reports `crates/game`'s net change and names each piece of wiring that a shared type
       or a model output would remove. The gate reports the round's net engine change from
       `uv run --locked --project tools volume origin/main` against the brief's estimate of what
       the round deletes. Code crammed to save lines is a readability finding.
    5. Duplication is measured on the round's whole diff against its base, and the round may
       not raise it (decision 43). The gate runs the Rust duplication check
       (`uv run --locked --project tools ci-steps duplication origin/main`), which must report no
       new clone;
       the `mechanisms` suite, whose domain modules of `types` only shrink; the `copies` suite,
       which refuses a
       block game copies from `verify` or `import`; and `uv run --locked --project tools
       game-boundary origin/main`, whose decisions only shrink. It reads the diff
       for what no check counts yet: two types with equal fields, a public name defined twice in
       `crates/clean`, a conversion between two clean types, and a module added to `types` that
       one area crate reads. Each is a finding, and so is a new rule that copies one a
       neighbour's mechanism already states.
    6. The gate says whether the next round needs a blind review.
    7. A finding that only corrects wording (stale docs, a gaps line, a ledger record's
       description, a missing limit) is fixed by the root on the landing branch. The adversary
       re-reads it in the same pass.
    8. A finding that changes what a spec rule says, a vector, the model or a replay outcome goes
       to its owner: the integrator for the replay provider and the adapter, the next round's
       queue for model shape and spec gaps. A small integration finding goes back to the same
       integrator lane, resumed briefly. The adversary re-reads the fix in the same pass, and
       re-gates only when the fix changes a decision, an interface or a vector.
    9. With the fixes in, the integrator runs the narrow checks the fixes touch and hands the
       head over.
11. **Land** (root): the spec, the implementer's commits and the integration of the round together,
    each as its own commits. On the round's branch the root moves a plan domain's `status` in
    [`docs/architecture/domains.toml`](../../architecture/domains.toml) when its work starts or
    ends.
    The integration carries `movie-progress.toml` for any run it moved. The root reviews those
    figures in the dashboard (`codebase-report`). The round then lands like any other branch
    ([landing](../../../.agents/skills/root/SKILL.md#landing)), handed over as it is unless
    `git merge-tree` finds a conflict with origin/main. Check any integration changes and their
    callers locally. Hosted PR CI supplies the full proof for the combined head
    ([decision 39](MODEL.md#1-the-goal-and-what-is-exact)). The reviewed baseline must hold
    every expected Unsupported boundary. Fast-forward only after review and matching CI pass.
    A landing that fails sends the failing change back
    ([root](../../../.agents/skills/root/SKILL.md#landing)). The landing body gives the round's line
    change for the model, game's wiring and the tests apart, and a line `Milestone: N` naming the
    milestone the round lands in. Report line changes for context (MODEL §1 decision 38).
    The nightly run checks for new Rust clones against origin/main. The adversary runs this
    check during integration.
12. **Queue** (root). Every gap goes to the observer, and every shape finding to the next brief.
    A finding that names a shape another domain also holds is a mechanism item: its mechanism
    spec, then a round in the area crate that owns the shape, or a repair lane when moving the
    copies together keeps every behaviour, before the next behaviour round of either domain. A
    new module of `types` or `render` is listed in [MECHANISMS](MECHANISMS.md).
    So does every item two blind reads name, a zero-cost one (a name, a wrong doc, an
    unreachable arm) included. The shape findings that remove code run as a cut round before the
    domain's next behaviour round, or the queue says why none is due (decision 19).
    The domain is done when its required indexed witnesses reach their declared ends, its
    required integration is proven, and the queue holds nothing that changes behaviour.

## What can run at once

**A manageable amount.** The root runs as many lanes at
once as the machine and CI hold: disk for each building lane's own `target/` (about 5 GB) with
room to spare, and GitHub's limit of 20 concurrent jobs. Each area crate, and `types`, has one
writer at a time: a round in flight writes its domain's area crate and the neighbours its brief
names, and rounds or repair lanes in flight at once write disjoint crates. Rounds that write one
area crate run as one group's stack, each on the step below. The root names each lane to Jim
when it starts, and reports its result when it ends. Within that limit, the dependencies below
decide what may overlap.

**A backlog item is always in flight** (Jim, 2026-11-24). Beside the rounds, at least one lane
works a backlog issue, one with no type, until none is left, and the items that shorten a
round's cycle time go first: the time from an issue's opening to its landing, most of which is
fix loops after reviews and waiting on a shared file, not CI. A standing backlog lane on
workflow cleanup and landing time runs beside the rounds at all times (Jim, 2026-11-25): it works
one item at a time, each on its own branch, and the root starts its next item as soon as one
lands. Each item lands with independent review, like other work.

**Parallel lanes don't share files.** Hand over a cleanly applicable branch as it is.
The root picks its commits onto the landing branch for PR CI (step 11). A lane rebases
only to resolve a conflict. Before a lane starts, its brief lists the files it will change.
Give shared files such as `tools/mutants.toml` one writer. The root collects other lanes'
entries at landing. Record scope in each replay case and review its baseline with the index.

Each owner's part of the played loop belongs to the lane that integrates that owner. The
loop's files take a few lines from each owner's lane: its State field, its faults and its call,
which goes where the clean schedule's row puts it. If no clean row gives the owner a place
in the frame, return a typed Unsupported and report it to the schedule's observer. The played tests'
shared fixture (production/played/tests.rs) takes
the field's starting value; each owner's tests are in its own module. The root resolves only
line conflicts at landing.
Independent lanes run side by side even when they touch a few of the same lines, such as a
workflow step or a manifest entry (Jim, 2026-11-28). Each lane's brief names what the others
touch, and the root resolves those conflicts at landing. A lane stacks on another's branch only
when it builds on that lane's unlanded code.

**Within a round:** steps 8 and 9 run together. Both need only step 7's check; the blind reviewer
writes nothing, and the integrator works outside the clean crates.

**Across rounds of one domain:** the observer answers round N's gaps (step 1 of round N+1) as
soon as step 6 reports them, alongside N's steps 7 to 10. Round N+1's worktree (step 5) starts from
N's model: from `main` once N lands, or from N's step branch after N's check when a group stacks
both.

**Across domains:**

| Role | Runs alongside another domain's | Constraint |
| --- | --- | --- |
| observer | any step | reads the original and writes its own domain's files |
| adversary | any step | one gate per subject |
| implementer | any step | the clean crates are shared: implementers in flight at once write disjoint crates, as their briefs name. A round whose implementer changed a crate another round in flight writes lands after that round, rebased onto it |
| blind reviewer | any step | none |
| integrator | integration or gate | both touch the engine and `crates/verify`: the landing picks the second onto the first, and the second rebases only at a conflict |
| engineer | any step | its files lie outside every running round; a repair lane writes no crate a round in flight writes |
| coordinator | another group's steps | its group's files; it briefs and rules inside its group and lands nothing |
| root | none | it alone launches the confined sessions and lands; one landing at a time, of one change, a batch of reviewed ones or one group's stack (or its ready prefix) |

A domain's spec can start before a domain it reads from has landed. Its own round then waits
until that domain has landed, so the interface it reads is fixed.

## Work items

The milestone issue is a Feature for its measured goal, and its sub-issues are its work in
dependency order. Before starting a lane or round, the root creates or selects an issue for one
bounded outcome and sets its parent with `gh issue edit N --parent P`. Its title says what
becomes possible, rather than naming only a domain, round number or role. A research or contract
issue may finish with reviewed evidence; an implementation issue finishes with the resulting
behavior and its proof. The issue body states which kind it is.

Each work issue contains:

- **Outcome and scope:** the concrete change, its current boundary and what remains outside it.
- **Owner and stage:** the responsible role, the active branch or PR when one exists, and the
  next action. At transfer the root updates these fields from the repository
  [handoff](../../../.agents/skills/handoff/SKILL.md).
- **Dependencies:** the specific input or decision each blocker must supply. A missing contract
  becomes a blocking issue before the lane broadens its scope.
- **Done when:** observable acceptance conditions and the required checks. State the expected
  change in the relevant boundary or comparison; if the work supplies a prerequisite without
  increasing played frames, say so.
- **Evidence:** the landed commit and PR for code, the reviewed result for research, applicable
  test/CI receipts, and actual versus intended results, including unchanged figures. For a
  delivered feature, link its [design review at a feature's end](#whole-engine-design-review).

A round's work issue names the domain's area crate and the mechanism spec it builds on. A
mechanism spec is a work issue of its own, a blocked-by link of each domain spec that states its
rows. A new domain's issue adds its `[[model]]` entry, with the area crate that holds it,
before the launch.

The issue type is its kind: Task for a work issue, Feature for a milestone or umbrella whose work
is its sub-issues, and Bug for a defect. An issue awaiting scope or priority has no type, and
`gh issue list --search no:type` lists them. Setting its type marks it scoped and ready, with
`gh issue edit N --type Task`. GitHub shows the rest of its state:

- **Blocked:** each prerequisite is a blocked-by link, set with `gh issue edit N --add-blocked-by M`
  or the issue's URL in another repository. GitHub shows the issue as blocked while any is open.
- **In progress:** the issue is assigned to its owner. Agents act as Jim's account and assign
  with `gh issue edit N --add-assignee @me`.
- **In review:** an open PR whose body says `Closes #N`, which GitHub links on the issue.
- **Done:** that PR's merge closes the issue. Close one by hand only when its acceptance evidence
  holds, with `gh issue close N --comment EVIDENCE`. Close superseded work as not planned with a
  link to its replacement: `gh issue close N --reason "not planned" --comment "Replaced by #M"`.

The [sm-decomp board](https://github.com/users/JimLundin/projects/1) shows each issue's Status.
The `home` CLI (`~/projects/home.toml`) manages it, run from `~/projects`. GitHub adds every new
issue as backlog, moves it to in-review when a PR links it, and to done when it closes. A lane
claims its issue as it starts: `uv run --locked --project tools lane worktree add <branch> <path>
<base> --issue N` runs `home issue move sm-decomp N status in-progress`, which home's flow refuses
while a blocker is open, then `home issue assign sm-decomp N`, and `lane worktree status` shows each
lane's issues. At each other state change, the agent moves the Status with `home issue move
sm-decomp N status S`: ready once the issue has a type, and in-progress when it is assigned
outside `lane worktree add`.

Update the body at ownership, scope or state changes rather than posting each tool action.

Keep the milestone's actual played-frame and stream figures visible: the fraction of closed
issues is not the fraction of the game reproduced. Session issues select work IDs, record
owner/stage and intended outcomes, and link the final results. A missed outcome names its cause
and next work item; it does not silently reset the same goal.

## Whole-engine design review

The engine grows as one game engine: each new screen, actor or weapon is rows of a shared
mechanism, not a bespoke copy. A whole-engine design review checks that it does. It reads the
whole engine, not one feature, in four areas:

- **the clean domains:** the specs and the clean crates, for shapes two domains each write;
- **game:** the production entries, the scenes, the frame loop and the encoders;
- **the asset pipeline:** `data` and `import`, against
  [asset types](../../../crates/data/src/assets);
- **the core:** `canonical`, the state and `app`.

**When.** At each milestone boundary, when a rung or the headline milestone is reached (MODEL §1
decisions 14 and 18), and before a new area opens, such as a new region's first round. The next
one runs before the first Zebes round.

**How.** The root pins one revision and gives each area its own fresh reviewer, under
[Who sees what](#who-sees-what). Each reviewer uses the home's `deepen` skill and the
project's [architecture review](../../../.agents/skills/architecture-review/SKILL.md), and writes
the area's review to `$TEMP/collab/reviews/design-review-<area>.md`: the area as it is, the
target, findings ranked by the lines they save, and a proposed issue for each with its outcome
and its proof. Each reviewer reads [shared mechanisms](MECHANISMS.md) first, so a
finding names the mechanism it extends or proposes a new one. Done when each area has its review.

**Its findings become issues.** The root files them under one umbrella Feature issue, as #1170
is for the first run, each a sub-issue with its blocked-by links.
- A finding that needs a design gets a proposal with its types and data model in code. Jim
  approves the proposal before any round builds it. The change that records his approval adds
  the proposed mechanism on its design issue until its module lands.
- A small finding, one lane's work with no design decision, such as dead code, a rename or one
  conversion, goes to the [standing backlog lane](#what-can-run-at-once).

**At a feature's end.** The review also closes every delivered feature, on the issue that owns
the whole feature, before it closes. The root pins the delivered commit and the acceptance
receipts and scopes the review to the feature, its callers and the responsibilities it touches.
The root traces the feature from a real caller through its owners and its proof with the
project's architecture review. A fresh reviewer gets the same revision, scope and evidence and
runs Matt Pocock's `improve-codebase-architecture` skill before the project's findings are
shared with it. The root compares the two reports on the feature issue: where they agree, what
either pass added, and how the source or trial resolves a disagreement. Each material finding
gets a disposition, an owner and a check that tells the options apart. When both passes keep the
existing design, the root records why and closes the review.

## Sessions

Sessions have no fixed hours (MODEL §1 decision 41). The root starts planned rounds and lanes
when their dependencies and the [lane limits](#what-can-run-at-once) allow. Each session has
three parts:

1. **Planning.** The root reads the last session's review, the dashboard's progress and the queue,
   chooses the session's rounds and lanes within the limits above, and writes the plan down before any lane
   starts, as a session issue selecting the bounded [work items](#work-items) (MODEL §1
   decisions 27 and 31). Work goes only to the lowest rung of the ladder
   not yet reached (decisions 18 and 24): the items it still needs, then the indexed replay cases' first
   differences on its rows. A round or lane outside the rung's needs list doesn't start; the
   planted faults and the gain over null (decisions 24 and 25) run alongside. A planted fault
   is killed when its case reports any difference or data failure or the replay crashes, and
   fails the check only when its case still passes. Its manifest entry names the case, never the
   cut or field where it is caught, so a fault that moves to another cut needs no change
   ([replay index](../../../scenarios/replay/index.toml)).
2. **Implementation.** Rounds and lanes run the plan, under the loop below.
3. **Review.** New scope stops in the last part of the session. The root completes the work already
   in flight under the rule below and writes the session's review on the plan's issue: what landed,
   the figures before and after, what the gates found, and what the next session should take up.
   Report the engine's change with `uv run --locked --project tools volume <rev>` against the
   last session review's revision: the engine's change, and `crates/game` and the clean crates
   before and after (decision 38).
   Update each selected work issue with its actual outcome, evidence and remaining dependency; the
   session review links those issues.

**Finish active work.** When the session review begins, finish every task or round already
started through implementation, corrections, required reviews and checks, passing CI, landing,
reporting and cleanup. Start any role sessions needed to finish that work. A new round or an
unrelated follow-up needs a session plan. The lane limits, clean-room roles, mandatory proof and
root-only landing apply throughout. An explicit stop or pause from Jim takes precedence. If an
external blocker interrupts work, record the unfinished work and the next step in a handoff.
Resume when the blocker clears.

Before the dev VM deallocates, save checkpoints and handoffs for work that needs to resume
when the VM is available.

## The loop

- **Cut rounds.** The root applies MODEL §1 decision 19 after independent review and records
  whether the expected improvement warrants a round with no new behaviour. The brief carries
  concrete shape findings. Findings that do not justify a cut
  accompany the domain's next behaviour round.

- A vector that won't pass, and that the spec doesn't explain, is a **gap**. The implementer
  records it, and the observer answers it in the spec. The model is never tuned to a record.
- A finding is fixed by its owner: the observer owns spec and vectors, the implementer the clean
  crates, the integrator the adapter and replay provider, the root briefs, landing and the
  mechanism items that cross domains.
