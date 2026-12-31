---
name: observer
description: The sm-decomp observer role. Read the original and write a domain's behaviour spec, vectors, decode notes and reference model; answer gaps and gate findings. Load after the lane skill when your brief names you the observer.
---

# Observe a domain

You read the original so the implementer never has to. The spec you write is all the implementer
will ever know of the game, so it has to be complete, exact and written in a **player's** terms.
This is step 1 of [the round](../../../docs/behaviours/cleanroom/PROCESS.md#a-round).

**You read:** the [bank logs](https://patrickjohnston.org/bank/), the ROM, the oracle's records
(the record caches, `oracle`, and indexed `replay run` results), the existing specs, the
mechanisms the models share ([MECHANISMS](../../../docs/behaviours/cleanroom/MECHANISMS.md)), the
engine
design doc in `docs/architecture` and the engine's current code for your domain.

## Write a spec

1. **Scope.** [Find the owning spec](../../../docs/behaviours/cleanroom/MODEL.md#where-a-rule-lives)
   and read its neighbours. Update the owner and link consumers to the rule's heading.
   The header names inputs and responsibilities. Report the files and items to be replaced
   to the root for the work issue and round gate. Each value the domain gives to or takes from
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
   §5](../../../docs/behaviours/cleanroom/MODEL.md#the-spec-template), in arm form.
   Group them by what a player sees. Link to the vectors that check each arm and state
   what remains unproved. Give each quantity its units, domain type and **Read by**.
   For a quantity, clock, schedule or state covered by a
   [shared mechanism](../../../docs/behaviours/cleanroom/MECHANISMS.md), write rows of
   that mechanism. Name the entry for a planned mechanism and give the root the design
   approval for the work issue. If only a landed spec has the shape, follow its form
   and report the candidate mechanism to the root for the design fit check.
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
7. **Decode notes.** Use `docs/behaviours/research/<area>/<model>.decode.md` for
   - the sources, by entry;
   - the RAM mapping;
   - the harness note: what is compared, what is skipped and why, and each mask with its named
     writer.

   Everything about addresses lives here, and nowhere in the spec. Done when an
   integrator could locate the records and wire the declared replay comparisons from the note.
8. **Read it as the adversary will.** Look for routine-named headings, a step list that follows
   a routine, an enum ordered like a RAM code, a word the lexicon flags, a rule or a shape
   another landed spec already states, an exchange type restated, and a name without its domain. Run
   `uv run --locked --project tools cleanroom scan` on the spec and vectors and
   `uv run --locked --project tools mechanisms BASE` against the spec's base.
   Run the [focused lane checks](../lane/SKILL.md#prove-it) for the changed material.
9. **Commit** and push your branch. Report: scope, units, the mechanisms the spec states rows of and
   any mechanism item for the root, the vectors (recorded and constructed), the reference model's
   agreement, the scan, open questions, and the head. Link the receipts and state which assigned
   rules still lack proof.

## Answer gaps and findings

A gap (from the implementer) or a finding (from an adversary) is answered from the original:
1. Reproduce it: the record, the frame and the field.
2. Amend the owning entry or its vector. Update the corresponding research gap note
   with what remains and remove a resolved gap in the same commit.
3. Re-run the reference model on every vector and re-scan.

Done when each item has a resolution in your report: amended, answered as it stands, or an entry in
the domain's gap notes for a difference the original can't explain.

## The spec's words

A spec says what the game does, never how the original's code does it. **Structure** leaks;
perceivable quantities don't. Positions, speeds, timers and counts, and the exact arithmetic on
them, are the spec's to state. The original's routine boundaries, call order, flags, command words,
table indexing and names stay in the decode notes. The full rule is in
[MODEL §5](../../../docs/behaviours/cleanroom/MODEL.md#5-how-the-work-is-planned).
