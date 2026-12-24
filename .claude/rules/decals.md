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

A `decal` is a box about its entity laying pictures over surfaces in it. It changes what a surface is and adds no
geometry, so it is lit and reflected as the surface.

## What it lays

- The entity looks along its depth; `size` in metres.
- Colour, relief, roughness and metal have strengths of their own (`colour_shows` and like); the colour picture's
  clearness goes for all four. Relief leans the existing normal.
- Higher `over`, then later left, then id. At most `MOST_OVER_A_PLACE` a place, uppermost.
- Fades before `leans` and toward its depth ends; back faces take nothing. Judged by the smooth facing, not relief, or
  it flickers per brick.
- **What glows goes on glowing** (lamps are listed before surfaces are read), **glass and water take none**, a cut-out
  leaf keeps its cut.

## What it falls on

- `scenery` (all but what is carried, posed, wind-bowed or the parent), `parent`, `everything` (`falls_on`).
- With no drawn parent, `parent` is everything, as is `scenery` under a body.
- `Stillness` says it on the device: `MOVES`, `STANDS` (not `static`, carried by nothing), `STILL`; told apart by
  `Placing::thing`.

## How a surface finds them

- **One lookup serves eye and every ray** (`wearsItsDecals`), so mirrors and bounce show them; G-buffer only was
  refused. Not for light met by fog (`gathered<false>`).
- A tree of boxes (`grown`), walked once without a stack; walking per layer cost twice.
- Boxes are relative to near the eye, resent after 32 m or a change.
- Without decals the resolve is a program that knows none (`computeMain`, `decalledMain`).
- Pictures are read only in `picturedBy`, filtered by where neighbours land; under two pixels wide they fade.

## Marks

- **`leave_mark`** lays one where met; `falls_on` is `parent`.
- **A mark is a child of what it was left on**, so it moves, breaks and saves with it. On a rig it hangs from a `Grip`
  per joint and does not stretch with skin. Broken things hand marks to the nearest piece (`breaking.md`).
- Ids `mark-N` from the first (`-joint-` grips); none where the parent has none.
- **At most `MOST_MARKS`**, oldest fading; `laid` is saved. Scene ones have `laid` 0 and are never taken.
- `goes` says it once; the `Fading` beside it is neither written nor told.
- Left and gone in steps, so tapes agree.
- Network: `net.md`, *Marks*.

## In the editor

A picture dropped on a surface becomes a decal there (`Pointed`), hanging from it unless it is a prefab's content; in
a flat scene a sprite. It has a viewport mark and a box when chosen.

## Bounds and cost

- At most `MOST_DECALS`, largest from the eye, not culled by view (mirrors); the rest logged once.
- Roughness and metal are read from where cooked (`roughness_as_held_in`).
- A missing picture: not drawn, listed.
- Traced 1080p: 300 overlapping add 1.5 ms (RX 9070 XT). Sample `scenes/marks.toml`.
