# Derived scenario seeds

The re-lock derives these scenarios from a movie cut. The seed definitions give the base cut
and every edit. [Seed definitions](../tools/src/sm_tools/oracle/core/scenario_seeds.py)

- `coverage-metroid-ice` freezes a Metroid and follows with ordinary missiles. Samus has the
  screw attack unequipped.
- `coverage-metroid` lets the Metroid latch on and drain Samus with the screw attack unequipped.
- `coverage-botwoon` gives Samus enough energy to survive Botwoon's spit with the controls released.
- `draygon-repel` gives Samus full energy and reserves to survive Draygon's whole grab in the
  100% fight. The movie changes the selected item, so the recipe reselects the grapple.
- `one-energy-crocomire` makes the first hit in Crocomire's room fatal. Samus survives the
  recorded movie inputs on hardware.
- `crystal-flash` puts Samus at the Landing Site late in the game with under 51 energy, empty
  reserves and at least ten of each ammunition type after she lays the bomb.
- `oum-roll` places Samus beside the first Oum, which the movie route passes at a distance.
- `tatori-touch` fills Samus's energy so she survives touching the turtles. The movie enters
  the room with one energy.
- `ridley-swoop` gives Samus full energy and sets Ridley's health in enemy slot 0 to 9,000.
  Ridley swoops at half health.
- `wrecked-ship-hand` places Samus on the Chozo hand in the Bowling Alley after Phantoon.
- `kihunter-wings` places Samus beside the left kihunter in the top corridor of the Crateria
  kihunter room. Her power beam wounds it and its wings fall.
- `etecoon-tunnel-jump` moves the etecoon in enemy slot 10 on route 2 ahead of Samus at the
  top of Green Brinstar's main shaft. The scenario sets its position (`$11FA`, `$11FE`),
  instruction list (`$1212`, `$A7:E854` for hopping left), instruction timer (`$1214`),
  run speed (`$122C`), timer (`$1230`) and function (`$1232`, `$A7:EE3E` for hopping until
  Samus approaches). The movie route skips the climb where it demonstrates the tunnel jump.
- `lower-norfair-hand` places Samus on the power bomb blocks covering the acid statue's hand.
  The scenario gives her the space jump before the movie route acquires it.
- `special-beam-{wave,ice,spazer,plasma}` equips charge and one other beam and selects
  power bombs. Releasing the charge fires that beam's special attack at the Landing Site.
- `dachora` places Samus on the floor beside the dachora. The movie enters from above before
  acquiring the speed booster.
- `one-energy-save` saves in the any% movie's Norfair save room (`B167`). The first hit outside
  kills Samus so the game over menu reloads the save.
