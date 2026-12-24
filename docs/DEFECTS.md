# Defects

What is shipped and wrong. `ROADMAP.md` explains the entries.

## Rendering

- [M] **A bright patch spreads over the picture as it is played, traced, near what shines under a low sun** (`render.md`, *Reconstruction*): within a few hundred frames it is 10 to 35 times too bright, where settled there is none. To see it: boxes of metal
  of a roughness of 0.34 with the sun 16 degrees up. What is given back for what a path may not bring is held to 32 times what is shown (`MOST_TIMES_WHAT_IS_SHOWN` in `restored.slang`), about where the patch ends, so that is where to look first.
- [S] **What seeps is mottled as it is played, and dimmer in a mirror** (`render.md`, *Light that seeps*): a slab of marble with a lamp behind it shows soft patches, and a mirror played shows about 12 % less of it. By raster a candle has soft bands down its side and a
  lamp behind a slab a spot that is too narrow. To see all of it: `scenes/skins.toml`.
- [S] **A small lamp behind what is very thick is spread too wide** (`render.md`, *Light that seeps*): through twenty times as far as light gets it is about a fifth too dim in the middle and too bright at the sides.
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

- [S] **A press to get in or out, or a landing, is lost with an outage of six steps** (`net.md`, *Who joined plays*): each is sent only in the six datagrams after it, some 100 ms, so the host never hears it where all six are lost and who joined is put back where they were.
  `Conditions` lose datagrams one by one and never several in a row on purpose, so no test shows it: they need a way to say an outage.
- [S] **A crate shoved at 30 frames a second wobbles by up to 9 cm** (`net.md`, *What one shoves*) as it is put right after two datagrams in a row are lost.
