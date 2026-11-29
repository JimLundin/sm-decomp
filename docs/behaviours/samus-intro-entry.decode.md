# Samus at the start of the intro

Companion to [Samus at the start of the intro](samus-intro-entry.md).

## Sources and mapping

| Entry | Original sources | Record projection |
| --- | --- | --- |
| SamusEntersTheIntro, new file | File select's new-file path at $81:B2CB. See [file select](screens-file-select.decode.md) and [run progress](run-progress.md). | Energy/capacity $09C2/$09C4, missiles/capacity $09C6/$09C8, other supply words $09CA..09D0, $09D4/$09D6, items and beams $09A2..09A8. |
| SamusEntersTheIntro, setup | $8B:A395 calls $91:E00D before its first long load. $91:E01F clears actor fields, $E111..E11C installs the normal vertical acceleration and $E164..E167 remembers the file's current health. $8B:A3B0..A3B6 lends the missiles. $8B:BC08 keeps the player's bindings and selects the default map. | Selection $09D2 and auto-cancel $0A04. Live setup marker $0A44 and previous energy $0A12. Current/prior/older pose and their facing and movement mirrors $0A1C..0A26. Centre, previous centre and radius $0AF6..0B00 and $0B10..0B16. Vertical acceleration $0B32/$0B34, velocity $0B2C/$0B2E. Protection and knockback $18A8/$18AA. Clip hold/step $0A94/$0A96. Shot cooldown/count $0CCC/$0CCE. |
| SamusEntersTheIntro, fresh actor | $91:E01F clears $0A02..0E0B, so every movement memory, the energy fraction, the pending loss, the warning, the shot slots with their retained fractions, the count and cooldown start at zero. The cleared knockback direction reads as left in movement's type, the cleared run direction as following the pad, and a zero horizontal speed as pointing right; samus-movement's NewlyCreated states both sides, worked from this clear. $91:E12F..E13E sets the current, prior and older pose to 0, standing facing the screen. $91:E147..E150 clears the selection, auto-cancel, protection and knockback timers. | Movement fields per [samus-movement's State](samus-movement.decode.md#state): horizontal speed $0B46.0B48 with $0B4A, dash $0B42.0B44, vertical speed $0B2C..0B36, bounces $0B20, dashing $0B3C, jump held $0AF4. Health per [samus-health](samus-health.decode.md). Shot slots per [weapons-projectiles](weapons-projectiles.decode.md). |
| IntroLendsHerEquipment, lend | $8B:A3B0..A3B6 sets the missile capacity and count to 900. $8B:A3C2 calls $8B:BC08, which keeps the seven customisable bindings ($BC20..BC47) and writes the default map ($BC4A..BC71). | Count/capacity $09C6/$09C8, bindings $09B2..09BE, kept bindings $0D82..0D8E. |
| IntroLendsHerEquipment, return | $8B:B769 calls $8B:BC75, which copies the kept bindings back. $8B:B76C..B76F set the capacity and count to 0, whatever the file held before the lend. The same routine hands on to the flight. | Same words. |
| SamusEntersTheIntro and IntroLendsHerEquipment, controls | $8B:BC08..BC74 sets the directions and keeps the seven customisable buttons before replacing them. | $09AA..09BE and $0D82..0D8E. Up/Down/Left/Right are the respective directions, Shoot X ($0040), Jump A ($0080), Run B ($8000), Cancel Y ($4000), Select Select ($2000), Aim down L ($0020), Aim up R ($0010). The new file's map at $81:B30C..B34B writes the same eleven words, so the default map and a new file's map are the same buttons (#1091). Menu settings such as moonwalk ($09E4) keep their own values. |
| SamusEntersTheIntro, frames with neither input | $8B:A373 calls $8B:8E0D. Its guard at $8E10 skips the actor turn while $1A57 is zero. $8B:8E2D skips her draw under the same condition. The animation and item controls therefore stay frozen as the text runs. $1A57 is screens-intro's fight-visible quantity, not this domain's State. | Hidden/shown $1A57, read only to confirm the hold. Cannon readiness is $0AAA, decoded as two minus the source word. See [CannonReadinessReset](samus-appearance.decode.md#sources-by-entry-and-ram-mapping). |
| Fight entry and first turn | $8B:AEC2 reads the latched press. $AECF..AF04 applies the pose and whole centres. $AF41..AF65 selects missiles, loads the demo and shows her. $8B:A373 then takes the room turn. The same turn runs item controls through $90:E6C9 and $DCDD, changing $0AAA through $C520..C52C. | Same actor fields, and the held/new demo words $0A84/$0A86. The first turn establishes radii (5, 21) px, advances the centre's y fraction to FFFFh, leaves previous centre and its fraction at setup, advances the older pose to standing left, lowers clip hold from 10 to 9 and lowers the cannon delay from 2 to 1. |

[Bank 81](https://patrickjohnston.org/bank/81) · [Bank 8B](https://patrickjohnston.org/bank/8B) · [Bank 90](https://patrickjohnston.org/bank/90) · [Bank 91](https://patrickjohnston.org/bank/91)

The vectors list a control map in the order the controller settings screen shows its rows
(shot, jump, dash, item cancel, item select, angle down, angle up), which the spec names
Shoot, Jump, Run, Cancel, Select, Aim down and Aim up. The binding words keep the same order.

Vectors and the record. R-new-file and R-hand-on take the file as their input: file select's
new file at `any-power-on:433` (run-progress's new-file defaults: energy 99 of 99, no other
supplies, the default map, moonwalk off) and the same file at the hand-on, `any-intro-0568:0`,
with moonwalk on from the options at movie 519. The reference no longer holds them as constants.
Her gear ($09A2..09A8) is run-progress's and the file carries it past this domain.

**The integrated witness of her creation.** The domain's vectors hold only its State and its
creation output. Her owners' fresh States are compared at `any-intro-0568:1` (movie 569) and
held through cut 1,650 (movie 2,218), with the creation as each owner's input:

| Owner | Compared at the witness | Its fresh-state source |
| --- | --- | --- |
| this domain's creation | centre $0AF6..0AFC, pose $0A1C/$0A1E, selection $09D2 and energy $09C2 | SamusEntersTheIntro |
| samus-intro-turns | previous centre $0B10..0B16, prior and older pose $0A20..0A26, radii $0AFE/$0B00 | gap (spec's Gaps) |
| samus-appearance | clip hold and step $0A94/$0A96, cannon readiness $0AAA; previous energy $0A12 | §1.6 initialization; previous energy a gap (spec's Gaps) |
| weapons-projectiles | shot count $0CCE, cooldown $0CCC, live slots $0C2C..0C34 | gap (spec's Gaps): the reset with zero fractions |
| samus-movement | horizontal speed $0B46.0B48 with its side from $0A1E and $0B4A, dash $0B42.0B44, vertical speed $0B2E.0B2C, phase ($0B36 = 0 with movement type 0), bounces $0B20 low byte, dashing $0B3C, following the pad ($0B4A = 0), seat $0DBA, jump held $0AF4, push time $18AA | [NewlyCreated](samus-movement.md#newlycreated) |
| samus-health | protection $18A8 | [PlayStarts](samus-health.md#playstarts) |

The getaway, the pose choices, the travels, the last drawn jump button, the energy fraction,
the pending loss, the warning, the spent push's side and the slots' fractions have no direct
word in the lean record. The original's clear of $0A02..0E0B gives them. NewlyCreated and
PlayStarts state movement's and health's, and the remaining gaps state the slots' fractions for
weapons-projectiles to pin with its own vectors.

A lend with Samus already created (C-lend-again) can't happen in the original, whose intro
lends once. The rule keeps the player's map kept by the first lend, as the game code this round
replaced did (it never overwrote the file's map); the original would re-run its setup and keep
the default map as the player's.

## Production join

File select makes the new file at movie 433. The run-progress defaults establish energy and
capacity 99, zero other supplies and empty items/beams. The options hand-on at movie 568
carries that file into the intro (game's `ActorFile` from the player profile). The movie
already uses the default bindings, and moonwalk is on from movie 519.

This round replaced code in `crates/game/src/production/played/`:

- `intro_rooms.rs` `Actor::enter` built the fresh hidden actor. The model now reports only her
  creation, and `Actor::created` builds the actor from it with the owners' initializers that
  exist: `start::fresh` at the creation's centre and facing (movement, appearance and figure),
  `start::new_file_health` with the creation's energy, and `weapons_projectiles::State::reset`
  with zero fractions; the carry takes the creation's centre, selection and radii, and the
  standing pose `fresh` makes for its prior and older pose.
  `fresh` and `new_file_health` are stand-ins for samus-movement's NewlyCreated and
  samus-health's PlayStarts, also read by the new-game round (#995 item 7); the creation's
  consumers take those entries in their place.
- `front_end/intro_actor.rs` `intro_buttons` held the default map, which is now the
  IntroLendsHerEquipment parameter.
- `front_end/intro_actor.rs` `Actors::equip` created the actor on the lend when there was none
  and wrote the missiles on the return; both wrote the map and the capacity. The model's lend
  and return arms took that over. `Actors::equip` now converts `screens_intro::Equipment` into
  the model's own equipment change field for field (`missiles`, `missile_capacity`, and
  `ButtonSetting::Default` or `PlayersOwn` to the default or the player's own map), passes it
  to the model, and calls `Actor::created` when the model reports her creation. The model has
  no dependency on `screens_intro`.

The carry's `demo` pad leaves this domain. screens-playback's DemoReceivesScene already makes
the pad neutral at each scene start, and world-intro-rooms' queued delta removes the pad from
PlaceSamusInIntroRoom for the same reason (#1001 round gate, finding 3). The replay's pad
projection should come from screens-playback's State. That move is pending with #1001; until
it lands, `Actor::created` gives the carry a neutral pad.

The lend must be applied inside the first opening work frame, before its interrupt at movie
569, and a saved opening phase must say the setup is done, so the frame's completion at movie
622 doesn't apply it again. The current engine does this; keep it.

The weapons' shoot button in the played scenes is the map's Shoot entry
(`intro_actor.rs` passes `buttons[Control::Shoot]` to the cannon's previous-press lookup).
Read it from the model's map in use.

The ordinary motion rule sets acceleration and the appearance rule takes its hold from the
imported clip. The recorded mirror values of 0.1C00h px per turn squared and ten frames are
checks, not new rule parameters. The fight reaches the room start with zero fractions because
the opening created them that way.

## Replay boundary and witnesses

Use the power-on row's new-file cut 433 to check supplies and settings. Use
`any-intro-0568:0` (movie 568) to check the hand-on. Cut 1 (movie 569) checks the
loan and live actor inside the first work frame, cut 54 (622) checks its completion,
and cut 1,650 (2,218) checks the hidden carry and latched press. Check every
intervening cut for no movement, clip advancement, cannon readiness advancement,
shot or ammo change. Include a constructed nondefault control map because the
movie's physical bindings before and after the loan are identical.

The return is witnessed at the intro's last cut and the flight's first: `any-intro-6012:1499`
(movie 7,511) holds 896 missiles of 900 with the default map, and `any-fly-to-ceres:0`
(movie 7,512) holds 0 of 0 with the player's map, which in the movie is the default map too.
Compare count, capacity and the seven bindings at that cut; the flight and arrival rows keep
them through `any-fly-to-ceres:802`.

The same integrated run should then compare `any-intro-2219:0` and cut 1, which
are also the continuation of `any-intro-0568` at cuts 1,651 and 1,652. The later row
is the expected output only. A room setup delayed until work finishes first differs
at movie 2,219 in whole centre, selection and clip hold. A skipped first turn first
differs at 2,220 in the centre fraction, prior poses, radius, clip and cannon delay.
Use checkpoint restoration at 569 and 2,219 to check setup is applied once.
These checks leave the unproduced inherited room memory tail, final picture and
encounter to their existing owners. If only the first room turn is integrated, the
next completed fight cut at 2,221 needs the ongoing demo and encounter turn.

## Reference results

The local reference (`$TEMP/collab/samus-intro-entry-1002/entry_reference.py`, run with
`reference-1002b.log` beside it, and re-run unchanged for #1091 as
`$TEMP/collab/samus-intro-entry-1091/reference-1091.log`) has two parts. The domain part plays this
spec alone: the file, the lend with its creation output, frames with neither input, and the return;
it is what the vectors check. The integrated part builds her owners' fresh States from the creation
(the citations and the gaps) and compares them with the record at each opening cut, as the
integrated witness above describes. The room check uses the imported room and existing room-turn
rules with that actor; the two later cuts supply the expected output.

| Check | Agreement | Held State |
| --- | --- | --- |
| Power-on new-file supplies and settings, movie 433 to 568 | 136 of 136 | |
| Opening setup and hidden carry, movie 569 to 2,218 | 1,650 of 1,650, including 146 unfinished cuts | 0 of 1,650 |
| Fight setup and first turn, movie 2,219 and 2,220 | 2 of 2, 17 fields each | 0 of 2 |
| Return and the flight after it, movie 7,512 to 8,314 | 803 of 803, 8 fields each | 0 of 803 |
| Recorded, constructed and adjusted vectors | 15 of 15 | |

Delaying setup until the opening frame finishes, omitting capacity, and initializing
her standing all fail at cut 569. Advancing the clip or cannon while hidden fails at
the first finished opening cut, 622. Omitting the first eligible item control turn
fails at 2,220 in cannon readiness. Keeping the lent missiles at the return fails at
movie 7,512. Running the vectors with the `rules` tables removed fails `A-default-map`.
These faults exercise the reference comparisons.
