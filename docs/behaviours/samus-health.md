# Samus's current energy: behaviour spec

Mechanisms: types::bounded, types::whole_energy

Her energy and brief protection after an eligible hit in Ceres (Ridley's tail, or a
steam puff in the escape), her energy after periodic loss, the warning requested
while that energy is low, her energy filled to her capacity when the flight to
Zebes hands over to the Landing Site, and her health as play starts. Vectors:
[samus-health.toml](../../scenarios/vectors/samus-health.toml).

## Header

**Scope.** This is a bounded part of H1, Energy, reserves and death. It covers periodic
loss while time runs and neither damage-reducing suit is equipped, consumption of that
pending loss, the low-energy warning, an eligible hit in Ceres and its protection,
protection from a ring in the intro flashback, the
refill to full energy another owner asks for between frames, and her health at each start
of play.
Health owns one current energy and one remaining protection count. The existing pickup
inventory's whole energy is a neighboring pickup value. Production must reconcile that
projection with this current authority before claiming integrated pickup behavior.

**Reads.** Equipped suits come from [run-progress](run-progress.md); whether gameplay
time runs comes from its gameplay controller. Periodic losses come from their owning
hazard or action domains. This scope accepts already accumulated pending loss as
settable State. The frame's hitter supplies the frame's impact: whether it made an
eligible hit this frame, judged against Health's protection as the frame starts, and
what the hit is worth in whole energy. Two hitters give one in Ceres, both in
[boss-ceres-ridley](boss-ceres-ridley.md): Ridley's tail, whose hit is worth 15, and
the escape's steam vents (`PuffTouches`), whose puff's hit is worth 0.
The [flashback](screens-flashback.md#ringssweep) offers a separate late protection grant
when a ring contacts Samus. A refill
names her energy capacity, which Run Progress owns; in the flight to Zebes the scene
asks for one on its last cut (screens-zebes, `LandingSiteLoadBegins`). A start of play
names the whole energy she starts with. Each start comes at another owner's moment:
- On the intro's first frame, [samus-intro-entry](samus-intro-entry.md)'s creation of Samus
  (`SamusEntersTheIntro`) hands in the file's energy (its `her energy`).
- As the new game begins in Ceres, at [screens-arrival](screens-arrival.md)'s
  `ANewGameBegins`, the energy is the whole energy Health carries from the intro and the
  flight, which neither changes.
- As the Landing Site load begins after the flight to Zebes, at
  [world-landing-load](world-landing-load.md)'s `LoadSelectsCrateria`, the energy is the
  whole energy Health carries from the flight's refill.
- A load of a saved file reaches the same start, with the saved file's whole energy from the
  save's owner. No record reaches a load, so this is unproved, and replay treats a load as
  Unsupported until a record reaches it.
- An attract demo reaches the same start, with the whole energy the demo plays with, from
  the title's owner (F2). No record holds an attract demo, so this is unproved, and replay
  treats a demo's start as Unsupported until a record reaches it.

A start's energy enters Health only at these starts, and Health never reads another owner's
copy of her energy back. This scope adds no second writable energy. One owner for her energy
(#1088, energy held twice) is still open: `restore_energy` writes the inventory's held Energy
from Health, and the status bar reads that copy.

**Leaves to others.** Capacities, pickups and equipment belong to Run Progress. HUD
[EnergyGauge](interface-hud.md#energygauge) shows whole current energy and owns its
last shown value. [Appearance](samus-appearance.md) reads current energy for animation
and retains its own previous drawing history. Audio decides whether a warning request
is heard. Appearance owns the flash after damage and Movement owns knockback. Ridley owns tail
position, overlap and whether he is tangible or holding Samus; the vents own their
puffs' reach and touch. Each hitter owns its hit's worth and whether its hit is
eligible, its touch, its push and its timing; Health judges only its own protection
and never the hit's worth. Who asks for a refill, and when, is the asking owner's,
and so is the moment of each start of play.

**Replaces.** Game's `new_file_health` in `crates/game/src/production/played/start.rs`,
which builds a new file's State from the creation's energy (called from `created` in
played/intro_rooms.rs), and the new game's start in Ceres taking Health's State from its
caller (`State::new_game`, same file). `RingProtection` replaces the ring
protection assignment in `Actors::turn` in
`crates/game/src/production/played/front_end/intro_actor.rs`.

**Notation.** An energy amount is a whole count plus an integer fraction measured in
1/65536 energy. NeitherSuit means neither Varia nor Gravity is switched on.
Names in input enums have no numerical ordering. Whole and fractional components are
kept because loss smaller than one energy can eventually change the displayed count.

## Memory and boundary

Health plays one step per frame. It takes its State as the frame starts and the
frame's impact, and gives back its State as the frame leaves it with the
frame's warning sound and protection while drawn. Between frames an owner can refill
her energy: Health takes its State and the refill's capacity and gives back only its
State, with no warning sound and no protection while drawn. At a start of play, Health takes
the whole energy she starts with and gives back a complete State made from it alone, likewise
with no warning sound and no protection while drawn.

`WholeEnergy` is Health's interface for a whole-energy count, `0..32767` (MODEL §1 decision
38): Health names its inputs in it, a hit's worth, a refill's capacity and a start's energy.
The hitters' side is those owners' to adopt in their rounds: boss-ceres-ridley's worth, the
intro's file energy (samus-intro-entry) and Run Progress's capacity.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| current energy | `EnergyAmount`: whole `0..32767`, fraction `0..65535`, in energy | `PeriodicLoss`, `LowEnergyWarning`, `TailHit`; Appearance's `Breathing`, after the frame's hit and before its periodic loss; HUD's `EnergyGauge` and Appearance's drawing, as the frame leaves it; output |
| pending periodic loss | `EnergyAmount`: whole `0..32767`, fraction `0..65535`, in energy | `PeriodicLoss` |
| warning requested | `Warning`: `Off` or `On` | `LowEnergyWarning`; output |
| remaining protection | `ProtectionFrames` in active gameplay frames, `0..96` | `TailHit`, `ProtectionTime`; Ridley's tail contact and the vents' touch, as the frame starts; output |
| the frame's impact (input) | `Impact`: absent, or an eligible hit worth `d`, a `WholeEnergy` count `0..32767` given by the hitter: 15 for Ridley's tail, 0 for a steam puff | `TailHit` |
| the frame's warning sound (output) | `WarningSound`: `None`, `Start` or `Stop` | audio |
| protection while drawn (output) | `ProtectionFrames`: remaining protection after the frame's hit, before the frame spends one | Appearance's drawing (the flash after damage), that frame |
| ring protection (input) | `ProtectionFrames`, active gameplay frames, `0..96`, from the flashback | `RingProtection` |
| a refill (input) | her energy capacity, a `WholeEnergy` count `0..32767`, from Run Progress | `EnergyRefilled` |
| a start of play (input) | the whole energy she starts with, a `WholeEnergy` count `0..32767`, as that start hands it in (see Reads) | `PlayStarts` |

Current energy, pending loss, warning and protection comprise complete State. A caller can
set any allowed combination, read it back, carry it, save it and restore it without
losing either fraction, pending loss, warning state or remaining protection. A
complete restoration resumes with the same next frame. Reading State changes nothing.
External pending-loss production and current-energy replacement must be
explicit owner updates (a refill, `EnergyRefilled`, and a start of play, `PlayStarts`,
are the two); neither oracle next-state
feedback nor a HUD history value may silently supply them. No receipt, opportunity count
or sound queue is additional State.

`ProtectionFrames` uses a [checked range](cleanroom/MECHANISMS.md#checked-ranges). It
loads as a byte from 0 to 96. `TailHit` grants 96 frames and `ProtectionTime` spends one
frame when protection is positive.

Production admits a frame using neighboring gameplay time and equipped suits. The
vector context names Running/Stopped and NeitherSuit/VariaSuit/GravitySuit.
Only Running with NeitherSuit admits a frame to this model. A caller requiring another
context must report Unsupported before mutation or warning effects. Wider contexts are
integration admission boundaries, not model input variants. The clean model receives
complete State, its rules and the frame's impact for an admitted frame. It is total
over every allowed State combination.

The warning sound is a request read by audio; audible playback is a separate
responsibility. Every admitted frame applies every rule below, including zero loss and
no impact. Unchanged scalar values alone cannot attest that the frame was played.

**Neighbor exchange.** Run Progress owns the capacities and pickup outcomes. A future
integrated pickup uses a fresh whole-energy projection of this owner as the pickup
model's input and publishes the resulting energy through an explicit owner exchange.
That exchange's fractional and pending-loss rules are not established here. Existing
Inventory and adapters do not yet implement it. Until proved, integrated pickups
requiring this exchange are Unsupported; there must not be two writable live energies.
A start of play is not such an exchange: its energy enters Health only at the start, and
nothing reads the file's or the inventory's copy back into Health between starts.

## Rules

### PeriodicLoss

- kind: mechanic
- summary: accumulated periodic loss reduces energy, including fractional loss, once.
- params: none
- switch: fixed
- Running with NeitherSuit, pending loss no greater than current energy → current energy
  becomes the difference, pending loss becomes zero [C-zero, C-whole-loss,
  C-fraction-loss, C-borrow, C-fraction-equal, C-borrow-once, R-maintenance-current].
- Running with NeitherSuit, pending loss greater than current energy → current energy
  becomes zero whole and zero fraction, pending loss becomes zero [C-empty-clamp,
  C-zero-fraction-clamp, C-maximum-loss].
- checked: oracle (R-maintenance-current); constructed arithmetic contrasts
  (C-whole-loss, C-fraction-loss, C-borrow, C-fraction-equal, C-empty-clamp).

The difference is calculated exactly: `borrow = 1 if energy_fraction < pending_fraction
else 0`, `fraction = (energy_fraction - pending_fraction) mod 65536`,
`whole = energy_whole - pending_whole - borrow`. If `whole < 0`, both components are
zero. Consuming pending loss applies even when it was zero. The next frame
therefore cannot spend the same loss again. Restoring a snapshot taken before loss
repeats the loss; restoring one taken after it does not [C-restored-before-borrow,
C-restored-after-borrow].

### TailHit

- kind: mechanic
- summary: an eligible hit in Ceres takes its worth in energy and briefly protects Samus.
- params: none
- switch: fixed
- The frame's eligible impact worth `d`, with protection zero as the frame starts → subtract
  `d` from current whole energy with a floor of zero, keep the energy fraction and pending
  loss, and grant 96 frames of protection [R-tail-hit, C-tail-fraction-and-loss,
  C-tail-clamp, C-tail-after-expiry, R-steam-hit, C-steam-hit, C-hit-worth-40,
  C-hit-worth-most].
- No eligible impact, or protection still positive as the frame starts → keep current
  energy, pending loss and protection [R-tail-protected, C-tail-repeat, C-tail-last-frame,
  C-tail-no-impact, C-steam-protected].
- checked: oracle (R-tail-hit, R-tail-protected, R-steam-hit); constructed overlap during
  protection (C-tail-repeat, C-tail-last-frame, C-steam-protected).

A hit worth 0 takes no energy and still grants the 96 frames, so the frame after it
blocks the next hit as after any other [R-steam-hit, C-steam-hit, C-steam-protected].

### ProtectionTime

- kind: timing
- summary: protection spends one frame in each admitted frame, after the frame's hit.
- params: none
- switch: fixed
- An admitted frame → protection while drawn is the remaining protection after the frame's
  hit, and the frame leaves one frame less, with a floor of zero [R-tail-hit,
  R-tail-protected, C-tail-last-frame, C-tail-no-impact, C-steam-hit, C-steam-protected].
- checked: oracle (R-tail-hit, R-tail-protected, R-steam-hit); constructed expiry
  (C-tail-last-frame, C-tail-after-expiry).

### RingProtection

- kind: mechanic and timing
- summary: her protection is renewed at the end of a flashback ring contact.
- params: none
- switch: none
- The encounter offers ring protection `p` → replace the remaining protection with `p`.
  Current energy, pending loss and warning keep their values. The update yields no
  warning sound or protection-while-drawn output [R-ring-protection-contact,
  C-ring-protection-replaces].
- The encounter offers no ring protection → carry the existing health State forward from
  the actor's turn [C-ring-protection-absent].
- checked: oracle (R-ring-protection-contact); constructed (C-ring-protection-replaces,
  C-ring-protection-absent).

Health exposes `apply_ring_protection` on its State, taking an already validated
`ProtectionFrames` value. The caller invokes it when a grant is present. The grant is
independent of the protection already left.

### EnergyRefilled

- kind: mechanic
- summary: a refill fills her whole energy to her capacity and leaves everything else as it was.
- params: none
- switch: fixed
- A refill naming capacity `c` → whole energy `c`; the energy fraction, pending loss,
  warning and remaining protection stay as they are, and no warning sound is requested
  [R-flight-refills, C-refill-keeps-fraction, C-refill-keeps-protection,
  C-refill-above-capacity].
- checked: oracle (R-flight-refills); constructed from the source (the fraction,
  pending loss and protection, which the record holds at 0).

A refill is an owner update between frames, not an admitted frame: it applies in any
gameplay time and with any suit, and no other rule runs with it. Whole energy above
the capacity comes down to it. The warning stays On after a refill from low energy
[R-flight-refills]. After the flight's refill the Landing Site's start of play clears it
[R-landing-site-start], so the first admitted frame there requests None
[C-refill-then-frame].

### LowEnergyWarning

- kind: output
- summary: entering low energy requests a warning, leaving it requests silence.
- params: `warning_threshold`, whole energy count, reference `30`, allowed `0..32767`.
- switch: parameter
- Whole energy after the frame's hit and loss at most the threshold, with warning Off →
  warning becomes On and requests Start [C-borrow, C-threshold-low, C-adjusted-threshold, R-tail-hit,
  C-steam-hit].
- Whole energy after the frame's hit and loss greater than the threshold, with warning On →
  warning becomes Off and requests Stop [C-threshold-high].
- Warning already matches that comparison → warning stays as it is and requests None
  [R-maintenance-current, R-tail-protected, C-zero, C-warning-repeat, C-borrow-once,
  R-steam-hit, C-refill-then-frame].
- checked: oracle (R-maintenance-current); constructed threshold contrasts
  (C-threshold-low, C-threshold-high, C-warning-repeat, C-adjusted-threshold).

The warning uses whole energy alone: a fraction just below the next whole count does
not move its threshold. Warning state records the request even if audio rejects it.
Without a hit or loss, an Off warning requests Start at 29 or 30 whole energy. An On
warning requests Stop at 31. At 30 the warning can be On while Samus still takes her
ordinary [breathing loop](samus-appearance.md#breathing).

### PlayStarts

- kind: mechanic
- summary: each start of play starts her health at the whole energy she starts with, with
  nothing under way.
- params: none
- switch: fixed
- A start of play naming whole energy `e` → whole energy `e`, energy fraction 0, pending loss
  0 whole and 0 fraction, warning Off and protection 0, whatever State held before; no warning
  sound is requested [R-intro-creation, R-ceres-new-game, R-landing-site-start,
  C-start-empty, C-start-most, C-start-replaces].
- checked: oracle (R-intro-creation, R-ceres-new-game, R-landing-site-start, which records
  the warning's clearing); constructed at other energies (C-start-empty, C-start-most) and
  over a State with everything under way (C-start-replaces), which alone shows the clearing
  of the fraction, pending loss and protection, from the source.

Play starts on the intro's first frame, as Samus is created; as the new game begins in Ceres;
and as the Landing Site load begins after the flight to Zebes. A load of a saved file and an
attract demo reach the same start, and each is Unsupported until a record reaches it. Like a
refill a start is an owner update in place of an admitted frame: it applies in any gameplay time
and with any suit, and no other rule runs with it. The warning Off it leaves is judged on the
next admitted frame like any other, so a start at 30 or less requests Start then
[C-start-empty-then-frame].

## Order that matters

Within a frame the hit comes first, then periodic loss, then the warning, and
protection is spent last. So the warning judges the energy both the hit and the loss
left [R-tail-hit, C-tail-fraction-and-loss], and a hit leaves 95 frames of protection
at the frame's end and 96 while drawn [R-tail-hit]. The hit is judged on protection as
the frame starts: a frame that starts with one frame left blocks the hit and leaves
none, and a hit on the next frame lands [C-tail-last-frame, C-tail-after-expiry].

In the flashback the encounter gives `RingProtection` after the visible actor turn has
spent protection. The contact cut therefore carries the full grant. The first following
visible actor turn spends one frame [R-ring-protection-contact, R-ring-protection-next].
If a ring contacts after the actor has been hidden, the encounter still gives the grant
with no actor turn on that cut.

Each hitter's contact, Ridley's tail and the vents' touch, reads Health's State as the
frame starts. Appearance's animation reads current energy after the frame's hit and before its periodic loss, so on
the hit frame of R-tail-hit it sees 24, not 39. Health's outputs do not carry that
value yet (see the gap list).
Appearance's drawing and the HUD gauge read the energy the frame leaves; drawing also
reads protection while drawn. Health does not own Appearance's previous drawing energy,
the flash after damage or the gauge's last shown value.

## Missing capabilities

The [gap list](samus-health.gaps.md) distinguishes the bounded model from the rest of
H1. Whole energy above 32767 and negative or out-of-range pending loss are outside
admitted input ranges. The model is total for every admitted State and frame.
An unsupported integration admission leaves complete State untouched before the model
is called. Those admission contrasts earn no model-vector or null-gain credit.
No source crash is reproduced.

## Source references

- [src/health.rs](../../crates/clean/player/src/health.rs)
  - `RingProtection` (`State::apply_ring_protection`)
  - `EnergyRefilled` (`State`, `State::refilled`)
  - `LowEnergyWarning` (`PlayedFrame::warning_sound`, `REFERENCE_THRESHOLD_COUNT`,
    `REFERENCE_WARNING_THRESHOLD`, `HealthRules`, `HealthRules::REFERENCE`, `State`, `Warning`,
    `Warning::judged`, `WarningSound`)
  - `PeriodicLoss` (`BORROW`, `BORROWED_COUNT`, `EnergyAmount`, `EnergyAmount::ZERO`,
    `EnergyAmount::reduced_by`, `State`)
  - `PlayStarts` (`State`, `State::start_of_play`)
  - `ProtectionTime` (`PlayedFrame::protection_drawn`, `ProtectionFrames`,
    `ProtectionFrames::spent_one`, `State`)
  - `TailHit` (`EnergyAmount::less_whole`, `HIT_GRANT_FRAMES`, `Impact`, `ProtectionFrames`,
    `ProtectionFrames::HIT_GRANT`, `State`, `State::hit`)
- [tests/samus_health_vectors.rs](../../crates/clean/player/tests/samus_health_vectors.rs)
  - `EnergyRefilled` (`Refill`)
  - `LowEnergyWarning` (`excess_fractional_loss_clears_nonzero_starting_fraction`)
  - `PeriodicLoss` (`excess_fractional_loss_clears_nonzero_starting_fraction`)
  - `PlayStarts` (`PlayStart`)
