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
`laurus = "scene"` and `version`, then one `[sky]`, a `[fog]` if there is any, and lists of `[[models]]`, `[[lamps]]` and
`[[views]]`. Units are said once, here: degrees for every angle, metres, lumens for a lamp, lux
above the air for the sun, kelvin for a colour of light, stops for an exposure.

- **`Scene::read` refuses what makes no sense before anything is built from it**: a number out
  of its range or not finite (`OutOfRange`), a key no one reads, a file of another kind or of a
  version newer than this build. A step of `STEPS` brings an older table up to date.
- **The sky is the scene's, never a model's.** A sun inside an imported model is ignored; its
  lamps are kept, times `lamps`, and what glows is times `nits`, since exporters write emission
  in no unit.
- **Fog is written by how far one sees in it**: `visibility` in metres, where a dark thing still
  stands out by a fiftieth; `colour` is what it gives back of the light it meets, `forward` how
  much of that goes on ahead, `level` the height it is full up to and `thins_over` the metres in
  which it falls to a third above that.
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
  committed and their models never are: `bistro` at dusk, `bistro-fog` and `bistro-day` (Amazon
  Lumberyard Bistro in `bistro/`), `intel-sponza` by lantern light (Intel's new Sponza and its curtains in
  `NewSponza/`) and `sponza` at noon (Crytek's, in `Sponza/`).
- **A scene opens on a thread of its own** and the window answers all the while: `Session::play`
  starts it, the picture is `Showing::Waiting` until it is done, and what was wrong with the
  scene is the error of the frame that finds out
  (`what_is_wrong_with_a_scene_is_said_by_a_frame_after_it_was_asked_for`). Closing the window,
  or playing another scene, tells the `Library` through its `Wanted` that the work is given up,
  and the session waits for the picture being cooked and no further, so no thread is left in
  the driver when the process ends.
- **A played stage is shown in the window** and a `Walk` moves the view: WASD or the
  arrows, E and Q up and down, shift to hurry, the wheel for pace, a held button to look, which holds
  the pointer so it never meets an edge, the digits to stand at a view.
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
