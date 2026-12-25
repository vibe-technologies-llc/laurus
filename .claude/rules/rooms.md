---
paths:
  - "crates/laurus-core/src/filled.rs"
  - "crates/laurus-asset/src/blockout.rs"
  - "crates/laurus-asset/src/blockout/**"
  - "crates/laurus-asset/src/plain/block.rs"
  - "crates/laurus-asset/src/plain/blocks.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "crates/laurus-runtime/src/blocks.rs"
  - "crates/laurus-runtime/src/blocks/**"
  - "crates/laurus-runtime/src/along.rs"
  - "crates/laurus-runtime/tests/rooms.rs"
  - "crates/laurus-editor/src/rooms.rs"
  - "crates/laurus-editor/src/rooms/**"
  - "crates/laurus-editor/src/panels/rooms.rs"
  - "crates/laurus-editor/src/document/to_a_model.rs"
  - "scenes/rooms.toml"
---

# Rooms drawn in the view

Boxes, ramps, stairs and doorways to try a level by before it has models: text in the scene, solid at once, made a model of once
settled.

## The part

One part, `Block`: a `sort` (`BlockSort`: box, ramp, stairs, doorway), its whole `size` in metres, `steps`, a `material` and how
many metres a picture `covers`.

- **An entity's place is the middle of its block's foot**, so a block stands on what it is put on and grows upward.
- Ramps and stairs climb toward local -Z, the way a bearing faces. Unsaid `steps` follow from the height.
- **A doorway is a block below a box**, its place the middle of its sill: moved, copied and undone as any entity, and a window is
  one with a higher sill. It goes through X or Z, whichever its bearing is nearer to, and its depth cuts nothing. Its scale counts.
  At most `MOST_DOORWAYS`, the rest left out and said. One under a ramp or stairs cuts nothing.
- Only straight cuts right through a box. No round shapes, no cutting of one solid by another, none in a flat scene.

## Drawn, solid

- **There is one way of making geometry at run time**, that of `along.md`: a `Blockout` is `Draws` with one part, named by what made
  it, so blocks alike share a mesh, are cooked once and follow a drag as drafts.
- **A picture goes by metres from a corner**, so stretching uncovers more of it and never pulls it. With no `material` it is the
  grid `laurus block` paints (`grid_of_metres`), a material built in under a name no project can hold (`GRID`).
- **Solid without a `solid`** (`SolidByItself`, `Solid::of`): made of `Filled` boxes and wedges, never of its mesh, so it has an
  inside and a `body` makes it loose. A `solid` beside it says density, friction and layers, never the shape. Whoever asks what is
  solid asks `IsSolid`, not for `Solid`.
- Its shape is worked out where it changed (`blocks_take_shape`) and is felt in that same step, before the mesh is there. Stairs are
  walked as steps, and `navigation.md` sees all of it with no word of its own.
- Thousands cost a tenth of a millisecond or two a frame while nothing changes. Many are brought together (`BROUGHT_AT_ONCE`).

## The Rooms tool

`Tool::Rooms`, the C key, hidden while playing and in a flat scene (`panels/rooms.rs`, `Roomwork`). It lays what `Lays` lists: box,
ramp, stairs, doorway, window.

- **A drag draws the footprint, letting go the height, a click settles it**: one deed, Escape leaves nothing. What lies under the
  press is asked of the renderer (`Beneath`), and the footprint lies in the level plane through it, turned as the block it is on. A
  side drawn thin becomes a wall. A ramp climbs along the longer way, toward where it was drawn to.
- A press that is not dragged chooses, as with any tool.
- **Faces are dragged by a hold at their middle** (`Stretching`), the far face staying. **What is below keeps its place in the
  world**, so a doorway stays where it was as its wall grows. A hold seen head on, or under a block seen from above, is not shown.
- **A drag is measured from where it was pressed** (`pressed_at`), not from the first frame it moved in.
- Sizes go by 5 cm, by the metres step with Ctrl (`Steps`, `editor.md`); without Ctrl they catch at corners and edges of others
  (`caught_along`, `catching.rs`). By keys everything goes by that step, and a held or hidden block is neither stretched nor cut.
- **A doorway or window is cut where a box is pressed and slid along by the same drag**, never out of its wall nor larger than it.
  Its middle hold slides it later. On what is no box the bar says why not.
- *Cut a doorway* cuts one in the middle of the chosen box with no tool.

## By keys

Nothing of it needs a pointer (`editor-aloud.md`), and each step is read with the sizes.

- With nothing selected arrows lead the spot, which lies on the highest box below the eye, or on the level Ctrl+Page keys set.
  Space held draws, let go it is raised by up and down, Space settles, Escape gives up.
- With a block selected Ctrl+arrows pull the face on that side out, with Shift in, and Ctrl+Page keys take the top.
- With an opening selected Ctrl+left and right slide it, up and down move its top, Page keys its sill, Shift widens.
- **Whoever is being raised waits for keys** (`Guided::waits`), from the very frame the footprint is let go, or Escape takes the
  focus out of the view instead of giving up.

## Made a model of

*Make a model of its blocks* writes the chosen ones, and those below them, as one `.glb` in `models/` (`blocks_as_one_glb`) and puts
it on the foremost: one deed, which undone brings the blocks back and takes the file away (*Deleted goes into the desktop
trash*, `editor.md`). An agent cuts and makes by `change_scene` (`mcp.md`), through the same code (`model_of_blocks`,
`opening_as_wanted`).

- A slot a material, worn by the entity (`Wears`), so materials stay files. The unsaid grid goes into the model.
- Solid by its mesh, by its hull with a `body`. **One that has a `body` is made a model of alone**: others left where they are.
- An entity that was only a block or an opening goes; one that carries anything else, or stands above one that does, stays without
  its block.
- What a block `covers` is written into the corners of the model, so its picture lies as it did.

`scenes/rooms.toml` is the sample; `the_visitor_of_the_sample_goes_in_up_the_stairs_and_down_the_ramp` walks it.
