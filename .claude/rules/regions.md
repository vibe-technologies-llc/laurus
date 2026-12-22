---
paths:
  - "crates/laurus-runtime/src/regions.rs"
  - "crates/laurus-runtime/src/saves.rs"
  - "crates/laurus-runtime/src/stage.rs"
  - "crates/laurus-runtime/src/beside.rs"
  - "crates/laurus-runtime/src/prefabs.rs"
  - "crates/laurus-runtime/tests/regions.rs"
  - "crates/laurus-scene/src/prefab.rs"
---

# Regions: a world that is never loaded whole

A region is a prefab (`scene.md`) whose contents are there only while someone is near:

```toml
[entities.village]
from = "village.toml"
place.at = [1200.0, 0.0, -300.0]
region.reach = 250.0
```

- **`reach` is metres from its own place to where one looks from**: its contents come within it and go
  past a tenth more, so standing on the line does not bring them back and forth. It counts only beside a
  `from`. The entity itself always stands, with whatever other parts and scripts it has, so a world's regions
  are all known to it and what is in them is not.
- **Where one looks from** (`LooksFrom`, `from_where_one_looks`) is the view the game watches, or else who
  flies; a capture says it is seen from the view it is of, and waits until everything near that is here. A host looks
  from whoever joined it as well (`AlsoLooked`), and who joined brings in none by themselves: they are told
  (`net.md`, *Only what is near is told*).
- **Every eye that is open counts** (`LooksBeside`, `from_all_one_looks`): a region is here, a cloth goes on and feet meet the ground
  while any is near (`a_region_is_here_while_any_eye_is_near_it_and_goes_once_none_is`). The stage says where they are
  (`Stage::also_shows`) and a tape keeps it with each frame, so what is played back brings in the same.
- **What a game did in a region is kept and is there when it comes back**
  (`a_region_comes_as_one_nears_it_and_is_found_as_it_was_left`): as it goes, it is written as the same
  table a save holds of a scene (`section_of`): what differs, what its scripts keep, what moves and
  what is asked for later. A save holds one for every region that was ever changed, here or away; of one that is here it is
  made off the frame (`scene.md`). What
  was asked for later and fell due while it was away is told as it is back.
- **What belongs to a region is what hangs from its entity.** What a game lets go of there, or makes
  without a parent, is of the scene and stays; what it hangs in there goes and comes with it. The region
  that holds who is watched never goes.
- **Regions hold regions**: an inner one is known once the outer one is here, goes before it, and goes
  with it however far its own reach is.

## How one comes

- **One at a time, the nearest first**, read and unfolded on a thread of its own
  (`Regions::follow`), with what was kept of it already made to it. Files read stay read for the next
  region, but not the region's own.
- **It stands up a subtree at a time**, so long as a frame has spent less than `SPENT_ON_A_FRAME`, and is
  taken down the same way.
- **Nothing acts until all is there** (`WHAT_ACTS`): scripts, bodies and walkers are put on last, once every
  entity stands and the form of every solid model has come or is known to be missing. So a script finds
  its neighbours in `begins` and nothing falls through a floor that is on its way. Then the region's entity is
  `told` that it `came`.
- **A scene begins with what is near already there**, and its clock waits until it is.
- **What is looked at each frame does not grow with the world**: every region that is here or wanted, and
  `LOOKED_AT_IN_A_FRAME` of the rest in turn. Walked through at 75 m/s, 1600 regions of 400 solid
  models each cost 1.7 ms a frame in all and 4.5 ms at worst.
- **A file written again is followed in what is here and read anew by what is away**
  (`a_region_written_again_is_followed_where_it_is_here_and_where_it_is_away`).

## While it is edited

Everything is unfolded, since all of it can be chosen and written back, but what is in a far region is
`Afar`: its models are neither loaded nor drawn and its lamps are out (`far_regions_fade`,
`what_is_in_a_region_is_placed_only_while_one_is_near_it`).

What a script `bring`s is unfolded whole, regions in it and all.

## Far from the origin

Places are of 64 bits in the scene, in physics and until the renderer takes the eye from them, so nothing
on the device ever sees a large number:
`a_thousand_kilometres_from_the_origin_all_looks_and_falls_as_it_does_beside_it` holds it, picture and fall.
Models and what hangs in a panel are in metres from their own place, in 32 bits.
