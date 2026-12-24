---
paths:
  - "crates/laurus-asset/src/terrain/sown.rs"
  - "crates/laurus-asset/src/terrain/sounded.rs"
  - "crates/laurus-asset/src/sparser.rs"
  - "crates/laurus-asset/src/plain/grown.rs"
  - "crates/laurus-render/src/crowd.rs"
  - "crates/laurus-render/tests/crowds.rs"
  - "crates/laurus-render/src/trodden.rs"
  - "crates/laurus-render/shaders/strewn.slang"
  - "crates/laurus-runtime/src/strewn.rs"
  - "crates/laurus-runtime/src/strewn/**"
  - "crates/laurus-runtime/tests/strewn.rs"
  - "crates/laurus-physics/src/thickets.rs"
  - "crates/laurus-physics/src/thickets/**"
  - "crates/laurus-physics/src/trodden.rs"
  - "crates/laurus-scene/src/parts.rs"
---

# What is strewn over a terrain or in a box

- **A `strewn` hangs from a terrain as `ground` does**: a model, density, size range, lean, sink, sway, patches, placed
  by `Covering`. Grass, trees and stones are one part.
- **`wind` is of the whole scene**, summed frame by frame so gusts never jump, on the game's clock; it moves waves and
  clouds too (`water.md`, `render.md`).

## Sowing

- **No plant's place is stored**: `Ground::grown_in` grows a patch from its number and `Sowing`.
- **Patches are a quadtree by how far a plant is seen**, so each distance costs about the same. The top one is always
  held.
- `Strewing` grows on a thread (`SOWN_AT_ONCE`, widest first, `KEPT_WHILE_UNSEEN`); a change regrows only its patches
  (`Ground::grows_in`), the old shown meanwhile. A capture waits.
- Nothing grows on a road (`Road::keeps_off`, `terrain.md`) or over a hole.

## In a box

- **A `strewn` with a `size` grows on the topmost still solid in its box**, "down" being the box's, so turned over it
  sows a wall.
- The solids are sounded into an unseen ground (`Ground::sounded`, `MOST_ACROSS`); from there it is a terrain's sowing.
- Sounded again as still solids change (`Boxes`, `Physics::solids_as_they_were`). In the editor the world is placed for
  it and left as found.
- **A played world is never placed for it**: before the first step a throwaway `Physics` is used
  (`Physics::of_what_stands_still_in`), so bodies are untouched to the bit; the same ground sows nothing anew
  (`Ground::is_sounded_as`).

## Detail

- All is there while `PIXELS_HIGH_WHEN_THINNED` high, mesh by `TRIANGLES_A_SQUARE_PIXEL`, each eye by its own pixels
  (`Strewing::stood_into`).
- `Mesh::lighter` chains are made at import. **They must reach very few triangles**: a far forest costs its coarsest
  mesh times its trees (6 ms against 1).
- **Thick growth costs rays, not triangles** (19 of 28 ms in a meadow). Fewer, thicker tufts save 15 to 25 %, the
  plant maker's choice. Did not help: quarter turns, fewer longer triangles; coarser meshes sooner saves a little and
  shows blots.
- **Leaves and blades let light through** (`Plant`, `render.md`), or a meadow against the sun is black.

## Underfoot

- What `yields` lies down and stands again after `SECONDS_UNTIL_IT_STANDS_AGAIN`, by trails of marks
  (`growth_is_trodden`, `Trodden`, `METRES_BETWEEN_MARKS`).
- Worked out from the clock, never counted down, so alike at any frame rate.
- **The shader bends them** (`lyingAt`), so eye, rays and maps agree (`MOST_OVER_A_CROWD`). Whole tufts lean, so small
  tufts give finer trails.

## Solid ones

- A `solid` beside says what stops people: `cylinder` for trunks (centred at the foot), `hull` for stones; `mesh` is
  copied per plant, so only for few triangles.
- **Felt where drawn**: `Ground::grown_between` uses the same chances, `Grown::turned` turns as the shader does.
  Thinned and wind-bowed ones are felt upright. Walkers go round (`navigation.md`).
