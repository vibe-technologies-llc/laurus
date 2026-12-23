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
  made off the frame (`scene.md`). Whoever was called anew in its file since is found as the save is loaded, before the region comes,
  so only the files of regions a save holds are read ahead (`scene.md`). What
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
- **What lies the way one goes comes sooner** (`Going`, `Way`): how fast an eye goes, smoothed over a quarter of a second,
  says where it will be in three seconds, and a region is as near as that stretch passes it. So one ahead is wanted from
  further off than its reach, and before one behind that is as near
  (`a_region_ahead_comes_before_one_behind_that_is_as_near_and_from_further_off`). What is here still goes by where the eye
  is, and an eye that is set down elsewhere, faster than anything goes, is on its way nowhere. Two that both lie on the way
  are ordered by the mean of how far they are from the eye and from the way.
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

## How much of them there is

- **What the regions hold is kept to a budget** (`Most`, `Room`), and past it the farthest goes before its reach says so
  and does not come back until there is room. `memory_for_regions` in `project.toml` says it in megabytes, for a game that
  means to look the same on every card; with nothing said it is what the card has left, a quarter of it kept for finer
  textures (`streaming.md`).
- **A region weighs what its files hold on the device** (`least_bytes_of` of models, terrains and what is strewn), its
  textures at their coarsest, since the finer levels give way by themselves (`streaming.md`). A file two regions name
  counts once, so taking down one of a pair of alike streets is not thought to free anything. A file that was never
  loaded weighs nothing until it was, once.
- **One that is stood in or near never goes, whatever the budget**: within a quarter of its reach
  (`SHARE_OF_ITS_REACH_ABOUT_IT`) and as far as what is in it spreads, or holding who is watched
  (`the_farthest_region_goes_where_there_is_no_room_and_never_one_that_is_stood_in`). A budget too small for that is
  overdrawn and not obeyed.
- **Nothing swings back and forth on the line**: what is here counts a tenth nearer than what is not, one that comes has to
  leave a sixteenth to spare, all are weighed four times a second, and once one that is here has gone none that is farther
  takes its room (`one_that_is_here_does_not_give_way_to_one_that_is_as_near`).

## Cutting a scene into regions

*Edit, Cut into regions…* in the editor (`cutting.rs`) makes regions of a scene that was written in one: by a grid, or one of
what is chosen. The files lie in a folder beside the scene, `<scene>-regions`.

- **It is one deed**, undone at once, over the same `stands_in` that lets a prefab give way for what it was made of
  (`editor.md`), so every id stays as it was within its region and every name of it follows
  (`a_scene_is_cut_by_a_grid_in_one_deed_and_all_in_it_stands_where_it_stood_under_the_id_it_had`). Where one cannot be cut
  none is, and the files written for it are taken back (`a_cut_that_cannot_be_leaves_the_scene_as_it_was`).
- **What is wider than a cell stays in the scene**, as do people who walk, views, panels, cutscenes, what has no place, other
  regions, and whatever one of these names: the ground and the one who plays have to be there always. What names one another
  goes into one region together, so nothing asks for what is not here.
- **A region's reach is no larger than it has to be**: how far one wants to see its nearest thing, and the spread of what is in
  it about its middle, where the region stands.
- **It plays as the whole did** (`a_scene_cut_by_a_grid_plays_as_the_whole_did`).

The viewport shows the reach of a region as a ring on its level (`Reaches`): of those chosen always, with a fainter one
where it goes, and of up to 64 others while marks are shown, those whose edge is nearest.

## While it is edited

Everything is unfolded, since all of it can be chosen and written back, but what is in a far region is
`Afar`: its models are neither loaded nor drawn and its lamps are out (`far_regions_fade`,
`what_is_in_a_region_is_placed_only_while_one_is_near_it`).

What a script `bring`s is unfolded whole, regions in it and all.

While it plays, a change to what is in a region goes to it at once where the region is here, and into what is kept of it where it is not, by the
field as well (`regions/edited.rs`, `scene.md`), so it comes as it was left but for what was changed
(`what_stands_in_a_region_takes_a_change_whether_it_is_here_or_not`). What is folded away of it is folded anew in the first frame without
a change, so a drag folds nothing, and it does not come before that (`is_out_of_date`). A thing becomes a region or ceases to be one in place
(`a_region_comes_to_be_and_ceases_to_be_one_while_it_is_played`).

## Far from the origin

Places are of 64 bits in the scene, in physics and until the renderer takes the eye from them, so nothing
on the device ever sees a large number:
`a_thousand_kilometres_from_the_origin_all_looks_and_falls_as_it_does_beside_it` holds it, picture and fall.
Models and what hangs in a panel are in metres from their own place, in 32 bits.
