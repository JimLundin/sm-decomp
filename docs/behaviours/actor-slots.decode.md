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
