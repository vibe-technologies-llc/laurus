---
paths:
  - "crates/laurus-scene/**"
  - "crates/laurus-runtime/**"
  - "crates/laurus/**"
  - "scenes/**"
---

# Scenes, and playing one

## The authored file

A scene is TOML a person writes and a diff can read (`laurus-scene`, `stored.rs`): it opens with
`laurus = "scene"` and `version`, then one `[sky]`, and lists of `[[models]]`, `[[lamps]]` and
`[[views]]`. Units are said once, here: degrees for every angle, metres, lumens for a lamp, lux
above the air for the sun, kelvin for a colour of light, stops for an exposure.

- **`Scene::read` refuses what makes no sense before anything is built from it**: a number out
  of its range or not finite (`OutOfRange`), a key no one reads, a file of another kind or of a
  version newer than this build. A step of `STEPS` brings an older table up to date.
- **The sky is the scene's, never a model's.** A sun inside an imported model is ignored; its
  lamps are kept, times `lamps`, and what glows is times `nits`, since exporters write emission
  in no unit.
- **North is −Z and a bearing turns clockwise seen from above**, for the sun and for a model.
- **A model's `kelvin` colours only what shines white in it**, its lamps and its bare bulbs; a
  coloured bulb and a painted sign keep their colour.
- **A view without `stops` is metered**, `brighter` by so many stops; with them it is held there.

## Staging

`Stage::open` (`laurus-runtime`) turns the file into what the renderer is fed: models imported
through the library (`asset.md`), textures read several at a time, materials and meshes loaded
into one `World`, placings and lamps moved by their model's place, views of the file first and
then the models' own.

- **A model is looked for beside its scene and then in the person's `sources` folder**, by a
  relative path that may not climb
  (`a_model_is_looked_for_only_inside_the_folders_models_are_read_from`). `Folders` is
  `$XDG_DATA_HOME/laurus` with `sources` and `library` in it. The sample scenes in `scenes/` are
  committed and their models never are: `bistro` at dusk and `bistro-day` (Amazon Lumberyard
  Bistro in `bistro/`), `intel-sponza` by lantern light (Intel's new Sponza and its curtains in
  `NewSponza/`) and `sponza` at noon (Crytek's, in `Sponza/`).
- **`Session::play` shows a stage in the window** and a `Walk` moves the view: WASD or the
  arrows, E and Q up and down, shift to hurry, the wheel for pace, a held button to look, the
  digits to stand at a view.
- **`laurus capture` writes a PNG** of a view after so many frames of the reference, through the
  same display mapping as a window, with a cICP chunk that says what it is: sRGB in eight bits,
  or BT.2020 under PQ in sixteen
  (`a_scene_is_staged_as_it_is_written_and_captured_with_its_colour_described`). With
  `--walking <pace>` it is the last frame of a walk to the view at sixty frames a second, as a
  window would show it (`Filming`), which is how the live picture is set beside the reference;
  `--traced <percent>` traces it at that share of each side. A window's own share is the
  `Governor`'s (`render.md`).
- **`LAURUS_LOG` says what the command logs** to standard error (`log.rs`), as `warn` or
  `laurus_runtime=debug`; warnings are, without it. A library only ever speaks through `tracing`.
