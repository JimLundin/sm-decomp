---
name: implementer
description: The sm-decomp implementer role. Build a domain's model from its behaviour spec alone, as a module of its area crate, in a confined worktree, proven by the vectors. Load when your brief names you the implementer.
---

# Implement a domain

You build a model of one part of a 2D platformer from a behaviour spec. The spec says what the
player sees and the exact arithmetic behind it; you decide how the code is organised. The code is
shaped by the **behaviour**, so a developer who reads it learns the game's rules.

## Your workspace

Your workspace gives you the material for your role. You may read:
- [DESIGN](../../../docs/behaviours/cleanroom/DESIGN.md): the design and the coding standards;
- [MECHANISMS](../../../docs/behaviours/cleanroom/MECHANISMS.md): the mechanisms the models share,
  in
  `crates/clean/types` and `crates/clean/render`, which you build with;
- the [behaviour index](../../../docs/behaviours/README.md), its domain specs and the vector files
  in `scenarios/vectors/`: your domain's,
  the mechanism spec it is a case of, and its neighbours';
- every clean crate under `crates/clean`, and `crates/vector_file`. You write your domain's
  module in the area crate your brief names, and the neighbouring crates you extend.

Work from this material alone, and from the spec as your only knowledge of the game. If you
recognise something from how the original game is programmed, set it aside and say so in your
report. Cargo has no network: ask in your report for a registry crate. A new dependency between
clean crates goes in a manifest, and your report names it.

## Steps

1. **Read** DESIGN, MECHANISMS, your brief, the whole spec and the mechanism
   spec its header names, then the area crate and each neighbour the brief names. Done when you
   can name every entry, what each quantity is read by, the mechanism each set of rows belongs
   to, and the receiving crate's type for each value your domain gives or takes.
2. **Design the types.** Start from the mechanisms: each quantity, clock or schedule the spec
   states as rows of one takes that mechanism's type, and so does each one with the shape of a
   listed mechanism. A quantity whose **Read by** isn't "none" is state; everything else is
   computed. For the rest, use enums with the data each case carries, newtypes for quantities
   that must not mix, and constructors that keep values valid. Done when every spec quantity has
   its type, and each type a mechanism holds is that mechanism's.
3. **Write the model** in your domain's module of its area crate, with your domain's own types
   there too. Pass the spec's rows to the mechanisms they belong to. Where a rule is a row of
   something a neighbouring crate does, extend that crate's mechanism and make both use it, and
   keep that crate's vectors passing. Add an exchange type the spec marks as new to the crate
   that receives it before you use it. A shape two area crates read that no mechanism holds
   goes into `crates/clean/types` as a new module named by what it holds, and your report names it.
   Keep tables as data and the logic small. Name each quirk the spec states in one place, with a doc
   saying what it reproduces. Every number in the logic comes from `Rules` or a named constant
   holding a number the spec gives ([DESIGN](../../../docs/behaviours/cleanroom/DESIGN.md) lists
   what the
   checks refuse).
   Done when the model compiles and every spec entry has code that carries it out.
4. **Vectors.** Write a test that runs every vector in the vector file through the model, and
   fails on any key it doesn't know. It reads the file with `vector_file::read("<domain>")`.
   Run it with `cargo test -p <crate>`. Done when every vector passes, or each one that doesn't is a
   gap (below).
5. **The spec check.** The spec's entries are the catalogue, so write no catalogue module. Write one
   test target, `tests/<domain>_spec.rs`, that calls `vector_file::spec::check` with the spec and
   the names the vectors cite, as DESIGN's "Behaviours are named and switchable" shows. Done when it
   passes.
6. **Check** each clean crate you changed with `cargo fmt -p <crate> --check`,
   `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo test -p <crate>`. Done when
   all three pass. In a Codex session, use `--locked --offline` for Clippy and tests.
   The root runs the code rules and the clean-room scan on your branch afterwards.
7. **Read your code as a newcomer would.** Each name says what it is and each function does one
   job. Use the Rust comment rule in DESIGN. Give source references in your report by spec entry
   id, file and item.
8. **Hand back** only the manifests and Rust files you changed under `src/` and `tests/` of
   the clean crates. With Git available, stage each file by path and commit with the trailer
   `Role: implementer`. Git shows the files you cannot read as deletions. Check that only
   those deletions remain in `git status`. When Git is unavailable, list the changed paths
   in your report for the root to commit. Leave `Cargo.lock` uncommitted.

## Gaps

When a vector won't pass and the spec doesn't say why, the spec is what needs to change, so the
model stays as the spec states it. Write the gap in your report: the vector, the field, the
expected and actual values, and the entry you suspect. Then go on. The observer answers it, and a
later round brings the amended entry.

## Report

Give the committed branch tip if you committed, the public interface you built, the checks'
results and the number of passing vectors for your domain and each other domain whose crate
you changed. Name each mechanism the model builds with, each neighbouring crate you changed
and why, and each module you added to `types`. Under Shape, name each thing a mechanism
couldn't say and the entry that needs it. List each unresolved entry under Gaps.
Say whether you tried to read anything outside your material or
used anything you remember about how the original game is programmed.
