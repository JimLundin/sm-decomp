# Samus's turns in the intro fight

The recorded controls decide the handoff and supply pad samples. Movement and
appearance decide the accepted pose and clip. This contract determines what the
room publishes and what its visible actor continues to do after the controls end.
Her first State here comes from her creation, which
[samus-intro-entry](samus-intro-entry.md#samusenterstheintro) reports: where she is made,
how she stands and her cached radii.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| Cached body radius | Pair of whole-pixel radii, supplied by her creation, then by the body content | Room replay, output |
| Pose history | Last two full poses recorded by her creation, a resolved choice or explicit placement, including facing and action | Actor, appearance, output |
| Resolved choice | Optional result from the actor's chooser | RememberIntroPose |
| Previous centre | Pair of signed 16.16 pixel coordinates, from her creation, then the room's placement | Room replay, output |
| Control authority | Whether the turn entered under recorded control or already locked | Room, weapons, appearance |

Cells: quantities, units and readers.

### IntroSamusCreated

- kind: mechanic.
- summary: a newly created Samus remembers only where and how she was made, and has no body
  size yet.
- params: none.
- switch: Fixed.
- Her creation arrives → her previous centre is where she is made, its fractions included.
  Both remembered poses are the pose she is made in: standing still, facing the creation's
  way, the pose samus-movement's [NewlyCreated](samus-movement.md#newlycreated) gives her.
  Her cached body radius is the creation's. Nothing of a State she had before carries over.
  In the intro every creation is at (0, 0) px with zero fractions, facing the screen, with
  radii (0, 0) px [R-intro-created, C-created-afresh, C-created-left].
- The intro hides her until the fight's room start, and no turn of hers runs before it, so
  the room start finds these values. Its standing-left placement then makes facing the screen
  her older pose, and the cached radius stays (0, 0) px until her first visible turn samples
  it [R-room-after-creation, R-first-fight-turn].
- checked: oracle (R cases); constructed (C case).

### SampleIntroBody

- kind: mechanic.
- summary: show the body's size sampled before this turn's input and pose changes.
- params: none. The body's size is imported content.
- switch: Fixed.
- A visible turn enters under recorded control → sample the radius for the pose at
  entry. Keep that sample through the rest of the turn [R-recoil-to-fall, R-fall-reselected].
- A visible turn enters already locked → carry the sampled radius [R-locked-stands, C-locked-body].
- checked: oracle (R cases); constructed (C case).

### RememberIntroPose

- kind: mechanic.
- summary: record resolved pose choices and explicit placements.
- params: none.
- switch: Fixed.
- The pose chooser resolves a pose → remember the result and shift the history by one. This includes a choice of the pose she already
  has [R-fall-reselected].
- Her pose carries on without a choice → keep both remembered poses [R-run-carries].
- The handoff or a room start places her standing left → record the placement in the pose
  history. Her clip at a placement is samus-appearance's
  [PlacedStandingLeft](samus-appearance.md#placedstandingleft), which reads this pose history,
  before the placement is recorded, as her last remembered pose [R-lock-handoff,
  C-lock-from-recoil, R-room-after-creation, R-discovery-room-start].
- checked: oracle (R cases); constructed (C case).

### FinishIntroControlTurn

- kind: mechanic.
- summary: continue the visible actor and her shots while the battle closes.
- params: none.
- switch: Fixed.
- The standing-left handoff arrives during a controlled turn → apply the placement
  before the last ordinary choice from the pad, cannon controls, movement and animation.
  Use the sample the handoff supplies on this turn [R-lock-handoff].
- A visible turn begins locked → advance existing shots, carry the cannon cooldown
  and skip item controls. Run ordinary movement, animation, reactions and palette.
  The recorded pad supplies no new choice. A pending choice from earlier is available to
  the resolver until it is replaced. The movie's pad during these turns is neutral
  [R-locked-stands].
- checked: oracle (R cases).

## Order that matters

Input and movement contact can supply pose choices. Room placement and the early
handoff can remember a pose before the ordinary choice resolves. A cut before the
actor turn leaves the sampled body and pose history at that point's values. The
last visible room turn runs before the intro hides her and the shots. The previous
centre stays at the room's placement through the fight.
