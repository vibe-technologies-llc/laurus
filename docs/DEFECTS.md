# Defects

What is shipped and wrong. `ROADMAP.md` explains the entries.

## Rendering

- [M] **A mirror lit by raster shows the sky with no fog before it** (`render.md`, `weather.md`): at noon it is 18 to 55 % brighter than traced, and more in thicker fog.
- [M] **What a pane mirrors is specks and streaks as it is played, traced** (`render.md`, *Reconstruction*): signs and lamps across the street of `scenes/street` stand in the bookshop's window as torn blobs with
  lines drawn out beside them, and the café's window under its awning is strewn with coloured dots, where settled both are clear. To see it: its views "Before the window of the books" and "Under the awning of the cafe", with `--walking 1.4`.
- [S] **Light that is hardly ever found comes back late as it is played** (`render.md`, *Reconstruction*): what a path may not bring is given back by how many finds tell of it, so after
  48 frames the still aisle and the lanterns of `intel-sponza` lack 10 to 12 % of all but their brightest light, where more frames bring it, and the slivers it comes in are given to all that lies about them.
- [S] **Blotches stand out where light is given back** (`render.md`): before the dark blue curtain of the arcade of Sponza hang soft pale patches, which were there before and
  are lifted with the rest since the ratio is greater where the picture is brighter. Over the terrace of `bistro-fog` the light of blocks of eight pixels strays by 0.019 where it strayed
  by 0.009 with 12 % of the light missing, and fog in a closed room lit by one small bright spot keeps 0.7 to 0.86 of its light.
- [S] **Faint bands on a ball in the rain** (`weather.md`): one of about a metre across shows them where it is wet.
- [S] **A dull mirror is up to twice as bright by raster as by paths where it reflects what is past the edge of the screen** (`render.md`): in the
  worst block of the picture of the `glanced` tests it finds 0.063 where paths find 0.030, likely because what the probes hold there is blurred more than what the surface gathers. Over
  the whole it is within 15 %.
- [S] **Half of what light paint with a gloss mirrors is lost as it is played** (`render.md`): white paint of a roughness up to 0.2 has 0.97 to 0.98 of the light of an even glow about it,
  still and walked, where settled it has all of it. A path takes its mirroring one time in ten, and is then likely held to three times what is about it (`SPARK`). Dark paint, which mirrors as much, has
  all of it.
- [M] **A small, very bright thing that glows lights a whole wall for some ten frames, by raster** (`render.md`, probes): the ray of a probe that meets what it lights beside it, as the inside of a shade about a globe, brings back
  far too much. To see it: `nits = 16000.0` in `materials/lit.toml` and `9000.0` in `materials/bulb.toml` of `scenes/street`, its bookshop rasterized with `--walking 1.4 --frames 256`. As the scene stands one flash is left, in the café's pane at
  about frame 188.
- [S] **By raster a lamp's glint in wet ground ends where the lamp's reach does** (`render.md`): `reach_of` asks what a dull surface would show, so the green cross of `scenes/street` leaves a shorter streak on the setts than traced.
- [S] **By raster a pane does not mirror what is behind the eye, and a puddle shows the far house as a black block** (`render.md`): both are seen in `scenes/street`.
- [S] **The sky in fog by night is blotchy as it is played, traced** (`render.md`): over `scenes/street`.

## Physics

- [M] **A solid turned out of the picture is felt in a flat scene as if it were not turned** (`breaking.md`, `physics.md`): a crate with a `pitch` and a
  `bearing` is drawn up to 0.2 m into the floor it stands on, and its pieces begin there and are pressed out. Mending it changes how every flat scene with
  such a thing is felt.
- [S] **A heap of very unequal weights may never sleep** (`breaking.md`, *A heap comes to rest*): with pieces a hundred times as heavy as others mixed among them at random, about one heap in three stays awake in 3D and costs what it does while it stirs.
- [S] **Water raised by its `place` alone does not wake what sleeps in it** (`water.md`, `physics.md`): a script or a lane that moves a `fluid` up over a heap at rest leaves it lying, until something else stirs it. `fluids.rs` looks for changes of the `Fluid` and its solid and of no place.
- [S] **Loose things balanced on something round never lie still in a flat scene** (`physics.md`, `breaking.md`): a plank on a barrel rocks ever wider, as pieces did
  before they were held back from rolling, which only they are.

## Network

- [M] **What loss does to a joined game** (`net.md`): its tests over a bad network hold at the one seed a game has (`SEED_OF_A_BAD_NETWORK`), and three fail at most others. Over twelve seeds at 100 ms each way and one datagram in twenty lost: a figure that falls
  limp jumps about a metre in one frame at eight (`a_figure_struck_on_the_host_falls_evenly_and_lies_the_same_for_who_joined`), a mark that fades vanishes with 0.13 to 0.63 of its fade left at ten (`the_first_marks_fade_there_as_on_the_host_once_there_are_too_many`), and the wheels of a car the host drives
  end up turned otherwise at four (`the_wheels_of_a_car_the_host_drives_turn_and_steer_for_who_joined`). A mark on a posed figure and tracks in snow for who joins late often fail too, by tight times in the tests as it seems.
- [S] **`laurus serve` of a project's folder fails** with *Is a directory* (`net.md`), where a window takes one.
