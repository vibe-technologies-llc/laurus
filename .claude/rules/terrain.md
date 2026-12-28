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

- **A `terrain` is a PNG of one channel** (`heights`), `across` on its longer side, `rises` from black to white. Its
  covers are `ground` parts on entities hanging from it: **the lowest `over` lies everywhere**, the rest over it by
  slope, height and `painted` (`Covering`, `Relief`), at most `MOST_LAID_OVER`.
- `laurus hills` makes such a picture (`Heights::of_hills`), smoothing what the water drops moved, or slopes are mounds.
- **A cell splits from near right to far left, centred on the origin**, in `Heights::between`, tiles and rapier's
  heightfield alike, so seen, felt and asked are one surface. Holes are left out of all three.

## Tiles

- **A quadtree of ordinary meshes** (`Ground`, `TileId`), level 0 the picture's samples. A tile knows how far off it
  is (`off_by`), in heights or hole rims, and its texel width.
- **`Cut::through` takes the coarsest off by at most `PIXELS_OFF` with texels under `PIXELS_A_TEXEL`**; no distances.
  A coarser or finer set stays while tiles are coming, so there is never a gap.
- **Several eyes share one cut**, finest asked winning, or each tile is placed, sent and built per eye.
- **The same tiles are rasterized and traced.** Skirts hide the crack between levels from eyes and rays; nothing is
  stitched or morphed.
- `Terrains` cuts on a thread (`TILES_CUT_AT_ONCE`, nearest first) and drops a tile after `KEPT_WHILE_UNSEEN`. A
  changed one is made beside the old; shaping and painting change part (*Shaped*).
- A capture waits for its tiles (`waits_for_all_seen_from`), a window never. Physics holds all finest heights.

## Beside one another

- **Terrains edge to edge are one ground**: same size, samples, height and facing, a width apart (`Spread::side_of`).
  Each may have its own region (`regions.md`).
- **What two share both work out from the same numbers**: the mean at the border (`Heights::drawn_together_with`),
  leans read a sample either side at any level, neighbour cells past a tile's edge (`Beside::cell`). Bit-equal.
- A cover goes on over the border where the neighbour has one `alike`; noises and sowing count from the place in the
  row (`Lay::aside`), so nothing repeats or breaks.
- A neighbour coming or going recuts that edge only (`Ground::changed_to`). In play a departed one is remembered, so
  ground does not stir (`Paged::only_at_the_edge`).
- A brush that shapes heights, paints a cover or opens and closes holes works on both terrains at a reached border (into the
  neighbour's `alike` cover, beginning a picture where none is there) and joins their shared rim where sizes match; what is
  `strewn` stays with its own terrain.

## Roads

- **A `road` runs through the `point`s right below its entity** over all terrains under it: flat across `wide`,
  blending within `shoulders`, `clears` of strewn things.
- **Laid into the heights** (`Heights::crossed_by`), so seen, felt, walked and grown on agree; the file and shaping
  know nothing of it.
- `sinks` makes a bed that never rises the way it runs. With a `river` it is a river in its bed (`water.md`).
- A `ground` beside it is its cover, over all others, counting in `MOST_LAID_OVER`; same covers are shared, and what
  does not fit is said.
- **A `ground`'s `kind`** (`navigation.md`), `friction`, `bounce` and `sounds_like` (*Ground that grips* in `physics.md`)
  are kept beside `Covers`, by the thickest cover, so changing them recooks nothing. Ground with no device lays them too.
- A solid terrain with a neighbour, road or hole is felt as `LaidForm` (`physics.md`).

## Holes

- **`holes` names a picture of where there is no ground**, white open, **the size of the heights**. Its own picture,
  so heights go on under a hole and closing restores them. A wrong size (`HolesOfAnotherSize`) or unreadable one
  leaves ground whole and is told. None or all black costs nothing.
- **The rim is where it is half way**, and triangles are clipped along it (`Holes::left_of`): no shader knows of
  holes, so eyes, shadows and light agree.
- A coarse tile's rim distance counts as being off (`Holes::samples_off_by`), apart from height, or skirts would hang
  as deep as a hole is wide. A wholly open tile is never cut or waited for (`Ground::is_all_open`).
- **Felt is seen from near**: touched cells leave the heightfield and the clipped rest is a mesh (`Ground::pierced`,
  `Gaps`).
- **`Ground::height_at` is none over a hole**, so nothing is sown and a road has a gap. `height_as_if_whole` answers
  for brushes, which must stand on a hole to close it.
- Neighbours share the rim (`Heights::holes_drawn_together`); a hole only one has ends at the border.
- **What is under a hole is models**, hiding the rim: ground has no thickness. Water knows no hole: a cave below a
  sheet's level is full unless a `basin` `keeps_out` it (`water.md`, *Rooms that hold an amount*).

## Shaped

- **A `Stroke` keeps the ground as it began** (`begun`): terraces are aimed from it, ramps and stamps are laid over it
  anew, and a `Limit` (two heights and two slopes, fading just outside them) reads it, so a stroke never chases itself.
- `Does::Ramps` and `Does::Stamps` are laid once, not by time: a ramp again wherever it now ends, a stamp at the first
  place alone, from the picture `Stroke::stamping` was given (`Heights::stamp`, capped in bytes and across).
- `Does::Roughens` is noise of the place alone, counted along the row (`Lay::aside`), so strokes meet without a seam.
- `Does::Wears` runs the drops of `laurus hills` (`washed`) inside the brush alone, each leaving what it carries where
  it ends, so ground is neither lost nor moved past the brush. Where drops start is from the sample and the dab's
  number, so frames do not choose.
- **A picture is shared pages of 64x64** (`Paged`), so every state can be kept and changes are found by unshared pages
  (`differs_in`): stroke, undo and outside write are one case.
- **`Ground::changed_to` remakes only what the difference reaches**, equal to a whole remake
  (`a_ground_changed_in_part_is_the_one_made_whole_tile_for_tile`; `is_cut_as_before`).
- **A `Stroke` goes by time and path**, alike at any frame rate, and keeps sub-step amounts, or weak brushes do
  nothing.
- **`Stage::shapes` stands in for the file**; new tiles swap in one frame (`ShapeToCome`). The next change waits and
  gathers, so no queue.
- **The ground is felt once strokes are over** (`CALM_AFTER_A_STROKE`), as its form takes every sample; a played game
  holds its clock until then.
- All tiles of a change are one build (`all_cut`, `Loader::parcels`), or each waits for the card twice.
- Bringing in has workers of its own (`Hands`): in the shared pool a wait on the card held dabs up.
- Holes are shaped too: `Does::Opens` and `Does::Closes` lay a rim (`SAMPLES_A_RIM_FADES_OVER`) without time or
  strength.
- A shaped picture's file is followed by who shapes it (`editor.md`).
- Budget on 4096x4096: a dab 0.5 ms at 100 m, the ground after it 4 ms.

## What lies on it

- **A tile's material is `GROUND`** (`Loader::ground`), dressed by covers alone (`GroundIsNotRedressed`).
- Roughness is read from where the cooked picture holds it (`roughness_as_held_in`).
- Covers are laid from three sides (`groundAt`); a ray takes the strongest one.
- **Repeats are hidden**: shifted by slow noise (`laidAlong`), faded to the mean when too small (`repeatsSeen`) and
  shaded by a copy `REPEATS_IN_A_BROAD_ONE` as large (`broadly`). All fixed to the ground.
- A cover is placed from the tile corner less whole repeats, so it stays exact far off.
