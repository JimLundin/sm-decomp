# Samus at the start of the intro

[Example vectors](../../../scenarios/vectors/samus-intro-entry.toml)

Mechanisms: none

The new file supplies Samus's supplies, energy, controls and settings. The intro's lend creates
her for the played scenes, and this domain applies the equipment that
[the intro](../screens/screens-intro.md) lends as it begins and takes back as it ends. This domain
decides
where and how she is made and reports it. Movement, appearance, health and weapons each make
their own State from that report, and keep their own rules once she exists.

**Reads:** two inputs, stated in Memory and boundary: the file the intro begins with, as file
select makes it and options hand it on, and the equipment change of the lend and the return.

**Leaves to others:** the amounts lent and returned are the intro's: 900 and 900 lent with the
default buttons, 0 and 0 returned with the player's own, in screens-intro's
[outputs](../screens/screens-intro.md#14-what-it-reports-outputs), sent by
[IntroBegins](../screens/screens-intro.md#introbegins) and
[IntroEnds](../screens/screens-intro.md#introends). Whether
she is shown is [screens-intro](../screens/screens-intro.md)'s: the opening hides her, the fight
shows her
until its dissolve hides her. Her draw order in the discovery is
[screens-discovery](../screens/screens-discovery.md)'s. Her gear, owned and in use, is
[run-progress](../run/run-progress.md#11-what-she-has)'s; the file carries it and this domain
neither
reads nor writes it. Her motion, appearance, health and shot slots, from her creation on, are
their owners' (Her fresh State, below). Placing her in a flashback room and selecting its item
are [PlaceSamusInIntroRoom](../world/world-intro-rooms.md#placesamusinintroroom)'s. Her pose history
from
the handoff on is [RememberIntroPose](samus-intro-turns.md#rememberintropose)'s. The demo pad,
neutral at each scene's start, is
[DemoReceivesScene](../screens/screens-playback.md#demoreceivesscene)'s, so this domain holds no
pad. Her
turns, shots, missile debits and drawing in the played scenes are their owners'.

Positions are signed 16.16 pixels. The two halves of a position are its whole pixel
and its fraction.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Her supplies | Inventory counts and capacities, in whole units: the energy capacity, and a count and a capacity each of missiles, super missiles, power bombs and reserve energy | weapons, run-progress, output |
| Her settings | The options' settings the file carries, moonwalk among them, in the options' own type | samus-movement (moonwalk), output |
| Her control map | A pad button per action as the file binds it, the same type as the file's map: Shoot, Jump, Run, Cancel, Select, Aim down and Aim up. The four directions keep their own buttons. | weapons (the shoot button), IntroLendsSamusEquipment, output |
| The player's control map | The map in use when the first lend arrived, kept for the return, the same type as the file's map | IntroLendsSamusEquipment |
| Whether Samus exists | Waiting, holding the file's whole energy, or created | SamusEntersTheIntro, IntroLendsSamusEquipment |

Cells: quantities, domain types and readers.

## Memory and boundary

Her State is every quantity of the table above. A caller can set each to any value the spec
allows and read it back, and so carry, save and restore it at any cut. Once she is created, her
energy is samus-health's, not this domain's.

The domain has two inputs besides the frame. Each arrives at most once a frame.

The **file** the intro begins with: her energy and its capacity, her other supplies (each count
and capacity), her control map and her settings. File select makes it, and options hand it on
with the settings the player chose there. It arrives before Samus exists.

The **equipment change**:

| Field | Type and units |
| --- | --- |
| missile count | whole missiles, 0 to 65535 |
| missile capacity | whole missiles, 0 to 65535 |
| which map | the default control map or the player's own |

A change naming the default map is the lend, and one naming the player's own is the return.
The lend and return events from screens-intro each carry this domain's
`player::intro_entry::state::EquipmentChange`.
This domain reads nothing else of the intro.

The domain has one output, **her creation**, on the frame the lend creates her and on no other:

| Field | Type and units | At every creation | Read by |
| --- | --- | --- | --- |
| where she is made | her centre: a position in pixels | the same: (0, 0) px with zero fractions | samus-movement, samus-intro-turns (previous centre), world-intro-rooms |
| how she stands | the way she faces, standing still: left, right or the screen | the same: the screen | samus-movement, samus-appearance, samus-intro-turns (prior and older pose: standing still, facing that way) |
| her energy | whole energy, the file's | differs: the file's | samus-health, samus-appearance (her energy before this frame) |
| her selected item | the item owner's selection | the same: no item selected | weapons, samus-appearance |
| her cached body radii | two whole-pixel radii | the same: both zero | samus-intro-turns |

She is only ever made standing still, so how she stands is the way she faces. Her energy is
the one field that differs between creations. A model may hold the other four once, and each
reader still reads them from the creation.

## Her fresh State

Each owner makes its own State for a newly created Samus from her creation. This domain states
none of those values.

- Appearance: samus-appearance's
  [initialization](samus-appearance.md#16-her-appearance-at-initialization).
- Shot slots: weapons-projectiles' [NewlyCreated](../weapons/weapons-projectiles.md#newlycreated):
  every
  slot free with zero retained fractions, no shot counted and zero cooldown.
- History: samus-intro-turns' [IntroSamusCreated](samus-intro-turns.md#introsamuscreated),
  taking her previous centre, both remembered poses and cached radii from her creation.
- Her energy before this frame: samus-appearance's
  [initialization](samus-appearance.md#16-her-appearance-at-initialization), whose kept drawing
  energy is the creation's energy.
- Motion: samus-movement's [NewlyCreated](samus-movement.md#newlycreated), taking the
  place and the facing of her creation.
- Health: samus-health's [PlayStarts](samus-health.md#playstarts), a start of play naming the
  creation's energy.

### SamusEntersTheIntro

- kind: mechanic.
- summary: the intro readies Samus while the opening still hides her.
- params: none.
- switch: Fixed.
- The file arrives → set her supplies, control map and settings to the file's, and hold the
  file's whole energy. Samus is waiting [R-new-file, R-hand-on].
- The lend arrives and Samus is waiting → report her creation. She is made at (0, 0) px with
  zero fractions, standing still and facing the screen, with no item selected and cached
  radii zero, the same at every creation. Her energy is the held energy, the one field that
  differs between creations. This is the only way she is created, and the lend comes
  on the intro's first frame. Samus is created. IntroLendsSamusEquipment then applies the lend
  [R-opening-setup, C-opening-loan, C-lend-amounts].
- A frame or cut with neither input → keep her State, and report no creation
  [R-opening-finished, R-page-one-wait, C-hidden-actor].
- checked: oracle (R cases); constructed (C cases).

### IntroLendsSamusEquipment

- kind: mechanic.
- summary: the played scenes use the lent missiles and the default controls, and the player's
  controls come back when the intro ends.
- params: the default control map, in the file's binding's buttons: Shoot X, Jump A, Run B,
  Cancel Y, Select Select, Aim down L, Aim up R. In the reference, these are the buttons a new
  file's control map holds ([ChooseFile](../run/save-files.md#choosefile)). The amounts are the
  change's.
- switch: Parameter, the default control map (params).
- The lend arrives and Samus was waiting → after SamusEntersTheIntro creates her, set her
  missile count and capacity to the lent amounts, 900 and 900 for the intro. Keep the control
  map in use as the player's map, and put the default control map in its place
  [R-opening-setup, C-opening-loan, C-lend-amounts, A-default-map,
  A-default-map-player-default].
- The lend arrives with Samus already created → set her missile count and capacity to the lent
  amounts and put the default control map in use. The player's map already kept stays as it
  is, and she is not created again [C-lend-again].
- The return arrives with Samus created → set her missile count and capacity to the returned
  amounts, 0 and 0 for the intro, whatever the file held before the lend. Put the player's map
  back. Her other supplies and settings stay as they are [R-return, C-return,
  C-loan-and-return, C-return-amounts].
- A return while Samus is waiting is outside these rules: the intro always lends first.
- checked: oracle (R cases); constructed (C and A cases).

## Order that matters

The first intro frame can cross an interrupt after Samus is created and the lend applied.
Complete the same frame with her owners' States made from that creation, and don't create her
or apply the lend again when the frame completes. The press at the end of page one starts the
fight room with her owners' States as the opening left them, where PlaceSamusInIntroRoom places
her and selects her item, and RememberIntroPose records the standing-left pose. The weapons'
shoot button in the played scenes is the Shoot button of the control map in use. The return
arrives on the intro's last frame. The count it replaces is what the fight's missiles left.

## Source references

- [src/intro_entry/entry.rs](../../../crates/clean/player/src/intro_entry/entry.rs)
  - `SamusEntersTheIntro`
- [src/intro_entry/lending.rs](../../../crates/clean/player/src/intro_entry/lending.rs)
  - `IntroLendsSamusEquipment`
- [src/intro_entry.rs](../../../crates/clean/player/src/intro_entry.rs)
  - `IntroLendsSamusEquipment` (`IntroEntryState::receive`)
  - `SamusEntersTheIntro` (`IntroEntryState::receive`)
- [src/intro_entry/rules.rs](../../../crates/clean/player/src/intro_entry/rules.rs)
  - `IntroLendsSamusEquipment` (`IntroEntryRules::default_map`)
- [clean/player/src/intro_entry/state.rs](../../../crates/clean/player/src/intro_entry/state.rs)
  - `SamusEntersTheIntro` (`Creation::CENTRE`, `Creation::FACING`, `Creation::RADIUS`,
    `Creation::SELECTION`)
- [clean/types/src/save_files.rs](../../../crates/clean/types/src/save_files.rs)
  - `IntroLendsSamusEquipment` (`default_controls`)
