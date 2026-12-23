---
paths:
  - "crates/laurus-render/src/decals.rs"
  - "crates/laurus-render/src/decals/**"
  - "crates/laurus-render/src/stillness.rs"
  - "crates/laurus-render/tests/decals.rs"
  - "crates/laurus-render/shaders/surface.slang"
  - "crates/laurus-render/shaders/shared/laidover.slang"
  - "crates/laurus-render/shaders/shared/wearing.slang"
  - "crates/laurus-runtime/src/decals.rs"
  - "crates/laurus-runtime/src/decals/**"
  - "crates/laurus-runtime/tests/decals.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "crates/laurus-editor/src/bench.rs"
  - "crates/laurus-editor/src/editor/tests/decals.rs"
  - "scenes/marks.toml"
  - "scenes/scripts/marks.rhai"
---

# Decals

A `decal` part is a box about its entity that lays pictures over the surfaces lying in it: paint, dirt, wear, the mark a
game leaves. It changes what a surface is and adds no geometry, so it is lit, shadowed and reflected as the surface is.

## What it lays

- **The entity looks along its depth**, as a view does: its picture stands upright across its x and y, and it is laid on
  what faces its z. `size` is wide, high and deep, in metres.
- **Colour, relief, roughness and metal each have a strength of their own** (`colour_shows` and its like), so a decal may wet
  a floor and leave its colour (`colour_relief_roughness_and_metal_are_each_laid_by_a_strength_of_their_own`). How clear the
  picture of its colour is goes for all four; `opacity` is the whole of it, and at 0 it is not drawn while its pictures stay
  at hand. Relief leans the normal the surface already has, so brick shows through paint.
- **A higher `over` lies over a lower**, then the later left over the earlier, then by id, so the order never hangs on the
  order entities are kept in. At most `MOST_OVER_A_PLACE` are laid over one place, the uppermost.
- **It fades as a surface leans from it** over the last fifteen degrees before `leans`, and over `fades` of its depth toward
  both ends. What faces away takes nothing, so a wall never shows on its other side what was laid on this one
  (`it_goes_as_the_surface_leans_from_it_and_never_lies_on_the_other_side`). How it leans is asked of the smooth facing and
  not of the relief, or a decal would come and go over every brick.
- **What glows goes on glowing** (`what_glows_under_one_glows_as_it_did`): the lamps a path aims at are listed before any
  surface is looked at, and paint over one would be light counted wrong. **Glass and water take none**: what is seen of
  them is what is behind. **A leaf cut out by its picture keeps its cut**, chosen before a surface
  is looked at (`a_leaf_cut_out_by_its_picture_takes_one_and_keeps_its_cut`).

## What it falls on

- **`scenery` is all but what a body or a walker carries, a pose bends or the wind bows, and what the decal hangs from**.
  So nobody who walks through its box wears it. `parent` is what it hangs from alone, `everything` leaves nothing out.
- What it hangs from is the nearest above it that is drawn (`falls_on` in `decals.rs`). With none, `parent` is everything;
  with none and a body above, so is `scenery`, or it would fall on nothing it goes with.
- **`Stillness` says it on the device**: `MOVES` against `STANDS` and `STILL`. `STANDS` is what nobody said is `static` and
  yet nothing carries; it is lit as what moves and differs from it for decals alone. A thing is told apart by the entity in
  its instance (`Placing::thing`), a strewn plant being none.

## How a surface finds them

- **One lookup serves the eye and every ray.** `wearsItsDecals` is called by the resolve of the visibility buffer and at
  every hit of a gathering path, so a mirror shows them as the eye sees them (`a_mirror_shows_it_as_the_eye_sees_it`) and
  their colour bleeds. Laying them into the G-buffer alone was passed over for that. The exception is the light met by fog
  (`gathered<false>`), where nobody can tell and it cost a fifth of a millisecond with no decal there.
- **They are kept in a tree of boxes** the processor builds (`grown`), walked once for each surface without a stack: a twig
  that does not hold the place says where to go on. The walk keeps the uppermost eight in order in four words; walking anew
  for each layer cost twice as much. `the_tree_finds_at_every_place_what_looking_at_each_would_from_the_uppermost_down`
  holds it against looking at each.
- **Boxes are said from a place near the eye** and said again only once it is thirty-two metres off or a decal changed, so
  nothing is sent while nothing moves, and far from the origin they are as exact as beside it.
- **Without any the resolve is a program that knows of none** (`computeMain` against `decalledMain`), so a scene without
  decals is drawn bit for bit as it was and pays nothing that can be measured.
- **A decal's pictures are read in one place**, `picturedBy` of `shared/wearing.slang`, by a footprint `readOn` makes.
- **The picture is filtered by where the pixel's neighbours land on it**, not by the texture coordinates of what is under it,
  and by the width of the ray at a hit, so it is grey where it is finer than a pixel
  (`a_picture_finer_than_a_pixel_is_as_grey_as_it_is_on_the_whole_far_off_and_at_a_slant`). One narrower than two pixels
  fades out before it would flicker. It needs no motion of its own: it lies on the surface, whose motion the upscalers are told.

## Marks

- **`leave_mark(met, decal)` lays one where a ray or a sweep met**, facing out along its normal and upright on a wall; the
  other form names the entity, the place and the way it faces. The table is the part's fields, and `falls_on` is `parent`
  unless it says otherwise.
- **A mark is a child of what it was left on**, so it goes, turns, breaks and is saved with it. On what a rig poses it hangs
  from a `Grip` at the nearest joint, one for each joint however many marks. It goes with that joint as a stiff thing: a skin
  that stretches slides beneath it. What breaks hands its marks to the nearest piece (`breaking.md`), so one across a crack
  stays on one side of it.
- **It has an id of its own from the first**, `mark-` and how many were left before it, passing over what is taken, and so has
  a grip made for it, `-joint-` and the joint's number after the id of the model. One left on what has no id has none either.
- **At most `MOST_MARKS` live**; past that the first left fade over half a second and are gone. `laid` counts them and is
  saved, so order and age hold over a load. What a scene places has `laid` 0 and is never taken by the count.
- **What goes says so once**, in `goes` of the part, and how much is left of it is a `Fading` beside it that is neither
  written nor told. `goes` fades any decal, one a scene placed too.
- They are left and go in steps, so a tape and every frame rate agree
  (`marks_lie_the_same_to_the_bit_at_every_frame_rate_and_when_a_tape_is_played_back`).
- **Who joined is told of them as of any entity**, by the part, the place and what it hangs from, and one the scripts of both
  leave is one (`net.md`, *Marks*).

## In the editor

- **A picture dropped on a surface is a decal there**, facing out of it, upright, and hanging from what it lies on
  (`a_picture_dropped_on_a_surface_is_a_decal_facing_out_of_it_that_hangs_from_what_it_lies_on`). What is seen at a pixel
  says which way it faces (`Pointed`), told by the renderer from the G-buffer beside its distance. What comes with a prefab is no
  entity of the document, so there it hangs from nothing. In a flat scene a picture is a sprite as ever.
- It has no surface to click, so it has a mark, and its box is drawn while it is chosen
  (`a_decal_is_chosen_by_its_mark_shown_as_its_box_and_moved_by_its_handles`).

## Bounds and cost

- **At most `MOST_DECALS` are drawn**, those that look largest from the eye; the rest are left out and that is said in the
  log once. They are not culled by what is in view, since a mirror may show what is behind. One in a region goes with it
  (`a_decal_comes_and_goes_with_the_region_it_lies_in`).
- **How rough it is and what is metal are read from where the cooked picture holds them** (`roughness_as_held_in`): a picture of theirs is cooked to two
  channels, though it is painted in green and blue
  (`how_rough_and_metal_a_decal_is_is_read_from_the_green_and_the_blue_of_its_picture`).
- Pictures are brought on a thread and shared by all who name the same three. A decal without its picture is not drawn, and
  the file is listed as missing.
- **Traced at 1920 by 1080 on an RX 9070 XT, walking through Sponza beside other work**: 12.9 milliseconds with none, 13.1
  with ten and 14.4 with three hundred, each a metre or two across and overlapping: 0.24 in the resolve and 1.1 in
  the bounces. `laurus capture --times` says how many were drawn and how many left out.

`scenes/marks.toml` is the sample: a sign and dirt over brick, a spill on the ground, and shots that leave holes in the wall
and in crates that fall over.
