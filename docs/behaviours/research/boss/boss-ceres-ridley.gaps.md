# Ceres Ridley and the escape: gaps

## Figure migration (#1176)

- **Vent contact.** The placed vent and each puff use their own imported figure
  for contact and drawing. The placed figure has a point of contact even though
  it has no visible pieces. Changing the facing or growing the puff's box changes
  the played contact in both escape corridors.
- **Multipart body.** Ridley uses the imported parts and ordered boxes. Each part
  makes a separate wrapping offer under [BodyParts](../../boss/boss-ceres-ridley.md#bodyparts).
  The prepared and displayed body span at cut 1083 supplements the fight checks
  at cuts 682 and 702. Contact and shot reactions for the body remain open.

## Warning subtitles

The Japanese warning arms a subtitle delay while the English cells advance.
The [warning model](../../boss/boss-ceres-ridley.md#part-4c-4-the-self-destruct-warning)
covers coincident lettering, cancellation and the resulting rest in constructed
cases. Both qualified recordings use English. Played admission rejects Japanese
until its subtitle art, timing and foreground writes have an independent replay.

## Ceres door rows (#1155)

- **Getaway wall restored with extra time.** A caller can restore a getaway wall with
  a positive wait beyond its authored one-run hold. The engine retains the presentation
  through the restored wait, then reads the stage on its next show. The cartridge
  updates wall visibility before the wait counts down. The native control at
  `chain-any-0006-E0B5` cut 1586, slot 2, holds the previously visible wall for a second
  run and still hides it on the first escape turn. The retained behavior keeps it
  visible through that first countdown and hides it on the next turn. The stock
  one-run holds agree on every observed turn. See
  [DoorProgramRestores](../../boss/boss-ceres-ridley.md#doorprogramrestores)
  and `DP-side-wall-long-hold`.

## Ridley's roar and takeoff rows (#1155)

- **Early takeoff from a restored live roar.** The existing semantic state admits
  zero phase wait on a held roar picture. The next turn selects takeoff and
  reports roaring false. In both native routes, forcing expiry at cut 701 while
  the jaws are wide starts takeoff on that cut but leaves the native roaring latch
  set, including during lift at 713. Preserve the clean projection on this
  synthetic restore. `FP-roar-live-exit` carries a Wide restore through its
  quiet handoff. On the stock routes the roaring latch clears at 732 and takeoff
  starts at 867. See [Roars](../../boss/boss-ceres-ridley.md#roars) and
  [RidleyPictureRestores](../../boss/boss-ceres-ridley.md#ridleypicturerestores).
- **Extended restored takeoff picture on retreat.** The existing ordinary flight opportunity
  stops takeoff picture work on the turn that selects a retreat. A synthetic held picture can
  survive to that turn. With a longer raised hold, the native interpreter installs its final
  resting look on retreat cut 994 on both routes. The carried clean picture keeps the restored
  raised show. `FP-takeoff-flight-exit` uses the existing low-energy flight
  decision and carries that show into the next eligible retreat turn. The stock
  takeoff rows reach their settled presentation before retreat. See
  [TakesOff](../../boss/boss-ceres-ridley.md#takesoff) and `FP-takeoff-flight-exit`.

## The ordinary held baby's program (#1155)

- **Forcing the baby's own speed during an ordinary hold.** The known held-baby
  opportunities use the arm-held position and a zero own vertical velocity. A
  private control supplies nonzero own velocity only at the midpoint gate on
  cut 25 of both fight routes. Native takes the first glow and cue there,
  independent of parity, and the baby's position still follows Ridley. The
  retained held-baby program keeps its ordinary fidget progression on this
  unsupported synthetic state. The baby has no own-velocity input in this
  scope. Ridley's movement and hops still update the held position. See
  [BabyHeld](../../boss/boss-ceres-ridley.md#babyheld) and
  [BabyCries](../../boss/boss-ceres-ridley.md#babycries).

## Steam vent picture rows (#1155)

- **Partial vent population during a room load.** On `chain-any-0010-DF8D`
  cut 222 the native clear has removed ten ordinary vents and still carries
  slot 10. It removes that slot on 223 and installs the eleven mounted vents
  on 225. None receives a vent turn on these cuts. The existing
  [replacement boundary](../../enemy/actor-slots.md#replaceroomoccupants) uses the complete
  installed population. Keep that boundary for the vent cursor migration.

## Elevator pad picture rows (#1155)

- **Pad and cover in published sprites.** Native draws both after their first
  opportunity. The existing clean pad turn returns their figure receipt but
  the played caller carries its state and height only. This slice verifies
  the picture rows at `PadAndCoverStep::figures`. Native prepared and physical
  table comparisons are observer evidence for the drawing owner.
- **Out-of-range initial wait.** A synthetic native wait of 32,769 immediately
  lowers her once and carries 32,768, which the next turn counts down. The
  existing bounded pad wait rejects the out-of-range input. The maximum
  admitted 32,768 holds her height on that first turn in both the native
  control and the clean model.

## Shaft overlay picture rows (#1155)

- **Hidden picture bookkeeping.** Native still runs its invisible actor's
  figure list on the hide turn and later lights turns. The clean phase
  uses a retired picture and carries no active cursor. Both remain
  absent from the draw queue. Compare visible intent, lights and actor
  clock across the boundary.
- **Before the first picture turn.** Native placement flags admit the
  overlay to the interaction list until the entry command sets it
  intangible. The first stock scans call neither touch nor shot effects.
  The native effects themselves return immediately. The clean overlay
  has no contact or movement box. A movement query artificially aimed at
  the fresh occupant while it is still in the list is outside the
  admitted placement-to-first-turn sequence.
- **Backwards stage at rumble finish.** Forcing a return to Calm just for
  the final native rotation test hides the figure without setting the
  rotation flag. The clean rumble finish retains its existing rotation
  request. Normal progression has reached Escape before the rumble arms.
