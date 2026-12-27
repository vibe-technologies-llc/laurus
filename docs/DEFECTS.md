# Defects

What is shipped and wrong. `ROADMAP.md` explains the entries.

## Rendering

- [S] **What seeps is mottled as it is played, and dimmer in a mirror** (`render.md`, *Light that seeps*): a slab of marble with a lamp behind it shows soft patches, and a mirror played shows about 12 % less of it. By raster a candle has soft bands down its side and a
  lamp behind a slab a spot that is too narrow. To see all of it: `scenes/skins.toml`.
- [S] **A small lamp behind what is very thick is spread too wide** (`render.md`, *Light that seeps*): through twenty times as far as light gets it is about a fifth too dim in the middle and too bright at the sides.
- [M] **What is mirrored is strewn with bright specks as it is played, by raster** (`render.md`, *Rasterized lighting*): on wet setts and in panes under small bright lamps and signs, and the streak of the green cross on the setts is far shorter than settled, where it is as long
  as traced if dimmer. To see it: `scenes/street`, "Under the awning of the cafe" and "Down the street", with `--walking 0.7`.
- [M] **Thick fog is too dark traced** (`render.md`, *Eight bounces do not settle thick fog*): where one sees 100 m, the 8 bounces of a still give 0.66 to 0.8 of its light, and 0.4 where the fog takes none of what it meets; played, with 3, less yet, not measured. By raster
  it is worked out as deep as it goes, so the two pictures of one foggy scene differ.
- [S] **Fog that scatters far ahead, and fog that takes no light, are off by raster** (`render.md`, *Rasterized lighting*): with `forward` at 0.8 a mirror under a high sun shows it about 24 % too bright, and fog that takes half the light there up to 82 % in the worst rows, more than half of it
  since probes know light by two halves of all directions. White fog one sees 100 m through is up to 11 % too dark.
- [S] **Fog past glass is lit by no lamp by raster** (`render.md`): what lies before a mirror is, and what is seen through a pane by `beyond` is not.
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

## Physics

- [S] **A few heaps of very unequal weights stay awake in 3D** (`breaking.md`, *A heap comes to rest*): of 516 pieces, some 30 to 100 times as heavy as others, one to three heaps in a hundred never sleep. A chip is wedged between two heavy ones or was pressed through the
  ground, and single pieces are still thrown at tens of metres a second or more. A thousand times as heavy is not held at all.

## Animation

- [S] **What of motion still goes by the frame** (`motion.md`, *Still by the frame*): `seconds`, `pace` or `plays` written without a clip, `plays` of a `state` and `clip` of a `gait` rewritten under a figure, acts of cutscenes, and the walk of a walker that no landing leads or whose clips fade or blend, so when each begins or how far it goes differs
  a little between frame rates.

## Editor

- [S] **Two texts of the Free assets pane cut short in a small window** (`editor.md`, `fetch.md`): in an editor opened fresh at 640x360, "Poly Haven gives its models away under CC0-1.0" and what stands in the empty list.
  No test catches it.

## Dependencies

- [S · deferred: a release of `accesskit_unix` on zbus 6.9] **One message can cut the screen reader's line off** (`accessibility.md`): `cargo audit` refuses zbus 5.19 (RUSTSEC-2026-0724), whose connection
  stops reading at a header field it does not know, and `accesskit_unix` 0.24.2 and `atspi` ask for zbus 5. Another program of the same session has to send it, and it costs the reader until a restart. Our own
  use, asking the file manager, goes to 6.9 with it, so that two are not built. Until then the gate passes it over by `ignore` in `.cargo/audit.toml`, which goes with this entry.
