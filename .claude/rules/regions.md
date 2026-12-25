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
region.comes = "near"
```

- **`comes` says what brings it**: `near` (unsaid), an eye within its reach; `asked`, nothing but a script, so no eye,
  way ahead or joiner does. Its `reach` then still says what is told over the network and what is stood in.
- **`reach` is metres from its place to where one looks from**; it goes past a tenth more, so the line does not flap.
  Only with `from`. The entity itself always stands.
- Looks from the watched view or who flies (`LooksFrom`), every open eye (`LooksBeside`, taped), where each companion's
  person stands (`where_companions_are`, their body and not the picture; `platform.md`, *Players*), and for a host its
  joiners (`AlsoLooked`; `net.md`, *Only what is near is told*). The way ahead is the first's alone.
- **What a game did there is kept** (`section_of`, as a save holds a scene), saved too; what fell due while away is
  told on return (`scene.md`).
- What hangs from the entity is the region's; what is made without a parent is the scene's. The watched one's region
  never goes, by a script neither, and neither does one that holds a companion's person (`holds_who_plays`).
- An inner region is known once the outer is here and goes with it.

## How one comes

- One at a time, nearest first, on its own thread (`Regions::follow`).
- **What lies the way one goes comes sooner** (`Going`, `Way`, three seconds ahead); what goes is still judged from the
  eye.
- Stood up and taken down a subtree at a time within `SPENT_ON_A_FRAME`.
- **Nothing acts until all is there** (`WHAT_ACTS`: scripts, bodies, walkers last, after solid forms), so nothing falls
  through a floor on its way. Then it is told it `came`.
- A scene's clock waits at its beginning for what is near and for what a script asks for as it begins.
- **Per-frame looking does not grow with the world** (`LOOKED_AT_IN_A_FRAME`).

## What a script asks of one

`bring_in_region`, `let_region_go`, `leave_region_to_nearness` and `region_state` (`regions/asked.rs`), on the entity
that has the region; one that is gone or has no region the engine follows is refused (`Refusal::Gone`, `Without`). What
was asked is one of three, kept by id apart from the region, so it lasts while an outer one is away:

- **Nothing** (unsaid, or left to nearness): it comes and goes as `comes` says.
- **Brought** (`Wish::Brought`): it is wanted however far anyone is, comes before those by nearness, and is let go
  for room only after all of those that are not stood in.
- **Let go** (`Wish::LetGo`): it goes, or stays away, however near anyone is. Still coming, it is given up with
  nothing told, and what was kept of it stays.

- **An inner one goes with its outer**, brought or not, and comes back with it if still brought.
- **Holding who is watched, or a companion, it stays**, whatever was asked: the verb answers nothing, the state stays `here`, and it goes
  once they are out of it.
- **`region_state`** is `away`, `coming` (queued, read, stood up, or waiting for room, which the log says once), `here`,
  `going` or `failed` (its file cannot be read, said once; asking to bring it again tries again).
- **Before one goes it is told** (`told`, `"goes"`), by nearness or a script: the entity that has it and every script in
  it hear it, and only then, a frame later, is anything taken down. It cannot hold it back, and what they change is kept.
- Saved as `asked_of_regions`, renamed with the ids; a save without it asks nothing.

## How much of them there is

- **Held to a budget** (`Most`, `Room`): `memory_for_regions`, else what the card has less a quarter for textures
  (`streaming.md`). Past it the farthest goes.
- A region weighs its files at coarsest textures (`least_bytes_of`), a shared file once, a never-loaded one nothing.
- **One stood in or near never goes** (`SHARE_OF_ITS_REACH_ABOUT_IT`, or holding who plays here), budget overdrawn.
- No swinging: here counts a tenth nearer, a newcomer leaves a sixteenth spare, weighed four times a second.

## Cutting a scene into regions

*Cut into regions…* (`cutting.rs`) makes `<scene>-regions`, by grid or selection.

- **One deed, ids kept**; if one cannot be cut none is.
- What is wider than a cell, walkers, views, panels, cutscenes, placeless things, regions and what they name stay.
  What names one another goes together. A reach is as small as may be.

## While it is edited

Everything is unfolded, but far regions are `Afar`: no models loaded, and `OutOfSight` with what is hidden (`scene.md`).
What a script `bring`s is unfolded whole. While playing, an edit goes to the region if here, else into what is kept
(`regions/edited.rs`, `scene.md`), and it does not come before refolded (`is_out_of_date`). `Reaches` draws rings in the
view.

## Far from the origin

Places are 64-bit in scene and physics until the renderer takes the eye off, so the device sees no large number
(`a_thousand_kilometres_from_the_origin_all_looks_and_falls_as_it_does_beside_it`). Models and panel content are
32-bit about their own place.
