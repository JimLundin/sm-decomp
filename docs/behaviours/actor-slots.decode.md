# Actor slots evidence

The first user is the [shaft's stationary bursts](enemy-interactions.md#effectslots).
The [enemy-interactions decode](enemy-interactions.decode.md) names the records and fields for
EffectSlots, EffectClip and ShaftPictureOrder. Hall cuts 241 and 256 witness an arriving burst
entering its first figure on the same advancing pass and slot 16 being drawn after slot 17.
Hall cut 265 witnesses slot 17 keeping its occupant while advancing from the first figure
to the second. A pass that discards the surviving burst's updated State fails this field.
Shaft cut 18 witnesses a finished burst disappearing. Shaft cut 31 witnesses an arrival
dropped by the lifetime window before drawing.

The live path is `EscapeShaft::advance_effects` in
`crates/game/src/production/played/shaft/burst.rs`, then `EffectSlots::accept` and
`EffectSlots::advance` in `crates/clean/actors/src/effect.rs`.
The same pool supplies `EffectSlots::pictures` and the retained checkpoint State.
The [shaft replay](../../crates/verify/src/replay/played/shaft_native/effect_pool.rs) compares
all 18 stable slots, including kind, centre and phase. Its restore witness also exercises
retained slots and pending fade. Comparison of the ordering of visible pictures belongs to
ShaftPictureOrder.

The new vectors use invented occupants to distinguish shared traversal rules that an
independent burst turn cannot distinguish. In particular a burst turn itself spawns nothing,
and the live shaft adapter supplies at most one arrival each frame. Its planted failure can
delay that arrival at hall cut 241. Ordered batches and arrivals during a pass are covered
by constructed vectors. The played entry cannot supply a second arrival.

Bank 86 at 810D through 8120 visits the native burst slots in descending order. The picture
order is also descending. The current engine advances in ascending order. Both produce the
same pool because each turn uses only its own State and the fixed pass inputs. The native
runner checks live occupancy at each visit. The shared contract for arrivals handed over
inside a turn is exercised by invented occupants.

## Ceres station actors

The [Ceres source map](boss-ceres-ridley.decode.md#part-6-the-stations-actors-together) and
§22's recorded cases give these witnessed instances. Ceres keeps its turn results and content
rules.

| Ceres row | Evidence already in the Ceres spec and vectors |
| --- | --- |
| Room replacement and initial dense slots | The clear at `chain-any-0006-E0B5` cut 1690 and placements at `chain-any-0008-E021` cut 180 and `chain-any-0005-E06B` cut 184 support S-leave-all, S-arrive-escape and S-arrive-ridley. Room 2 places its vents before its doors. |
| Ascending turn order | The indexed loop at `$A0:8FD4` and S-doors-in-turn support order by slot. The later door reads the earlier door's shake. |
| Warning replacement | The warning's AI is installed in Ridley's slot 0 at the room return (cut 1270), and the text colours load on cut 1271 (WX1 to WX6). S-warning-head constructs the handoff and S-escape-start records the warning still in slot 0 at cut 1586. The current `StationActors::take_turns` applies `warning_takes_his_place` before dispatch. |
| Flyby wall pair | S-walls-placed and S-walls-first-turn track slots 2 and 3 at cuts 1157 and 1158 of `chain-any-0006-E0B5`. The backdrop queues the pair left then right. Their first turn changes their door state from Placed to Standing. |
| Mounted vent participation | The [Ceres clock comparison](boss-ceres-ridley.decode.md#mountedventparticipation) at hall cuts 239 and 240 supports R-mounted-first-turn, R-mounted-first-outside and R-mounted-held. A turn offer alone does not advance the out-of-view vent. |
| Colours | S-walls-placed records same-turn picture colours and the separate Doors fade goal. S-colours-beacon and S-colours-glow are constructed checks of colour outputs from the overlay and warning turns. Flyby effects retain the after-movement timing in FlybyEffects. |

### Vector position schema

The gate should keep the Ceres TOML layout. Dense `actors`, `next` and `after.actors`
arrays encode consecutive slots starting at 0. Each existing `after.turns[].at`,
`after.shake.by`, `after.hit.by` and `after.started[]` value becomes the numeric slot
ordinal when a typed slot replaces the current actor position at the comparison boundary.
The numeric values and TOML keys stay the same. Door `position` is a pixel pair and
`after.doors` stays in ascending slot order with other actor families omitted.
The isolated `mounted_vent_turn` rows already encode whether a turn is offered and the
participation result. Their recorded hall slots are identified in the Ceres decode notes.

### Capacity and compatibility

The enemy data clear at [bank A0](https://patrickjohnston.org/bank/A0#8A79)
covers 0x800 bytes. The visit selection bounds the offset below 0x800 and steps
it by 0x40 at $A0:8F54 through $A0:8F63. This yields 32 stable slots. The records
establish a dense prefix and the wall pair below that capacity. Sparse occupancy and
exhaustion of the native store do not occur in the Ceres records.

`actors::population::roster::StationActors` owns ordered turns, room replacement,
warning replacement and paired wall arrivals in `crates/clean/actors/src/population/roster.rs`.
Use a bounded
pre-pass mutation of the occupied slot 0 for the warning. Change only that occupant, then
take the offer snapshot. This extends the store with a same-place update and preserves every
other occupant and ordinal.

The current serde layout is `head: Option<HeadActor>` followed by `rest: Vec<RoomActor>`.
A present head must decode as Ridley, Warning or Overlay with at most 31 ordinary entries.
An absent head permits at most 32 ordinary entries, including an empty roster. Each rest entry
must decode as a Door or Vent. Refuse incompatible tags, invalid actor states and lengths
above the applicable bound at decode, without truncation. Test round-trip byte equality and
continuation for empty, headless and headed legacy rosters. Add negative coverage for malformed
tags and bounds. The played passage checkpoint carries the passage room and door state and
does not establish compatibility of the station roster by itself.

Reject a population stream with a late or duplicate head or over 32 occupants using the
existing family Unsupported reply. A rejected stream publishes no partial placements. The
native two-wall placement evidence at 1157 has both places available. The all-or-none guard
for insufficient places is a model admission decision, with no Ceres overflow record.

This stage replaces the roster and pass producer. Retain `OwnTurns` and its Ridley, Warning,
Overlay and Vent family replies at the temporary played adapter. Retain `ActorsFrame` and the
existing ordinal meaning for its consumers. Game supplies the frame-start input, callback-owned
subactor State and content, including the once-only shared random draw. Later offers see the
Ceres fold's updated progress, random and shake. `ActorsFrame` reports ordered turn results.
`Slots::Turned` carries retention and arrivals inside the store. Replace direct field accesses
and fixture literals with the equivalent dense projection and construction at the adapter.
The common offer/reply round and #1478 caller migration follow separately.

The mounted callback keeps the actor's participation and contact with the offered slot for the
played picture adapter. The drawing owner uses that result for its actor clock. Post-draw
refresh remains at the room quake opportunity. Ceres-owned colour runs accompany the ordered
turn results and the played adapter lays them on that turn. Its Doors fade goal goes to the
passage fade, and the staged flyby effects take effect after movement.

### Indexed checks and missing comparisons

| Indexed case | Scope of existing evidence and required extension |
| --- | --- |
| doors/placement-music | Carries `chain-any-0005-E06B` from cut 178 across the load at 184 and compares music. Add the per-slot population before and after a carried load. Compare committed populations at 184 and at vent-before-door placement in `chain-any-0009-DFD7` 247. At `chain-any-0006-E0B5` 1690 the native empty roster corresponds to a transfer with no production actor offers. Production still retains the old private roster until the next population commits. |
| ridley/alternate-offscreen-retreat and ridley/alternate-flyby | Extend ridley/alternate-offscreen-retreat through cut 1158 from its pre-spawn origin. Compare carried wall ordinals 2 and 3, `Placed` and unadvanced at 1157, then `Standing` on their first turn at 1158. The current retreat ends at 1157, and flyby boss and door comparisons begin at 1158. |
| ridley/alternate-warning | Starts at cut 1270 with the warning-ready room, carries the warning on cut 1271 and checks later state, picture, audio and handoff. Extend the carried ridley/alternate-flyby path through 1271 without reseeding from the warning fixture. Observe slot 0 on return at 1270 and before and after the advancing offer at 1271, then compare the first warning palette output at 1271. The native AI installs at 1270, with no warning turn then. The model carries ready Ridley until the pre-offer replacement. `S-warning-head` constructs the replacement. |
| enemy-interactions/shaft-actor-picture | Carries the hall from cut 224. Clocks and selected sprite entries distinguish advancement from no advancement for mounted vents at hall cuts 239 and 240. Compare the ordered offers and actor-owned participation to distinguish an offered but outside vent from a held pass. Use the independent mount identity mapping in the Ceres decode notes. The `mounted_vent_turn` vectors already check the actor result. |

The gate needs a fixture-backed run against the adopted producer. These amendments reuse the
recorded and constructed vectors with their existing evidence classifications.
