# Samus's turns in the intro fight

Mechanisms: none

The recorded controls decide the handoff and supply pad samples. Movement and
appearance decide the accepted pose and clip. This contract determines what the
room publishes and what its visible actor continues to do after the controls end.
Her first State here comes from her creation, which
[samus-intro-entry](samus-intro-entry.md#samusenterstheintro) reports: where she is made
and her cached radii.

**Reads.**
- Her creation (samus-intro-entry), and the pose samus-movement's
  [NewlyCreated](samus-movement.md#newlycreated) makes her in, in the shared `Pose`.
- The intro's room starts, and the previous centre each start's placement writes
  ([PlaceSamusInIntroRoom](world-intro-rooms.md#placesamusinintroroom)).
- For each turn, the scene phase the recorded controls began the turn in: the shared
  `ScenePhase` of [screens-playback](screens-playback.md) as its step on this turn starts,
  before BattleLocksOnLeft or DiscoveryReleasesSamus moves it. So the handoff's turn reads
  Battle, and the release turn reads Watch. The phase's place in its timeline is not read.
- The pose bodies (content), and the pose chooser's resolved choice and her pose after
  movement ([samus-movement](samus-movement.md#posefollows)).

**Leaves to others.**
- Her pose, position, pose choices, knockback and ordinary movement are samus-movement's.
- Her clip, its restart at a placement, animation, palette and cannon readiness are
  samus-appearance's.
- The answer her item controls give when they run (whether she can switch, the selection
  before and after) is interface-hud's ([CyclingItems](interface-hud.md#cyclingitems),
  [CancellingTheItem](interface-hud.md#cancellingtheitem), [Switching](interface-hud.md#switching)).
- Her energy and protection are samus-health's; her shots, cannon and cooldown are
  weapons-projectiles'.
- The pad, the handoffs and the phase are screens-playback's.
- Her centre, her selected item and the demo pad at a room start are world-intro-rooms'.
- The encounter and its ring contact are screens-flashback's.
- The frame's parity, and whether the fight is visible, are screens-intro's.

**Old code it replaces.** In `crates/game/src/production/played/intro_rooms.rs`:
- `Actor::created`'s carry: previous centre, pose history, radii (IntroSamusCreated); the
  selection is world-intro-rooms'.
- `Actor::sample_body` (SampleIntroBody).
- `Actor::stand_left`'s pose history shift (RememberIntroPose); its clip is samus-appearance's
  PlacedStandingLeft, its pose and choice writes samus-movement's.
- `State::start`'s previous centre write (RememberIntroPose's room-start arm).
- `State::actor_turn`'s history shift on a resolved choice (RememberIntroPose), and its item
  controls ran or skipped from a `controlled` flag (FinishIntroControlTurn's output; the
  answer inside a run is interface-hud's).
- `State::first_turn`'s body sample (SampleIntroBody). Its guards on a neutral pad and empty
  shots admit only the scoped first turn and carry no rule: the room start leaves the pad
  neutral (PlaceSamusInIntroRoom) and the fight starts with no shots
  ([weapons-projectiles](weapons-projectiles.md)).

In `crates/game/src/production/played/front_end/intro_actor.rs` and `intro_discovery.rs`:
- `Battle::actor_turn`'s order and the discovery turn's: sample, handoff placement, pad or
  neutral pad, cannon and item controls, movement (SampleIntroBody, RememberIntroPose,
  FinishIntroControlTurn and the order below). The `controlled` flag becomes the scene phase
  this model reads; the shots' update mode is FinishIntroControlTurn's output.
- `Actors::turn`: her turn, health tick and shots' update only while the fight is visible
  (screens-intro, unstated); its parity flipped for the encounter (screens-intro, unstated);
  its ring protection and push (samus-health and samus-movement, unstated); its weapons drawn
  only while visible and not hidden (screens-intro's "the fight visible" and its hide request).

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| Cached body radius | Pair of whole-pixel radii, supplied by her creation, then by the body content | Room replay, output |
| Pose history | Last two full poses (`Pose`) recorded by her creation, a resolved choice or explicit placement | Actor, appearance, output |
| Previous centre | Pair of signed 16.16 pixel coordinates, from her creation, then each room start's placement | Room replay, world-intro-rooms' placement, output |
| Item controls | Per turn, whether her item controls run or are skipped | samus-appearance's item controls, output |
| Shots' update | Per turn, the cannon and shots, or the shots only | weapons-projectiles, output |

Cells: quantities, units and readers. Her State is the radius, the pose history and the
previous centre. A turn's resolved choice and its scene phase are inputs.

### IntroSamusCreated

- kind: mechanic.
- summary: a newly created Samus remembers only where and how she was made, and the body
  size her creation gives her.
- params: none.
- switch: Fixed.
- Her creation arrives → her previous centre is where she is made, its fractions included.
  Both remembered poses are the pose samus-movement's
  [NewlyCreated](samus-movement.md#newlycreated) makes her in, taken as it comes. Her cached
  body radius is the creation's. Nothing of a State she had before carries over. In the intro
  every creation is at (0, 0) px with zero fractions, standing still facing the screen, with
  radii (0, 0) px [R-intro-created, C-created-afresh, C-created-left].
- The intro hides her until the fight's room start, and no turn of hers runs before it, so
  the room start finds these values. Its standing-left placement then makes facing the screen
  her older pose, and the cached radius stays (0, 0) px until her first visible turn samples
  it [R-room-after-creation, R-first-fight-turn].
- checked: oracle (R cases); constructed (C case).

### SampleIntroBody

- kind: timing.
- summary: show the body's size sampled before this turn's input and pose changes.
- params: none. The body's size is imported content.
- switch: Fixed.
- An unlocked turn begins → sample the radius for the pose at entry. Keep that
  sample through the rest of the turn [R-recoil-to-fall, R-fall-reselected, R-discovery-turn,
  R-discovery-release-turn, C-watch-samples-entry, C-off-turn, C-released-turn].
- The entry pose has no body content and the turn would sample it → report a missing body
  for that pose. Keep the cached radius and return no turn decision [C-unlocked-missing-body].
- A turn enters with the battle locked → carry the sampled radius without asking for a body
  [R-locked-stands, C-locked-body, C-locked-missing-body].
- checked: oracle (R cases); constructed (C case).

### RememberIntroPose

- kind: mechanic.
- summary: record resolved pose choices and explicit placements.
- params: none.
- switch: Fixed.
- The pose chooser resolves a pose → remember the result and shift the history by one. This
  includes a choice of the pose she already has, and a choice resolved on a locked turn
  [R-fall-reselected, C-locked-choice].
- Her pose carries on without a choice → keep both remembered poses [R-run-carries].
- The handoff or a room start places her standing left → record the placement in the pose
  history. Her clip at a placement is samus-appearance's
  [PlacedStandingLeft](samus-appearance.md#placedstandingleft), which reads this pose history,
  before the placement is recorded, as her last remembered pose [R-handoff-turn,
  C-lock-from-recoil, R-room-after-creation, R-discovery-room-start].
- A room start places her → her previous centre becomes the one the room's placement writes:
  [PlaceSamusInIntroRoom](world-intro-rooms.md#placesamusinintroroom) decides it from hers,
  the start's whole pixels with her fractions kept. The fight start makes it (155, 115) px and
  the discovery start (376, 147) px, both with zero fractions [R-room-after-creation,
  R-discovery-room-start].
- The handoff places her → her previous centre stays [R-handoff-turn].
- checked: oracle (R cases); constructed (C case).

### FinishIntroControlTurn

- kind: mechanic.
- summary: the phase a turn begins in decides whether it enters under recorded control, and so
  which of her item controls and weapons it runs.
- params: none.
- switch: Fixed.
- A turn begins in Battle, Approach or Watch → it enters unlocked. Her item controls run and
  her cannon and shots both update. This holds on the handoff, which begins in Battle,
  and on the discovery release, which begins in Watch
  [R-handoff-turn, R-discovery-turn, R-discovery-release-turn].
- A turn begins in Off or Released → it enters unlocked. These phases give the same two
  outputs when supplied to a turn [C-off-turn, C-released-turn].
- A turn begins in Battle Locked → it enters locked: her item controls are skipped and only
  her shots update [R-locked-stands, C-locked-choice].
- The item controls output is the run-or-skip decision. Interface-hud uses it to decide when
  to run. Samus-appearance reads the outcome of that run or skip [R-handoff-turn, R-locked-stands].
- checked: oracle (R cases); constructed (C case).

## Order that matters

Input and movement contact can supply pose choices. Room placement and the early
handoff can remember a pose before the ordinary choice resolves. A cut before the
actor turn leaves the sampled body and pose history at that point's values.

At the start of a turn, its entry phase decides the body sample and the item controls and
weapons outputs together. An unlocked turn samples the body for the entry pose before any
handoff or pose choice. A missing body stops the turn at this point. The handoff placement
follows the sample. The pad choice, cannon and item controls come next, then movement and
animation. On the handoff's turn the placement comes before the last ordinary choice, which
the recorded controls make on a neutral sample. On a locked turn the recorded pad is neutral
and supplies no new
choice; a choice pending from earlier stays available to movement's resolver until it is
replaced, and movement, animation, reactions and palette run as ever (samus-movement,
samus-appearance). Existing shots advance and the cannon cooldown carries
(weapons-projectiles).

On the discovery release turn, run samus-movement's
[PadChart](samus-movement.md#padchart) with playback's neutral pad and run the cannon and shots
under the decision made at the start of the turn. The running let-go row proposes her current
running pose. The release order in [screens-playback](screens-playback.md#order-that-matters)
skips the later movement and appearance update. The proposal stays pending and Samus carries her
pose and both remembered poses [R-discovery-release-turn].

The last visible room turn runs before the intro hides her and the shots. The previous
centre stays at the room's placement through each room.

## Source references

- [src/control.rs](../../crates/clean/samus_intro_turns/src/control.rs)
  - `FinishIntroControlTurn` (`Authority::of`, `ControlTurn`, module, `control_turn`)
- [src/state.rs](../../crates/clean/samus_intro_turns/src/state.rs)
  - `IntroSamusCreated` (`IntroTurnsState::created`)
  - `RememberIntroPose` (`IntroTurnsState::poses`, `IntroTurnsState::previous_centre`,
    `IntroTurnsState::start_room`, `PoseHistory`, `PoseHistory::remember`)
  - `SampleIntroBody` (`IntroTurnsState::radius`, `IntroTurnsState::sample_body`)
- [clean/types/src/item_controls.rs](../../crates/clean/types/src/item_controls.rs)
  - `FinishIntroControlTurn` (`ItemControls`)
