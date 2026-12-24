# Defects

What is shipped and wrong. `ROADMAP.md` explains the entries.

## Rendering

- [S] **What seeps is mottled as it is played, and dimmer in a mirror** (`render.md`, *Light that seeps*): a slab of marble with a lamp behind it shows soft patches, and a mirror played shows about 12 % less of it. By raster a candle has soft bands down its side and a
  lamp behind a slab a spot that is too narrow. To see all of it: `scenes/skins.toml`.
- [S] **A small lamp behind what is very thick is spread too wide** (`render.md`, *Light that seeps*): through twenty times as far as light gets it is about a fifth too dim in the middle and too bright at the sides.
- [M] **What is mirrored is strewn with bright specks as it is played, by raster** (`render.md`, *Rasterized lighting*): on wet setts and in panes under small bright lamps and signs, and the streak of the green cross on the setts is far shorter than settled, where it is as long
  as traced if dimmer. To see it: `scenes/street`, "Under the awning of the cafe" and "Down the street", with `--walking 0.7`.
- [M] **Thick fog under a low sun is too bright by raster** (`render.md`, *Rasterized lighting*): where one sees 100 m, dull ground is 28 % brighter than traced and a mirror of the sky 36 %. In fog of a kilometre at noon the sky in a mirror is 8 % too dark, 17 % in the worst block.
- [S] **Dust beside a lamp's stencil is too bright by raster, and a test fails on it** (`render.md`): since what is mirrored is followed by a ray,
  `a_stencil_and_a_profile_hang_in_dust_and_are_given_back_by_raster_as_traced` fails every time. Of sixteen blocks three dark ones are 54, 31 and 18 %
  brighter than traced, the rest within 8 %. Not looked into: the light around is now weighed by how far the fog scatters ahead (`turnedBy`),
  which is the first thing to try.
- [S] **No fog lit by lamps lies before what is mirrored by raster** (`render.md`): it is lit there by the sun and the probes alone.
- [M] **What a pane mirrors is specks and streaks as it is played, traced** (`render.md`, *Reconstruction*): signs and lamps across the street of `scenes/street` stand in the bookshop's window as torn blobs with
  lines drawn out beside them, and the café's window under its awning is strewn with coloured dots, where settled both are clear. To see it: its views "Before the window of the books" and "Under the awning of the cafe", with `--walking 1.4`.
- [S] **Light that is hardly ever found comes back late as it is played** (`render.md`, *Reconstruction*): what a path may not bring is given back by how many finds tell of it, so after
  48 frames the still aisle and the lanterns of `intel-sponza` lack 6 to 8 % of all but their brightest light, where more frames bring it, and the slivers it comes in are given to all that lies about them.
- [S] **Blotches stand out where light is given back** (`render.md`): before the dark blue curtain of the arcade of Sponza hang soft pale patches, which were there before and
  are lifted with the rest since the ratio is greater where the picture is brighter. Of blocks of eight pixels, 154 in ten thousand are more than half too bright in the aisle of `intel-sponza` walked, and 53 before its
  lanterns. The terrace of `bistro-fog` lacks 9 % of its light after 48 frames, and fog in a closed room lit by one small bright spot keeps 0.7 to 0.86 of its light.
- [S] **Faint bands on a ball in the rain** (`weather.md`): one of about a metre across shows them where it is wet.
- [S] **Half of what light paint with a gloss mirrors is lost as it is played** (`render.md`): white paint of a roughness up to 0.2 has 0.97 to 0.98 of the light of an even glow about it,
  still and walked, where settled it has all of it. A path takes its mirroring one time in ten, and is then likely held to three times what is about it (`SPARK`). Dark paint, which mirrors as much, has
  all of it.
- [M] **A small, very bright thing that glows lights a whole wall for some ten frames, by raster** (`render.md`, probes): the ray of a probe that meets what it lights beside it, as the inside of a shade about a globe, brings back
  far too much. To see it: `nits = 16000.0` in `materials/lit.toml` and `9000.0` in `materials/bulb.toml` of `scenes/street`, its bookshop rasterized with `--walking 1.4 --frames 256`. As the scene stands one flash is left, in the café's pane at
  about frame 188.
- [S] **The sky in fog by night is blotchy as it is played, traced** (`render.md`): over `scenes/street`.

## Interface

- [S] **Words for none are never shown where a language does not count by them** (`interface.md`, *Words in every language*): `zero` of `coins.have` in English in `scenes/market`, and of `done.line` in English and Spanish in `scenes/parkour`, stand in
  their tables and `other` is said for 0, as CLDR has it. Either a form `zero` is said for 0 in every language, or the tables lose theirs and are told of it.
- [S] **The row of apples in `scenes/market` is squeezed to a letter a line where its words are longer**: seen with `--language en-XA`.
- [S] **`done.line` in Spanish of `scenes/parkour` has no form `many`**, for whole millions of falls: `laurus words scenes/parkour` says so and fails. Somebody who speaks it is to say the form.

## Physics

- [S] **A few heaps of very unequal weights stay awake in 3D** (`breaking.md`, *A heap comes to rest*): of 516 pieces, some 30 to 100 times as heavy as others, one to three heaps in a hundred never sleep. A chip is wedged between two heavy ones or was pressed through the
  ground, and single pieces are still thrown at tens of metres a second or more. A thousand times as heavy is not held at all.
- [S] **A heap of several models may settle again once loaded** (`physics.md`, *What slept when saved*): a sleeper whose form is not made yet joins only once it is, and its first touch wakes those that lay down before it. Read in the code and seen by
  no test. The sleepers of one heap are to wait for one another.

## Animation

- [S] **What swings on who halts hard in a wind strays between frame rates** (`motion.md`, *What swings after*): for a moment just after the halt the tip of a chain was 10.5 cm apart at 30, 60 and 144 frames a second, where the test, which does not look at that
  moment, holds it to 8.
- [S] **A limb pressed hard through a chain flips it to its other side** (`motion.md`, *What swings after*), where it lies between two others.
- [S] **A worn clip may lose the hips' own travel** (`motion.md`, *Clips of another model*): where both skeletons have a node of the same name above the hips, as Blender's armature object is, the place goes to that one and what the hips do of themselves is lost.
