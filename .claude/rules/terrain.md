---
paths:
  - "crates/laurus-asset/src/terrain.rs"
  - "crates/laurus-asset/src/terrain/**"
  - "crates/laurus-render/src/ground.rs"
  - "crates/laurus-render/tests/ground.rs"
  - "crates/laurus-render/shaders/shared/world.slang"
  - "crates/laurus-runtime/src/terrains.rs"
  - "crates/laurus-runtime/src/terrains/**"
  - "crates/laurus-runtime/tests/terrains.rs"
  - "crates/laurus-scene/src/parts.rs"
---

# Terrain: ground by a picture of its heights

- **A `terrain` is a picture of heights** (`heights`, PNG of one channel, eight or sixteen bits), `across` metres
  on its longer side and `rises` metres from black to white, standing around its entity's place. Its covers are
  `ground` parts on the entities that hang from it: **the one whose `over` is lowest lies everywhere**, the rest over
  it, each where its `flattest`, `steepest`, `lowest`, `highest` and `painted` picture all let it, with
  ragged edges (`Covering`, `Relief`). `MOST_LAID_OVER` is what two two-channel textures hold.
- **`laurus hills <file.png>` makes such a picture** (`Heights::of_hills`): ridges worn by drops of water, what the
  drops moved smoothed afterwards, or every slope is a field of little mounds.
- **A cell splits from its near right to its far left corner, centred on the origin**, in `Heights::between`, in
  the triangles of a tile and in rapier's heightfield alike, so what is seen, felt and asked for is one surface
  (`a_terrain_has_no_hole_and_is_felt_where_it_is_seen_and_follows_its_picture`).

## Tiles

- **A quadtree of ordinary meshes** (`Ground`, `TileId`), `QUADS_ACROSS_A_TILE` quads across at every level, level
  0 the picture's own samples. A tile knows by how much it is off from the finest below it (`off_by`) and how
  wide its texels are.
- **`Cut::through` chooses the tiles for an eye**: the coarsest that is off by at most `PIXELS_OFF` and whose texels
  cover at most `PIXELS_A_TEXEL`. No distance is written anywhere. While finer ones are on their way the coarser one
  above stays, or the finer ones below do, so there is never a hole
  (`the_ground_has_no_hole_while_finer_tiles_are_on_their_way`).
- **The same tiles are rasterized and traced.** A skirt hangs from each edge by more than the worst a neighbour can
  be off, which hides the crack between two levels from eyes and rays alike; nothing is stitched or morphed.
- `Terrains` cuts tiles on a thread, one job at a time and `TILES_CUT_AT_ONCE` of them, the nearest first, the whole
  ground before all, and lets a tile go once nothing has drawn it for `KEPT_WHILE_UNSEEN`. A terrain whose picture or
  covers changed is made anew beside the old one, which stands until the new one is whole.
- A capture waits for every tile its view wants (`waits_for_all_seen_from`); a window never waits. Physics holds the
  finest heights of all of it, so what falls far from any eye still lands.

## What lies on it

- **A tile's material is `GROUND`**: the shader reads a record in the heap (`Loader::ground`), where each cover
  names an ordinary material, and the tile's textures say which way the ground leans and how its covers share it.
  A tile is dressed by its covers alone; asking to dress it otherwise is `GroundIsNotRedressed`.
- **Covers are laid from three sides by the way the ground faces** (`groundAt`), so a wall is not smeared. A ray,
  which carries a level and no directions, takes the one side that counts the most.
- **A picture that repeats is kept from showing it** three ways: it is shifted about by a slow noise and mixed where
  two shifts meet (`laidAlong`); its repeats fade to its mean as they shrink below what can be told apart
  (`repeatsSeen`), or a field of them is a grid of dots; and the same picture laid `REPEATS_IN_A_BROAD_ONE` times as
  large, with a slow drift, lightens and darkens it (`broadly`). All of it is fixed to the ground, so nothing
  swims as one moves.
- A cover's place is counted from the tile's own corner, whole repeats left out, so it stays exact far from the
  middle; the slow noises are counted in whole repeats from the middle of the terrain.
