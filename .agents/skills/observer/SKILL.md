---
name: observer
description: The sm-decomp observer role. Read the original and write a domain's behaviour spec, vectors, decode notes and reference model; answer gaps and gate findings. Load after the lane skill when your brief names you the observer.
---

# Observe a domain

You read the original so the implementer never has to. The spec you write is all the implementer
will ever know of the game, so it has to be complete, exact and written in a **player's** terms.
This is step 1 of [the round](../../../docs/cleanroom/PROCESS.md#a-round).

**You read:** the [bank logs](https://patrickjohnston.org/bank/), the ROM, the oracle's records
(the record caches, `oracle`, and indexed `replay run` results), the existing specs, the
mechanisms the models share ([MECHANISMS](../../../docs/cleanroom/MECHANISMS.md)), the engine
design doc in `docs/architecture` and the engine's current code for your domain.

## Write a spec

1. **Scope.** Read your domain's entry in [domains.md](../../../docs/architecture/domains.md) and
   the specs it borders. Done when the spec's header names what the domain reads from other domains,
   what it leaves to them, and the old code it replaces: game's files and items, so the round gate
   can read the integration's net change against them. Each value the domain gives to or takes from
   another domain is the type of the crate that receives it (the pad's buttons, a room cell, a music
   request): the header names it by its path and never restates it, and marks one that doesn't exist
   yet for the round to add to the receiving crate first (MODEL §1 decisions 38 and 43). The header
   names the domain's area crate, and has one standalone `Mechanisms:` declaration under `## Header`
   or in the preamble before the first section. Use the names from the Shared mechanisms table whose
   rows the spec states. Separate them with commas, as in `Mechanisms: types::light,
   types::palette`. Write `Mechanisms: none` when the spec states no rows of a shared mechanism. A
   frame's order and a scene's hand-on are rules too. The spec states each one it needs, or names
   the spec that does, so game runs only what a model gives.
2. **Mechanism first.** Before a domain's first spec, find the mechanism it is a case of: the
   room loader, the draw list, the music request, the actor. Cite its spec, or write it first as
   its own spec and work item, naming the area crate that owns it. The domain's spec states its
   rows of that mechanism, never a second sequence of its own. Done when the header names the
   mechanism spec.
3. **Watch first.** Find the behaviour in the records before you read any routine: what changes
   on screen and in her numbers, frame by frame, as each input changes it. Read the original's code
   only to pin down exact arithmetic and edge cases the records can't settle. Done when you can
   say, in player terms, every rule the domain follows.
4. **Write the entries** to the template in [MODEL
   §5](../../../docs/architecture/MODEL.md#5-how-the-work-is-planned), in arm form. Group them by
   what a player sees. Done when every rule is an arm citing the vectors that check it, and every
   quantity has its units, a domain type and **Read by**. A quantity, clock, schedule or state with
   the shape of a mechanism in MECHANISMS is stated as rows of that mechanism. One with the shape
   of a planned mechanism in [engine](../../../docs/architecture/engine.md#2-the-mechanisms) is
   stated as its rows, naming the entry and its issue. A rule another landed spec already states
   is cited from that spec, not stated again. A shape another landed spec has and no mechanism
   holds is stated in that spec's form, and your report names it to the root as a mechanism item.
   The spec gate checks this (its design fit).
5. **Vectors.** Take recorded ones from the records, naming the row and frame. Construct the
   cases no record reaches, and each switch's other variants. A vector holds RAM observations and
   invented content only (MODEL §1 decision 13). If a recorded case needs the game's content,
   name its row and frame in the decode notes for indexed replay. Construct a vector with
   invented content to exercise the rule. Each entry whose switch is `Parameter` gets at least one
   vector at a value other than the reference one: it names the entry and overrides the
   reference rules in the vector's `rules` table, the form the vector file's header states.
   Done when every arm that says `checked: oracle` has a vector and every constructed vector's
   values are worked by hand from the bank log.
6. **Reference model.** Write a small model of your spec (Python, in `$TEMP/collab/<lane>/`) and
   run it on every vector, and per frame over the cached records. Done when it agrees with every
   vector, and its agreement per frame beats a do-nothing model, with the counts stated.
7. **Decode notes,** `docs/behaviours/<domain>.decode.md`. They hold:
   - the sources, by entry;
   - the RAM mapping;
   - the harness note: what is compared, what is skipped and why, and each mask with its named
     writer.

   Everything about addresses lives here, and nowhere in the spec. Done when an
   integrator could locate the records and wire the declared replay comparisons from the note.
8. **Read it as the adversary will.** Look for routine-named headings, a step list that follows
   a routine, an enum ordered like a RAM code, a word the lexicon flags, a rule or a shape
   another landed spec already states, an exchange type restated, and a name without its domain. Run
   `uv run --locked --project tools cleanroom scan` on the spec and vectors,
   `uv run --frozen -q --project "$STANDARDS/checks" python -I -m checks gate rust commit --checks=doc-links --suites= .`, and
   `uv run --locked --project tools mechanisms BASE` against the spec's base. Done when all
   three pass.
9. **Commit** and push your branch. Report: scope, units, the mechanisms the spec states rows of and
   any mechanism item for the root, the vectors (recorded and constructed), the reference model's
   agreement, the scan, open questions, and the head. Link the receipts and state which assigned
   rules still lack proof.

## Answer gaps and findings

A gap (from the implementer) or a finding (from an adversary) is answered from the original:
1. Reproduce it: the record, the frame and the field.
2. Amend the entry or its vector, and remove the gap in the same commit.
3. Re-run the reference model on every vector and re-scan.

Done when each item has a resolution in your report: amended, answered as it stands, or a
`docs/LEGACY.md` entry for a difference the original can't explain.

## The spec's words

A spec says what the game does, never how the original's code does it. **Structure** leaks;
perceivable quantities don't. Positions, speeds, timers and counts, and the exact arithmetic on
them, are the spec's to state. The original's routine boundaries, call order, flags, command words,
table indexing and names stay in the decode notes. The full rule is in
[MODEL §5](../../../docs/architecture/MODEL.md#5-how-the-work-is-planned).
