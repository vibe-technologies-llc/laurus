---
paths:
  - "crates/laurus-runtime/src/regions.rs"
  - "crates/laurus-runtime/src/regions/**"
  - "crates/laurus-runtime/src/saves.rs"
  - "crates/laurus-runtime/src/stage.rs"
  - "crates/laurus-runtime/src/beside.rs"
  - "crates/laurus-runtime/src/prefabs.rs"
  - "crates/laurus-runtime/tests/regions.rs"
  - "crates/laurus-scene/src/prefab.rs"
  - "crates/laurus-editor/src/document/cutting.rs"
  - "crates/laurus-editor/src/panels/reaches.rs"
---

# Regions: a world that is never loaded whole

A region is a prefab (`scene.md`) there only while someone is near:

```toml
[entities.village]
from = "village.toml"
place.at = [1200.0, 0.0, -300.0]
region.reach = 250.0
```

- **`reach` is metres from its place to where one looks from**; it goes past a tenth more, so the line does not flap.
  Only with `from`. The entity itself always stands.
- Looks from the watched view or who flies (`LooksFrom`), every open eye (`LooksBeside`, taped), and for a host its
  joiners (`AlsoLooked`; `net.md`, *Only what is near is told*).
- **What a game did there is kept** (`section_of`, as a save holds a scene), saved too; what fell due while away is
  told on return (`scene.md`).
- What hangs from the entity is the region's; what is made without a parent is the scene's. The watched one's region
  never goes.
- An inner region is known once the outer is here and goes with it.

## How one comes

- One at a time, nearest first, on its own thread (`Regions::follow`).
- **What lies the way one goes comes sooner** (`Going`, `Way`, three seconds ahead); what goes is still judged from the
  eye.
- Stood up and taken down a subtree at a time within `SPENT_ON_A_FRAME`.
- **Nothing acts until all is there** (`WHAT_ACTS`: scripts, bodies, walkers last, after solid forms), so nothing falls
  through a floor on its way. Then it is told it `came`.
- A scene's clock waits for what is near.
- **Per-frame looking does not grow with the world** (`LOOKED_AT_IN_A_FRAME`).

## How much of them there is

- **Held to a budget** (`Most`, `Room`): `memory_for_regions`, else what the card has less a quarter for textures
  (`streaming.md`). Past it the farthest goes.
- A region weighs its files at coarsest textures (`least_bytes_of`), a shared file once, a never-loaded one nothing.
- **One stood in or near never goes** (`SHARE_OF_ITS_REACH_ABOUT_IT`, or holding the watched), budget overdrawn.
- No swinging: here counts a tenth nearer, a newcomer leaves a sixteenth spare, weighed four times a second.

## Cutting a scene into regions

*Cut into regions…* (`cutting.rs`) makes `<scene>-regions`, by grid or selection.

- **One deed, ids kept**; if one cannot be cut none is.
- What is wider than a cell, walkers, views, panels, cutscenes, placeless things, regions and what they name stay.
  What names one another goes together. A reach is as small as may be.

## While it is edited

Everything is unfolded, but far regions are `Afar`: no models loaded or drawn, lamps out. What a script `bring`s is
unfolded whole. While playing, an edit goes to the region if here, else into what is kept (`regions/edited.rs`,
`scene.md`), and it does not come before refolded (`is_out_of_date`). `Reaches` draws rings in the view.

## Far from the origin

Places are 64-bit in scene and physics until the renderer takes the eye off, so the device sees no large number
(`a_thousand_kilometres_from_the_origin_all_looks_and_falls_as_it_does_beside_it`). Models and panel content are
32-bit about their own place.
