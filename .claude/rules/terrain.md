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
  - "crates/laurus-runtime/tests/holes.rs"
  - "crates/laurus-physics/tests/gaps.rs"
  - "crates/laurus-editor/src/shaping.rs"
  - "crates/laurus-editor/src/panels/shaping.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "scenes/lands.toml"
  - "scenes/lands/**"
  - "scenes/cave.toml"
  - "scenes/cave/**"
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
  (`a_terrain_has_no_hole_and_is_felt_where_it_is_seen_and_follows_its_picture`). What a picture of holes opens is left
  out of all three alike (*Holes*).

## Tiles

- **A quadtree of ordinary meshes** (`Ground`, `TileId`), `QUADS_ACROSS_A_TILE` quads across at every level, level
  0 the picture's own samples. A tile knows by how much it is off from the finest below it (`off_by`), in its heights and
  in the rims of its holes, whichever is worse, and how wide its texels are.
- **`Cut::through` chooses the tiles for an eye**: the coarsest that is off by at most `PIXELS_OFF` and whose texels
  cover at most `PIXELS_A_TEXEL`. No distance is written anywhere. While finer ones are on their way the coarser one
  above stays, or the finer ones below do, so there is never a hole that no picture asked for
  (`the_ground_has_no_hole_while_finer_tiles_are_on_their_way`).
- **Several eyes share one cut**, each tile as fine as the eye that asks most of it needs
  (`two_eyes_each_have_the_ground_as_fine_as_one_alone_would`). A cut an eye would be placed, sent and
  built into the top structure once an eye; one for all is held once, and what is finer than one eye needs is culled as small.
- **The same tiles are rasterized and traced.** A skirt hangs from each edge by more than the worst a neighbour can
  be off, which hides the crack between two levels from eyes and rays alike; nothing is stitched or morphed. It ends where
  a hole crosses the edge.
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
- **A `ground` may say its `kind`**, a name for whoever finds a way over it (`navigation.md`): the cover that lies thickest gives it. It is kept beside the covers (`Covers`) and no part of how one looks, so a kind
  renamed cooks and cuts nothing again.
- A solid terrain that something is beside, a road crosses or a hole opens is felt by a form of its own (`LaidForm`, `physics.md`).

## Holes

- **`holes` names a picture of where there is no ground**: one channel, white where it is open and black where it is whole,
  **of as many samples as the heights**, laid sample on sample. It is a picture of its own and not a height that means
  none, as heights go on under a hole: a brush that closes it gives back the ground that was there, and every picture of
  heights stays what it was. One of another size (`HolesOfAnotherSize`) or that cannot be read leaves the ground whole
  and is told (`holes_that_do_not_fit_leave_the_ground_whole_and_are_told_until_they_are_mended`). None, or one all
  black, is a terrain with no `Holes` at all, which costs what it did before there were any.
- **The rim is the line where the picture is half way**, read over the two triangles of a cell as the heights are, and the triangles
  are clipped along it (`Holes::left_of`). So it runs smoothly between the samples where the picture is a ramp, as a brush
  leaves it, and is as jagged as the samples where it is only black and white. No shader knows of a hole: nothing is there to draw
  or to trace, so eyes, shadows and light agree
  (`a_cave_is_seen_lit_entered_and_fallen_into_through_the_holes_of_a_terrain`).
- **A coarse tile cuts by its own samples, and how far its rim is from the finest one counts as it being off**
  (`Holes::samples_off_by`), so `Cut::through` takes a finer one while that is more than `PIXELS_OFF`: a hole is neither wider
  nor narrower by more than a pixel, whatever the level, and one too small for a tile's quads closes only where it would be about a
  pixel wide (`a_hole_is_open_at_every_level_by_no_more_and_no_less_than_the_tile_says_it_is_off`,
  `a_hole_too_small_for_a_coarse_tile_makes_it_off_by_as_much_as_the_hole_reaches`). A rim therefore holds the tiles around it
  finer than the ground there needs. It is told apart from being off in height, or a skirt would hang as deep as a hole is wide.
- **A tile that is all open is never cut and never waited for** (`Ground::is_all_open`,
  `a_tile_that_is_all_open_is_waited_for_by_nothing_and_a_rim_is_as_fine_as_it_is_seen`).
- **What is felt is what is seen from near by**, to the triangle: the cells a hole touches are taken out of the heightfield and what the
  clipping leaves of them is a mesh beside it (`Ground::pierced`, `Gaps`,
  `what_is_felt_around_a_hole_is_what_is_drawn_there_and_the_height_asked_for_ends_at_its_rim`,
  `a_car_over_a_gap_falls_through_it_and_drives_on_below_as_one_beside_it_does_above`). From further off the
  seen rim is within its pixel of it.
- **`Ground::height_at` is none over a hole** and past the edge alike, so whatever asks where the ground is finds none: nothing is
  sown there, and a road over a hole is a gap with the hole's rim, lifted or cut down to the road
  (`a_road_laid_across_a_hole_lifts_its_rim_and_leaves_it_open`). `height_as_if_whole` answers there too, for the
  brushes, which must stand on a hole to close it.
- **Terrains beside one another have one rim over their border**, as they have one height: a sample there takes the mean of what
  they say (`Heights::holes_drawn_together`), one with no holes counting as whole. A hole that only one of them has
  ends at the border, as half is not open (`a_hole_over_the_border_of_two_terrains_is_cut_alike_by_both`).
- Of 4097 by 4097 samples a hole is measured in 14 ms and four thousand of them in half a second, on the thread that makes the
  ground; a dab that widens one is followed in 1 ms. A height asked for takes 55 ns instead of 30, a tile at a rim a fifth longer
  to cut, and a frame nothing that can be measured.
- **What is under a hole is made of models**, and its rim is hidden by them: the ground has no thickness, so seen from below or
  past the rim it is a sheet. `scenes/cave.toml` is a hill with a tunnel into it and a shaft down to a hall. The ground around a
  shaft is best level, or a square one stands out of the slope at its corner. A sheet of water knows of no hole: a cave below
  its level is as full as if it lay open to the sea, since nothing in the ground says whether it does. One meant to be dry
  is given a `basin` that `keeps_out` other water (`water.md`, *Rooms that hold an amount*), or lies above it or past the edge of the sheet; where the sheet itself passes through the cave it is still seen.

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
- **A picture of holes is shaped as any other** and changes the tiles that reach what it changed
  (`a_hole_opened_widened_and_closed_in_part_is_the_one_made_whole_and_other_tiles_stay`). `Does::Opens` and `Does::Closes` lay down a rim
  that fades over `SAMPLES_A_RIM_FADES_OVER` at once and know neither time nor strength: a hole is there or not
  (`a_stroke_opens_what_its_ring_goes_over_at_any_number_of_frames_and_closes_it_again`).
- The file of a picture that is shaped is followed by who shapes it, not by `Terrains` (`editor.md`).
- A dab on 4096 by 4096 samples takes 0.1 ms for a brush of 20 m and 0.5 ms for one of 100 m, the ground after it 1 ms
  and 4 ms. With its tiles cut, what a brush of up to 100 m did to the ground is seen in the next frame, and of 400 m,
  which is 60 tiles, in the next or the one after it; while the card is full of other work the builds wait for it, some
  forty milliseconds and at worst a quarter of a second, and the frames do not. The plants over it follow.

## What lies on it

- **A tile's material is `GROUND`**: the shader reads a record in the heap (`Loader::ground`), where each cover
  names an ordinary material, and the tile's textures say which way the ground leans and how its covers share it.
  A tile is dressed by its covers alone; asking to dress it otherwise is `GroundIsNotRedressed`.
- **How rough a cover is is read from where its cooked picture holds it** (`roughness_as_held_in`), as of any material: a picture of one or of
  three colours is cooked to two channels, and one that comes in blocks of four keeps it in green, where glTF has it
  (`how_rough_a_cover_is_is_read_from_the_green_of_its_picture_however_that_is_held`).
- **Covers are laid from three sides by the way the ground faces** (`groundAt`), so a wall is not smeared. A ray,
  which carries a level and no directions, takes the one side that counts the most.
- **A picture that repeats is kept from showing it** three ways: it is shifted about by a slow noise and mixed where
  two shifts meet (`laidAlong`); its repeats fade to its mean as they shrink below what can be told apart
  (`repeatsSeen`), or a field of them is a grid of dots; and the same picture laid `REPEATS_IN_A_BROAD_ONE` times as
  large, with a slow drift, lightens and darkens it (`broadly`). All of it is fixed to the ground, so nothing
  swims as one moves.
- A cover's place is counted from the tile's own corner, whole repeats left out, so it stays exact far from the
  middle; the slow noises are counted in whole repeats from the middle of the terrain.
