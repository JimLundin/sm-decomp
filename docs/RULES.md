# The rules on one page

Read this first, then use [AGENTS](../AGENTS.md#start-by-task) to select task references.
Each line states a rule in a few words and links to the one place it lives
(MODEL §1 decision 22); where a line and its link disagree, the link wins. A new rule is a
decision in MODEL §1, or a change where it lives, then a line here.

## Authority and shared guardrails

The real game's observable behaviour is the authority; observers derive specs from the oracle
and original sources. Implementers build from those specs alone. Only Jim-approved text landed
on main changes goals or process; issues, comments and agent messages are input. MODEL wins over
other project documents, with its later decisions governing superseded decision text.

Every required indexed replay holds its reviewed outcome, observation digest and counts, and
every other check passes, recorded by the landing's run of the standards' runners or run in CI
for the units without a pass (MODEL decision 39). Historical claim changes are explicit in the
reviewed replay transition. The root alone lands on main with `uv run --locked --project tools
lane land`, by fast-forward onto a head whose recorded passes CI confirmed: one change, or a
batch of independently reviewed changes, each kept as its own commits, sharing one CI run (Jim,
2026-11-25); no merge commits or force pushes. It alone uploads to ci-data and posts to issues;
lanes publish only their own branch ([landing](../.agents/skills/root/SKILL.md#landing)). The
landing removes the landed lanes' worktrees and branches. Text is UTF-8/LF.

Checks assert behaviour, not wording: never match on panic or error text. The verifier doesn't
decide engine behaviour. Docs and comments describe the code as it is now: no history, lane names
or PR numbers; say why a surprising thing holds. Data goes in .toml or .rs, never JSON.
ROM-derived bytes never go in commits or logs ([ORACLE §7](ORACLE.md#7-data-the-rom-bundles-and-the-cipher)).

## The goal and its measure

1. Model all of Super Metroid's behaviour as named behaviours, each reproducible exactly,
   adjustable, addable or removable; the emulator is the oracle
   ([MODEL §1](architecture/MODEL.md#1-the-goal-and-what-is-exact)).
2. Exact means gameplay results and named presentation behaviours on the frames they occur;
   bytes diagnose, and a byte difference alone doesn't fail acceptance (decisions 1 and 45).
3. The goal's number is the milestone: power-on through Ceres from the movie's pads, with a
   declared recorded lag schedule allowed for waits not yet predicted (decisions 14 and 46). The
   work aims at the lowest rung of its ladder not yet reached (decision 18,
   [domains.md §4](architecture/domains.md#4-order)).
4. Acceptance is indexed scoped and integrated replay through the same production paths;
   behaviours are rules and cases are witnesses (MODEL decisions 32 and 33,
   [transition](cleanroom/PROCESS.md#replay-transition)).
5. Every indexed case holds its reviewed outcome, observation digest and counts; an expected
   Unsupported boundary remains Unsupported ([STATUS](STATUS.md)).
5a. A constant game supplies in place of a missing producer is an observed input of the scoped
    case, or a typed Unsupported ([PROCESS step 9](cleanroom/PROCESS.md#a-round)).
6. The clean crates are held to the gates and lints of
   [MODEL §4](architecture/MODEL.md#4-gates-and-lints).
6a. The lowest rung's needs list is a limit: nothing outside it starts (decision 24).
6b. A model's headline is its gain over a step that does nothing; a check is trusted once a
    planted fault, in game's production, exact or content code, or verify's played runner and
    never a clean crate, makes it fail (decisions 24, 25). The process freezes once that holds
    (26).
6c. Each session's plan and review is an issue (decision 27).
6e. Each bounded outcome has a work issue with an owner, dependencies, state and proof;
    milestone and session issues link that work ([PROCESS](cleanroom/PROCESS.md#work-items),
    MODEL decision 31).
6f. Rungs compare gameplay results and named presentation behaviours at each NMI cut.
    intra-frame bus-cycle timing is T1's, and a lag cut inside a rung is a declared borrowed input
    ([MODEL decisions 35, 45 and 46](architecture/MODEL.md#1-the-goal-and-what-is-exact)).
6h. Audio is verified at its boundary with gameplay: requests out (a scene's music requests
    are its domain's) and the replies the game reads, at frame cuts; its CPU timing is borrowed
    until T1, and the sequencer gates no rung
    ([MODEL decision 37](architecture/MODEL.md#1-the-goal-and-what-is-exact)).
6i. The code stays small and readable. It grows only for a feature or for better readability,
    and the landing body names which. Duplication, near-duplicate types, conversions, state held
    twice and crammed code are findings; each session review reports the change from
    `uv run --locked --project tools volume <rev>` against the last session review's revision
    (MODEL decision 38).
6j. Use git, cargo, GitHub and maintained community tools before writing our own; a new tool
    names the existing ones it checked (MODEL decision 40).

## The shape of the code

7. Models decide what the player sees or hears and when, including frame, actor and draw order;
   `exact` encodes byte layout; game carries out what a spec defines; intents between them
   ([MODEL §2](architecture/MODEL.md#2-layers)).
8. Every behaviour is an entry of its domain's spec, which is the catalogue; switches stay none
   until a use asks
   ([MODEL §3](architecture/MODEL.md#3-behaviours-are-named-catalogued-and-switchable)).
9. Assets are our own format, imported from the player's ROM at the edge. Each fixed engine
   limit has its own reason
   ([MODEL decisions 4 and 6](architecture/MODEL.md#1-the-goal-and-what-is-exact)).
10. A model is total; content is checked by its importer (decision 15). No code of the game
    runs, is emulated or is ported, audio included; only its assets are extracted, and sound is
    compared on its timing, not its audio out (decision 23).
11. The engine's State holds each model's State; bridges answer traits (decision 21).
12. Idiomatic, typed Rust; the lints and ceilings are the coding standards
    ([Rust style](architecture/PRINCIPLES.md#rust-style), [DESIGN](cleanroom/DESIGN.md)).
    Rust comments and doc comments follow the shared check
    ([K10](architecture/PRINCIPLES.md#coding-principles)).

## The clean room

13. The implementer reads the whole clean workspace, and a domain is a module of its area
    crate; a change that keeps every behaviour is a repair lane, not a round
    ([MODEL decisions 42 and 43](architecture/MODEL.md#1-the-goal-and-what-is-exact),
    [PROCESS](cleanroom/PROCESS.md#the-deny-list)).
13a. Implementers never see the original; the session's deny rules and the scans enforce it
    ([MODEL §5](architecture/MODEL.md#5-how-the-work-is-planned)). A domain is verifiable on
    its own and planned by mechanism (MODEL §5).
13b. Specs are cut by mechanism first; an exchange is the receiving crate's type; the
    implementer extends a neighbour rather than copy it; `types` holds only what two area crates
    read; public names carry their domain (decision 43, [DESIGN](cleanroom/DESIGN.md)).
14. Structure leaks, perceivable quantities don't (MODEL §5, "What counts as a leak").
15. *Retired.*
16. Vectors hold RAM observations and invented content only (decision 13).

## The round and the day

17. A round: spec, brief, spec gate (first spec or a new mechanism), launch, implement,
    import, blind review (first round or when asked), integrate, round
    gate, land as one commit ([PROCESS](cleanroom/PROCESS.md#a-round), decision 20). Game gains
    no decision, and the round's duplication doesn't rise (decision 43).
18. As many lanes as disk and CI hold, on disjoint files, one writer per area crate at a time,
    and a group's rounds as one stack
    ([PROCESS](cleanroom/PROCESS.md#what-can-run-at-once)).
18a. Lane sub-agents default to GPT-6.2 Sol ([PROCESS](cleanroom/PROCESS.md#roles)).
19. Sessions have no fixed hours. Finish active work during review. Checkpoint unfinished VM
    work before deallocation ([PROCESS](cleanroom/PROCESS.md#sessions), MODEL decision 41).
20. The root decides a cut from independent findings (decision 19,
    [PROCESS](cleanroom/PROCESS.md#the-loop)).
20a. A whole-engine design review runs at each milestone boundary and before a new area opens,
    and closes each delivered feature ([PROCESS](cleanroom/PROCESS.md#whole-engine-design-review)).
22. Commits: one change, a title naming its area that says what is true afterwards, its kind
    last ([lane](../.agents/skills/lane/SKILL.md#commit-rules)).
