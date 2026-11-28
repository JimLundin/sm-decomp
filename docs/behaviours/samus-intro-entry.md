# Samus at the start of the intro

The new file supplies Samus's inventory and controls. The intro's opening creates her
hidden actor for the played scenes, and applies the equipment that
[the intro](screens-intro.md) lends as it begins and takes back as it ends. Movement,
appearance, health and weapons keep their own State and their own rules once she exists.
This domain supplies the actor they take.

**Reads:** the chosen file's supplies, energy and control map, carried through file select and
options; the equipment change of the lend and the return (Memory and boundary); the start of
the intro's first frame.

**Leaves to others:** the amounts lent and returned are the intro's: 900 and 900 lent with the
default buttons, 0 and 0 returned with the player's own, in screens-intro's
[outputs](screens-intro.md#14-what-it-reports-outputs), sent by
[IntroBegins](screens-intro.md#introbegins) and [IntroEnds](screens-intro.md#introends). Placing
her in a flashback room and selecting its item are
[PlaceSamusInIntroRoom](world-intro-rooms.md#placesamusinintroroom)'s. Her pose history from the
handoff on is [RememberIntroPose](samus-intro-turns.md#rememberintropose)'s. The demo pad, neutral
at each scene's start, is [DemoReceivesScene](screens-playback.md#demoreceivesscene)'s, so this
domain holds no pad. Her appearance at creation is samus-appearance's
[initialization](samus-appearance.md#16-her-appearance-at-initialization). Her turns, shots,
missile debits and drawing in the played scenes are their owners'.

**Replaces:** the engine's own setup of the intro's actor, its default control map, and its
handling of the lend and the return.

Positions are signed 16.16 pixels. The two halves of a position are its whole pixel
and its fraction. A concealed actor can be saved and restored at a cut inside the
opening's first frame or while text is on screen.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Samus | Movement State and figure. Current centre in pixels, pose, speeds and what she remembers in movement's own types. | room start, samus-movement, samus-appearance |
| Her prior centre, prior pose, older pose and cached body radius | Position in pixels, two Poses and two whole-pixel radii | room start, samus-intro-turns, output |
| Her appearance | AppearanceState, including the clip's step and hold in frames and the cannon's remaining eligible control frames | room start, samus-appearance |
| Her health | Health State: energy and its fraction, pending loss, the warning and protection frames. Her energy as the previous frame left it, in whole energy. | weapons, fight, samus-appearance, output |
| Her shots and selected item | Weapons State, including shot slots, their retained fractions and cooldown frames. Selection in the item owner's type. | weapons, samus-appearance |
| Her supplies | Inventory counts and capacities, in whole units | weapons, run-progress, output |
| Her control map | Physical pad button per action: Shoot, Jump, Run, Cancel, Select, Aim down and Aim up. The four directions keep their own buttons. | weapons (the shoot button), IntroLendsHerEquipment, output |
| The player's control map | The map in use when the lend arrived, kept for the return | IntroLendsHerEquipment |
| Whether Samus exists | Not yet created, or created | SamusEntersTheIntro, IntroLendsHerEquipment |
| Whether Samus is shown | Hidden or shown, with the intro's draw order when shown | actor turn, drawing |

Cells: quantities, domain types and readers.

## Memory and boundary

Her State is every quantity of the table above. A caller can set each to any value the spec
allows and read it back, and so carry, save and restore her at any cut.

The domain's one input besides the frame is the **equipment change**, which arrives at most
once a frame:

| Field | Type and units |
| --- | --- |
| missile count | whole missiles, 0 to 65535 |
| missile capacity | whole missiles, 0 to 65535 |
| which map | the default control map or the player's own |

A change naming the default map is the lend, and one naming the player's own is the return.
The caller makes the change from screens-intro's lend and return events, field for field.
This domain reads nothing else of the intro.

### SamusEntersTheIntro

- kind: mechanic.
- summary: the intro readies Samus while the opening still hides her.
- params: none.
- switch: Fixed.
- New-file options hand on to the intro → carry the chosen file's supplies, energy, controls and
  settings into the opening. Samus doesn't exist yet [R-new-file, R-hand-on].
- The intro begins its first frame and Samus doesn't exist yet → create her hidden. Her centre and
  previous centre are (0, 0) px with zero fractions. She stands still on the ground facing the
  screen in her power suit. Her horizontal speed is 0, pointing right, and she has no dash, no
  vertical speed, no bounce and isn't dashing. Of what she remembers, she follows the pad, isn't
  seated, hasn't held jump, has no push under way and no getaway shove. The spent push's side is
  left. Her only pose choice is the pose she starts in, with none before it. Her latest travels
  are zero and her last drawn jump button is up. Her prior and older poses are the same pose
  facing the screen, and her cached radii are zero. Her appearance is samus-appearance's
  initialization: step 0 with no hold, and two eligible control frames left before the cannon
  follows selection. Her health takes the file's whole energy with fraction 0, and her energy
  before this frame is the same. No pending loss, no warning, no protection and no knockback. No
  item is selected. Every shot slot is empty with zero retained fractions, no shot counted and
  zero cooldown. Her supplies other than the lent missiles keep the file's values
  [R-opening-setup, C-opening-loan, C-fresh-motion].
- A cut inside the first frame after setup, or a later finished frame with Samus hidden
  through the page-one wait → carry her State, supplies and controls as they stand. Her
  movement, clips, item controls and weapons take no turn [R-opening-finished, R-page-one-wait,
  C-hidden-actor].
- checked: oracle (R cases); constructed (C cases).

### IntroLendsHerEquipment

- kind: mechanic.
- summary: the played scenes use the lent missiles and the default controls, and the player's
  controls come back when the intro ends.
- params: the default control map: Shoot X, Jump A, Run B, Cancel Y, Select Select, Aim down L,
  Aim up R. The amounts are the lend's and the return's.
- switch: Parameter, the default control map (params).
- The equipment change names the default map (the lend) → create Samus first if she doesn't exist
  yet (SamusEntersTheIntro). Set her missile count and capacity to the lent amounts, 900 and 900
  for the intro. Keep the control map in use as the player's map, and put the default control map
  in its place [R-opening-setup, C-opening-loan, A-default-map, A-default-map-player-default].
- The equipment change names the player's own map (the return), with Samus created → set her
  missile count and capacity to the returned amounts, 0 and 0 for the intro, whatever the file
  held before the lend. Put the player's map back. Her other State, supplies and the selected item
  stay as they are [R-return, C-return, C-loan-and-return].
- A return before Samus is created is outside these rules: the intro always lends first.
- checked: oracle (R cases); constructed (C and A cases).

## Order that matters

The first intro frame can cross an interrupt after Samus is created and the lend applied.
Complete the same frame with that actor, and don't create her or apply the lend again when the
frame completes. The press at the end of page one starts the fight room with the carried actor,
where PlaceSamusInIntroRoom places her and selects her item, and RememberIntroPose records the
standing-left pose; her pose from the text remains in her history until the first turn.
The weapons' shoot button in the played scenes is the Shoot button of the control map in use.
The return arrives on the intro's last frame. The count it replaces is what the fight's
missiles left.
