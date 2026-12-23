# Defects

What is shipped and wrong. `ROADMAP.md` explains the entries.

## Rendering

- [M] **A room lit by one small very bright spot goes nearly black as it is played** (`render.md`): what a path may bring at most is said by the meter, which reads the picture that
  limit has already darkened, so each pulls the other down. A closed room whose lamp lights a spot of its ceiling 0.3 m off keeps 0.003 of its light after 48 frames metered and 0.0004 after
  192, and 0.98 with no limit. The arcade of Sponza loses 43 % of its light to the same limit and is held there. The meter might be told how much was held away.
- [S] **A dim wall beside far lanterns comes out short of light as it is played** (`render.md`, *Reconstruction*): within 20 pixels of one it has 0.86 to 0.93 of what it should, in the small
  scene of the `leaking` tests, which look for too much light alone.
- [M] **A mirror lit by raster shows the sky with no fog before it** (`render.md`, `weather.md`): at noon it is 18 to 55 % brighter than traced, and more in thicker fog.
- [S] **Faint bands on a ball in the rain** (`weather.md`): one of about a metre across shows them where it is wet.
- [S] **A dull mirror is up to twice as bright by raster as by paths where it reflects what is past the edge of the screen** (`render.md`): in the
  worst block of the picture of the `glanced` tests it finds 0.063 where paths find 0.030, likely because what the probes hold there is blurred more than what the surface gathers. Over
  the whole it is within 15 %.
- [S] **Half of what light paint with a gloss mirrors is lost as it is played** (`render.md`): white paint of a roughness up to 0.2 has 0.97 to 0.98 of the light of an even glow about it,
  still and walked, where settled it has all of it. A path takes its mirroring one time in ten, and is then likely held to three times what is about it (`SPARK`). Dark paint, which mirrors as much, has
  all of it.

## Physics

- [M] **A solid turned out of the picture is felt in a flat scene as if it were not turned** (`breaking.md`, `physics.md`): a crate with a `pitch` and a
  `bearing` is drawn up to 0.2 m into the floor it stands on, and its pieces begin there and are pressed out. Mending it changes how every flat scene with
  such a thing is felt.
- [S] **Loose things balanced on something round never lie still in a flat scene** (`physics.md`, `breaking.md`): a plank on a barrel rocks ever wider, as pieces did
  before they were held back from rolling, which only they are.
