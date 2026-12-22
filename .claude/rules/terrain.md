---
paths:
  - "crates/laurus-asset/src/terrain.rs"
  - "crates/laurus-asset/src/terrain/**"
  - "crates/laurus-render/src/ground.rs"
  - "crates/laurus-render/tests/ground.rs"
  - "crates/laurus-render/shaders/shared/world.slang"
  - "crates/laurus-runtime/src/terrains.rs"
  - "crates/laurus-runtime/src/terrains/**"
  - "crates/laurus-runtime/src/hands.rs"
  - "crates/laurus-runtime/tests/terrains.rs"
  - "crates/laurus-editor/src/shaping.rs"
  - "crates/laurus-editor/src/panels/shaping.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "scenes/lands.toml"
  - "scenes/lands/**"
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
- **Several eyes share one cut**, each tile as fine as the eye that asks most of it needs
  (`two_eyes_each_have_the_ground_as_fine_as_one_alone_would`). A cut an eye would be placed, sent and
  built into the top structure once an eye; one for all is held once, and what is finer than one eye needs is culled as small.
- **The same tiles are rasterized and traced.** A skirt hangs from each edge by more than the worst a neighbour can
  be off, which hides the crack between two levels from eyes and rays alike; nothing is stitched or morphed.
- `Terrains` cuts tiles on a thread, one job at a time and `TILES_CUT_AT_ONCE` of them, the nearest first, the whole
  ground before all, and lets a tile go once nothing has drawn it for `KEPT_WHILE_UNSEEN`. A terrain whose picture or
  covers changed is made anew beside the old one, which stands until the new one is whole; one that is only
  shaped or painted is changed in part (*Shaped*).
- A capture waits for every tile its view wants (`waits_for_all_seen_from`); a window never waits. Physics holds the
  finest heights of all of it, so what falls far from any eye still lands.

## Beside one another

- **Terrains that lie edge to edge are one ground.** Two are beside each other when they are as large, of as many
  samples, stand as high, face the same way and are a whole width apart (`Spread::side_of`); each is an entity
  of its own and may come with a region of its own (`regions.md`). `scenes/lands.toml` is four of them.
- **What two share is worked out by both from the same numbers**, so no one is asked for the other's result: the
  border takes the mean of what every terrain that has it says and each goes over to its own within a few samples
  (`Heights::drawn_together_with`), the way the ground leans there is read a sample to either side whatever the
  level, and a tile's textures hold the neighbour's own cells past its edge (`Beside::cell`). Heights and normals are the
  same to the bit at any two levels
  (`heights_and_normals_where_two_grounds_meet_are_the_same_from_both_sides_at_any_two_levels`).
- **A cover goes on over the border where the neighbour has one like it** (`alike`), whatever it is painted by.
  The noises, a cover's ragged edges and the numbers plants are sown by are counted from where the terrain lies in the
  row (`Lay::aside`), so nothing repeats from one to the next or is broken between them.
- **A neighbour that comes or goes cuts the tiles along that edge anew and no others** (`Ground::changed_to`, `Touched`). While a
  game is played one that went with its region is remembered as it was, so the ground does not stir behind who
  walks off. A neighbour's relief is held by its pages at the edge alone (`Paged::only_at_the_edge`).
- A brush shapes the terrain it is on; at the border the other one follows by half until it is shaped too.

## Roads

- **A `road` runs through the `point`s right below its entity**, as a river does, over every terrain under it: flat across
  its `wide`, as high as its points, going over to the ground within its `shoulders`. What is `strewn` stays `clears`
  metres off it (`no_plant_stands_on_a_road_and_as_many_as_ever_stand_beside_it`).
- **It is laid into the heights** (`Heights::crossed_by`), not over them, so what is seen, felt, walked and grown on is one
  ground; the picture's file knows nothing of it and what is shaped is the ground without its roads. A road
  that is moved is the ground shaped along it.
- **`sinks` makes a bed of it**: as deep in the middle, rounded to its banks, and never rising the way it runs. A `river` and a
  `road` on one entity are a river in its bed (`water.md`).
- **A `ground` beside the `road` is its cover**, over all others, with an edge that wanders. It counts among the
  `MOST_LAID_OVER`; roads of the same cover share one, and what does not fit is left out and said.
- A solid terrain that something is beside or a road crosses is felt by a form of its own (`LaidForm`, `physics.md`).

## Shaped

- **A picture is pages of 64 by 64 samples, each shared until it is written** (`Paged`, `Heights`, `Relief`), so a
  stroke copies the pages it touches and every state of a picture is a whole one that may be kept. What differs
  between two is found by the pages they do not share (`differs_in`); nobody has to say what was touched, so a
  stroke, an undo and a file written elsewhere are one case.
- **`Ground::changed_to` makes anew only what the difference reaches**: the cells of the relief and those above them, a
  sample further for the way the ground leans, and how far a tile is off, kept as the worst of each block. The
  result is the ground made whole from the same picture, tile for tile
  (`a_ground_changed_in_part_is_the_one_made_whole_tile_for_tile`). `is_cut_as_before` says which tiles stay: one whose
  neighbourhood did not change and whose skirt hangs as deep.
- **A `Stroke` goes by time and by path**: dabs a sixtieth of a second apart, however long the frames are, and as many
  between two as the brush needs to leave no gap (`a_stroke_is_the_same_at_any_number_of_frames_a_second`). It keeps what
  is less than a step of the picture, or a weak brush would do nothing.
- **`Stage::shapes` puts a picture in the place of the file** and `Terrains` follows it: the tiles that differ are cut
  beside those shown and take their place in one frame (`ShapeToCome`), so no hole, crack or flicker is seen between
  them (`a_ground_shaped_stroke_by_stroke_never_has_a_hole_and_is_the_one_made_whole`). While one change is on its way the
  next waits and takes all that came meanwhile with it, so a slow machine sees fewer steps and never a queue.
- **The ground is felt once the strokes are over** (`CALM_AFTER_A_STROKE`), as its form is made of every sample; a game
  that is played does not wait for that, and its clock stands until the form is here
  (`a_ground_shaped_while_it_is_edited_is_seen_so_and_felt_so_once_it_is_played`).
- **All tiles of a change are one build** (`all_cut`, `Loader::parcels`): they are cut side by side and waited for
  once, as a wide brush cuts sixty and each would wait for the graphics card twice.
- **What is brought in has hands of its own** (`Hands`): a tile waits for the graphics card, and a worker that waits
  in the pool every frame shares would hold a dab up for as long.
- The file of a picture that is shaped is followed by who shapes it, not by `Terrains` (`editor.md`).
- A dab on 4096 by 4096 samples takes 0.1 ms for a brush of 20 m and 0.5 ms for one of 100 m, the ground after it 1 ms
  and 4 ms. With its tiles cut, what a brush of up to 100 m did to the ground is seen in the next frame, and of 400 m,
  which is 60 tiles, in the next or the one after it; while the card is full of other work the builds wait for it, some
  forty milliseconds and at worst a quarter of a second, and the frames do not. The plants over it follow.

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
