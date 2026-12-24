---
paths:
  - "crates/laurus-navigation/**"
  - "crates/laurus-runtime/src/navigation.rs"
  - "crates/laurus-runtime/src/navigation/**"
  - "crates/laurus-physics/src/lying.rs"
  - "crates/laurus-physics/src/still.rs"
  - "scenes/**"
---

# Navigation

Walkers sent somewhere find their own way: a mesh of where a walker can stand, laid in tiles around those who need
it, links where one leaves the ground (a ladder, a drop, a leap, a vault, a door), ways found over both, and crowds that
step around one another, all driving the walk through its one wish
(`physics.md`, *The walk*). `laurus-navigation` holds the mesh, the ways and the crowd and reaches no workspace crate:
it is handed triangles and gives back points and velocities. `laurus-runtime` feeds it from the physics and drives
the walkers (`navigation/` beside `game.rs`).

## Taken and written

- **The tiles are laid by `rerecast`**, a pure-Rust port of Recast: heightfield, filters, compact field, erosion by the
  radius, watershed regions, contours and polygons. It is what Recast has been proved by for years, and none of it is
  worth writing again. Recast's C++ was not taken, nor its off-mesh links: they are laid into a tile and cannot cross one.
- **Everything after the polygons is ours**, in doubles: the joins between tiles, the search, the funnel and the
  crowd. landmass was passed over: it keeps its world in single floats, and a world here is far from its origin and
  played back from a tape to the bit. oxidized-navigation lives in Bevy's app and schedule, which this world has not.

## Tiles

- **A tile is `METRES_OF_A_TILE` across, named by `TileAt`**, whatever the walker; the cells inside it are about half
  its radius, so a tile is `Stride::cells` of a whole number of them. What a walker is (`Stride`: radius,
  height, step, slope) is a walker's own fields, so walkers of one size and `passes` share a mesh, and another size
  has one of its own. One who may leave the ground (`Able::leaves_the_ground`: it drops, leaps or vaults) shares with
  others who may, since its tiles read `LEAPT_ACROSS_AT_MOST` further and look for ledges; who walks and climbs alone pays
  for none of it.
- **A tile is laid in its own frame**, its corner and lowest point taken away in doubles before anything is single, so
  one far from the origin is laid as well as one beside it (`a_tile_far_from_the_origin_is_laid_where_its_floor_is`).
- **What fills is sliced**: Recast sees surfaces, so a box would be a room with a floor inside it. A shape that is
  filled (`Shape`) is cut by upright planes through the middle of each row of cells and the cuts marked unwalkable,
  so nothing is stood on inside a wall or a block.
- **Heights are cells of a tenth of a step** (`Stride::rise`), and a step is counted a cell short of itself, so a
  ledge a little higher than a step never rounds down into one
  (`a_walker_stands_on_floors_ramps_and_stairs_and_not_in_walls_on_cliffs_or_under_tables`).
- **A tile reads past its edge by its border**, the radius and three cells more (`Stride::reach_past_a_tile`), so a
  wall just over the edge keeps the walker as far from it as one inside does. Its border sides are kept as such and
  **joined to the tile beyond wherever they overlap**, at a height no further apart than a step
  (`tiles_are_joined_at_their_edges`). A tile with nothing to stand on is not laid.
- **A hole in a terrain is an edge as any other**, since a terrain's triangles are those that are left of it (`terrain.md`, *Holes*): ways
  go round it, and in through the one a cave's mouth is, over the floor of the model behind it
  (`a_cave_is_seen_lit_entered_and_fallen_into_through_the_holes_of_a_terrain`).
- **`Mesh::lay` and `Mesh::lift` add and take away one tile** and its joins, and `Mesh::laid_as` counts how often a
  place was laid, so a way knows when what it went over changed.

## Kinds of ground

- **A polygon is all of one kind** (`Footing`, a small number; `Footing::PLAIN` is ground of none). `Tile::built_over` asks what is underfoot at the middle of every cell that is walked, once
  it is worn back by the radius, and Recast keeps areas apart from there on: no region, contour or polygon spans two. Both tiles at an edge ask at the same places, so a border goes on
  over it (`borders_of_kinds_meet_across_tiles_and_leave_no_gap_between_them`), and a patch smaller than what Recast drops as an island is kept, since it is joined to what is around it
  (`a_patch_of_a_kind_however_small_is_no_hole`). From the side a run is parted where the kind under its columns changes. The crate knows numbers alone; whose names they are is said above it.
- **What a kind costs is on who walks and never in the mesh** (`Able::tolls`): so many `Toll::Times` a metre gone, from a hundredth to a thousand, 1 where nothing is said, or `Toll::Never`. So those
  who mind different things share tiles, and links keep the cost they have.
- **The guess never overstates**: what is left is counted at the least a metre costs of what is laid now (`Tolls::least_of`), at most 1, so a cheap road far aside is found
  (`a_road_that_costs_next_to_nothing_is_found_far_off_and_left_as_soon_as_it_pays`), and who finds nothing cheap searches as little as before.
- **Between two kinds a way bends as light does**: a side between them is crossed where both parts together cost least (`Gate::touched_between`), and the funnel is pulled taut in stretches of one cost, their
  ends moved until none gains (`pulled_over_kinds`). It is pulled within the polygons the search went over, so it cuts no corner through what it was led round
  (`dear_ground_that_must_be_crossed_is_crossed_nearly_straight_across`).
- **Ground never walked is no ground to whoever never walks it**: no way goes onto it, by a side or by a link, and a goal on it is not reached
  (`a_way_only_over_dear_ground_is_taken_and_one_over_what_is_never_walked_is_refused`), unless what is allowed is within the two cells a border is rounded by. One who stands on it all the same, shoved there, leaves it by
  the shortest and goes on (`one_shoved_onto_ground_never_walked_leaves_it_by_the_shortest_and_goes_on`).

## Links

- **A link leads from one place of the mesh to another over what the mesh does not lay** (`Link`: two ends, `By` what one gets
  over it, how high it goes `over`, what it `costs` in metres). It leads one way; one that `goes_back` is two. What is looked for
  is a `Sought`, two `End`s with how far around each ground is taken, kept beside the tiles and tied again to the polygons
  nearest whenever a tile under an end is laid or lifted, so a link may cross from one tile to another
  (`a_gap_on_the_edge_between_two_tiles_is_leapt_as_any_other`).
- **A ladder is found in the world**: a shape with `Shape::is_climbed` gives a link at each of its wide upright faces, from its foot to the
  ground past its top (`ladder_of`), both ways. One that stands out above its top by more than a step leads up alone, since the walk
  takes hold of a ladder from above only where it hangs under an edge
  (`a_ladder_that_stands_out_above_its_top_leads_up_alone`).
- **Ledges are found with the tile** (`past_the_ledges_of`): each metre along every side of a polygon that is a wall, the heightfield's own columns are
  walked outward, every one as wide as the walker is (`nobody_is_led_between_bars_too_close_to_get_through`), up to `LEAPT_ACROSS_AT_MOST` metres. Ground lower and right past the edge is a drop,
  ground past a gap a leap, ground past something low and thin a vault; a rail, a wall or a roof too low stops it, and
  a whole foot must stand where it lands
  (`nobody_is_led_off_an_edge_through_a_rail_or_onto_what_is_too_low_to_stand_under`). Nothing lands deeper than `DROPPED_AT_MOST`
  metres, which is also the most `navigates` may say it `drops`, or every roof of a town would lead to its street. A tile keeps `MOST_IN_A_TILE` at the most.
- **What one can do is asked by the search and never of the mesh** (`Able`): whether it climbs, how far it drops, how fast it leaps up, runs and falls, how high it
  vaults, and links kept from it. So those who can do more and less share tiles
  (`one_who_cannot_climb_goes_round_by_the_stair_and_one_who_can_takes_what_is_shorter`), and a leap is
  taken only if the arc carries over it (`Able::pace_of_a_leap`).
- **What the world does not say is authored**: `crossing` leads from its place `to` another, `by` walk, door, climb, drop, leap or vault,
  back too where it `goes_back`, not while it is `shut`, only for walkers of the layers it `serves`, and costing more by `costs`
  (`a_crossing_leads_who_it_serves_while_it_is_not_shut`). An end with no ground `within` it leads nowhere until there is some.
- **A door stands in the mesh**, a wall across the middle of its crossing as wide as its `within` either side, whatever its leaf is made of: a
  leaf that swings is a body and no part of what stands still, and the mesh would run through it.

## In a flat scene

`Seen` says how what is walked is seen: in depth, from the side or from above (`2d.md`). A mesh, its links, the search and the walkers' following are
the same for all three, over the ground's own x and z; `Seen::laid` puts a place of the world there and `Seen::told` gives one back at the depth of who
asks, so nothing past the feeding (`tiles.rs`) and the driving (`agents.rs`) knows of it.

- **From the side a tile is worked out and not rastered** (`Profile`): Recast lays surfaces, and here there is one line of them, under roofs that are no
  roofs. What is solid is cut by the plane (`cut_by_the_plane`), a flat shape's outline filled between its sides, and each column of cells, a quarter of the walker's
  radius wide, says where one stands: on what is solid, on a platform, on the top of a ladder, with room for the walker's width and height. Only what is solid
  takes room, so one walks under a platform lower than they are (`platforms_are_walked_under_leapt_up_through_and_dropped_through`).
- **A map of tiles gives the cells that are filled and not only its sides** (`filled_with` of a `Shape`): its outline lies in blocks and in part, and inside cannot be told from
  outside by counting sides of which some are elsewhere. `Physics::still_between` tells it as one ground, its platforms and its ladders, each cut from the grid over what the tile laid
  needs (`TilesStood`), and `Physics::still_as_it_was` signs it by the patches painted there and not by its solids, whose runs reach far past what changed. So a tile
  painted lays anew the ground beside it and no other, the same as if the map had been made so
  (`a_map_painted_is_laid_as_one_made_so_and_only_the_tiles_beside_what_changed_are_laid_anew`).
- **Columns that go on into one another are a run**, laid as polygons a fifth of a metre deep; where two runs meet, as where a platform begins on a
  slope, they are joined one way each: up from below both, on from above only onto the higher, since feet level with a platform stay on it
  (`a_platform_that_begins_on_a_slope_is_joined_to_what_goes_on_under_it`). Only the row of tiles that holds the plane is laid.
- **Links are found from the runs** (`runs.rs`), at the same metres as in 3D: off an edge, over a gap, over a low wall, and beside them what a plane has
  alone: up through a platform and down through one, each metre along it, and up an edge as high as `LEAPT_UP_AT_MOST` beside what is dropped off it,
  begun a little off the wall so nobody meets its underside.
- **A ladder in front leads between every floor it passes and its top** (`Link::in_front_at` says where along the plane it is climbed), so one gets off at any
  (`a_ladder_in_front_leads_to_each_floor_it_passes_and_to_the_one_on_its_top`).
- **They are led by the wish as ever**: up and down it on a ladder, down and a leap to drop through a platform
  (`a_walker_in_a_plane_finds_its_way_up_a_ladder_and_drops_through_a_walkway_and_off_a_shelf`,
  `a_way_in_a_plane_ends_alike_at_every_rate_of_frames`).
- **From the side one lets the other by** (`made_room`, `navigation/passing.rs`): there is one way along and nowhere to step to, so no crowd steers there. Of two who
  meet, one stands back and the other walks by in front of it. Turning back to where there is room would leave a ledge with none stuck for good, and
  two who both walk on are walked through. It is worked out each step for all together, from where they are and mean to go:
  - Who heads left waits for who heads right, so of two crowds one passes whole while the other stands
    (`two_crowds_heading_opposite_ways_pass_by_one_another_and_nobody_walks_through_anybody`). Who has been held up for three seconds goes before all who
    have not, the longest held first, so nobody waits for good; who goes first follows nobody either, or two who each stand behind one who waits for the
    other would never be done.
  - Who walks faster keeps a quarter of a metre behind who walks slower, and goes by after those three seconds
    (`who_walks_faster_keeps_behind_who_walks_slower_a_while_and_then_goes_by`). Who stands is walked by at once, and so is a queue at a link.
  - One nobody leads, as a person, is let by as they come and gone by once they have stood in the way for a second, but only by who is sent past them:
    who is sent to them, as one who chases, is stopped by them as ever
    (`whoever_nobody_leads_is_let_by_as_they_come_and_gone_by_as_they_stand`).
- **Who stands back is no obstacle meanwhile**: `lets_by` of their `walker` (`physics.md`), set on one of the two from just before they would touch until they are apart, so nobody is
  pushed, off an edge or at all (`two_who_meet_on_a_ledge_or_a_stair_let_one_another_by_and_neither_falls_off`). Everyone else, who stands where they were sent
  too, is as solid to a person as their layers say. Layers that go through one another change nothing of who waits
  (`two_whose_layers_go_through_one_another_make_room_all_the_same`). `scenes/yard.toml` has two porters who meet on their rounds. For a hundred on one floor it costs
  0.02 ms a step of the 0.47 they take, as much as the crowd does from above (`what_a_hundred_who_make_room_cost`).
- **Who stands where another is sent steps along** to the nearest free place and comes back as it can, as in 3D, but only for that: who merely passes needs no room
  (`who_stands_where_another_is_sent_makes_room_along_the_ledge_and_comes_back`).
- **Who waits for a link does not back off an edge** (`kept_off_an_edge`): on a walkway shorter than the queue they stand closer
  (`who_waits_for_a_ladder_on_a_walkway_too_short_for_the_queue_never_backs_off_its_edge`), and who comes off the ladder walks by them.
- **Down a ladder in front one goes on until level with the floor** and only then steps off (`climbs_in_front`), since the walk steps off no higher than 3 cm above one:
  begun higher, who came down at 2 m/s hung there for good (`a_ladder_come_down_at_any_pace_is_got_off_at_its_foot`).
- **From above the picture is the ground**: what is solid stands on a floor as walls a walker high, filled inside (`stood_upright`), and Recast lays the
  rest; no one climbs, drops or leaps there, and the crowd steers all as in 3D
  (`walkers_in_a_plane_seen_from_above_go_round_its_walls_and_one_another`,
  `two_crowds_in_a_corridor_seen_from_above_step_round_one_another`).
- **A walker in a plane is not turned**, since its bearing would turn its picture: `heads` mirrors that (`2d.md`).

## Ways

- **`Mesh::way` is a search over polygons and a funnel through their sides**: each polygon is entered where its side
  makes the way over it to the goal shortest (`touched_between`), whether it lies between the two or behind one, so the search's lengths are those of the way and not of polygons' middles
  (`a_way_goes_around_a_wall_as_short_as_it_can`, `a_way_begun_beside_the_edge_of_a_tile_never_sets_out_away_from_where_it_leads`), and the funnel pulls the corners taut. A polygon come to twice keeps
  the way whose length and what is left together are less, not the one gone least: links come in at places far apart
  (`a_wall_is_vaulted_near_the_straight_way_and_not_far_aside`).
- **`Mesh::way_of` and `Mesh::way_toward` are asked what one is `Able` to do** and go over links as over sides; `Mesh::way` is for who only walks. The
  funnel is pulled taut between links, and `Way::crossed` says at which point each begins, so the point after it is its far end.
- **A start or a goal is the nearest place on the mesh** within two metres across and a walker's height up or down,
  heights counting double. A start off the mesh is refused (`a_way_from_the_air_is_refused`), as a goal is by
  `Mesh::way`.
- **`Mesh::way_toward` gives the way as far as it goes**, with `reaches` saying whether it got there, and searches no
  more than `MOST_SEARCHED` polygons, so a goal in a tile not laid yet is walked toward and the rest found as it comes
  (`a_way_over_a_tile_lifted_away_is_refused_and_one_short_of_it_says_so`).

## Crowds

- **`Crowd::steered` is ORCA**, the reciprocal avoidance of RVO2, in doubles on the ground's plane: each `Mover` is
  given the velocity nearest the one it wants that meets no one within `seconds_ahead`. Those who give way take half
  of each avoidance and leave the other half to the one they meet; one who does not (a walker no navigation leads,
  a person) is gone around whole (`one_who_does_not_give_way_is_gone_around_by_one_who_does`).
- **Who has someone to avoid keeps a little to the right** (`KEEPS_TO_THE_RIGHT_BY`), or two meeting head on would
  stand forever where their halves cancel (`two_crowds_crossing_keep_apart_and_all_arrive`).
- **Neighbours are found by a grid and taken in the order they came**, so the same movers give the same velocities.

## In the world

- **`navigates` leads a `walker`**: `to` is where it is sent, `speed` how fast, `radius` how much room it keeps
  (the walker's half width unless said), `within` how near is there, and `arrived` is set once it is. It is a part,
  so a save keeps where a walker was sent and it goes on there once loaded
  (`a_save_keeps_where_a_walker_was_sent_and_it_goes_on_there_once_loaded`); its way is not kept and is found again.
- **Tiles are laid around who `navigates`, and around nobody else**: each tile within `REACH_OF_AN_AGENT` of one,
  nearest first, sixteen begun a step, and lifted once none is within a quarter more. So nothing grows with the world,
  only with who is in it; a walker given `navigates = {}` and sent nowhere has the mesh laid around it for `path`.
- **A tile is made on threads and laid a set number of steps after it was begun**, in `Fixed::Answer` (`tiles_are_laid`): the triangles it is
  made of are gathered first (`STEPS_TO_GATHER_A_TILE`) and then laid, over `STEPS_TO_LAY_A_TILE` and one more for every `TRIANGLES_LAID_IN_A_STEP`
  (`a_heavy_tile_is_given_more_steps_to_be_laid_than_a_light_one`), so what waits is worked out from the world and never from a clock. What is due is
  waited for, and made by the step itself where no thread has taken it up (`Promised`). So the mesh is the same on every machine and at any rate of frames
  (`the_same_tape_plays_the_same_way_at_any_rate_of_frames`).
- **What a tile is made of is what stands still**: `Physics::still_between` gives every solid with no
  body or a fixed one, that is no sensor and that the walker's layers meet, whose triangles are worked out on the tile's thread by `Stood::felt`, and
  `Physics::groves_between` what is strewn there, whose trunks are worked out on the tile's thread by `Grove::felt` whether anyone is near them or not
  (`trunks_that_are_strewn_are_walked_round`). `Physics::still_as_it_was` signs the same set, a grove by a number it is given each time it changes, and a few tiles a step are signed again; one whose signature
  changed is built again. That is how a region that comes or goes changes the mesh, as anything placed or removed
  does (`tiles_come_with_what_is_solid_and_go_with_it_and_a_way_over_them_goes_too`).
- **What lies loose is gone around** (`Physics::lying_between`, `lying.rs`): pieces, crates, a parked car, any loose body that has stayed within 5 cm and a tenth of a radian for half a second, or is at rest as it is
  first seen, as after a load. It is laid where it lay down and stays so while it stirs less than that. One that creeps, as down a slope that barely fails to hold it, is laid anew each time it has
  crept so far and is at no time missing. A heap is laid once, for it falls asleep (`breaking.md`, *A heap comes to rest*). It is taken out as it goes
  (`what_lies_is_laid_into_the_mesh_and_taken_out_as_it_goes`, `a_walker_goes_round_loose_things_that_lie_in_its_way_and_moves_none_of_them`). `Physics::lying_as_it_did` signs it with the rest, so it costs
  a few tiles a step and no more. `Physics::notes_what_lies` is asked only while somebody finds a way.
- **Left out is what is lighter than `LIGHTEST_GONE_AROUND`**, a stone a fifth of a metre across: the walk steps on nothing loose but shoves it, and that much is shoved without slowing
  (`crumbs_that_lie_in_the_way_are_walked_through_and_shoved_aside`). So it is weight and not height that tells. Left out too is what a joint holds, as a door, and what is led.
- **Nothing loose is stood on, however low** (`Shape::is_loose`): it is laid in cells after Recast has made low things walkable, and no vault is found over it, since the walk vaults and steps on what stands still alone
  (`what_lies_loose_is_gone_around_and_never_stood_on_or_led_over_however_low_it_is`). Seen from above it is a wall like any. Seen from the side it is left out: there is one way along, and it is shoved.
  So one whose only way is blocked `falls_short`, where it would have leaned on the heap.
- **Built when it is needed, never cooked**: in release a tile with forty boxes takes 5 ms and one over twenty thousand triangles 4 ms, 6 and 8 ms
  for who may leave the ground. In `valley` a tile takes 7 ms, and 12 to 20 ms for who may leave the ground; in
  `bistro-day`, whose heaviest tile is a million triangles, the median is 5 ms and the longest 0.2 s, and 25 ms and 0.3 to 0.5 s for who may leave
  the ground, beside other work. All of it is on threads, within the steps it is given, and beginning one costs the step a few microseconds, while a walker is eight
  seconds' run from the edge of what is laid. So there is no stored form of a tile and nothing to migrate.
- **A way costs a third to half a millisecond** over a hundred metres of four thousand polygons with four thousand links, a fifth more for who
  can take them all than for who only walks.
- **What one may do is on the `navigates` it has**: `climbs` ladders unless told not to, `drops` so many metres, `leaps` up so fast and `runs` so fast for it, all of them
  none unless said, so a scene that says nothing walks as before; what it `vaults` is the walker's own.
- **`agents_go` drives them in `Fixed::Decide`**, before the walk: who needs a way is given one off the step's thread,
  sixteen a step, when it was sent, when a tile it goes over was laid again, when its way fell short and a second has
  passed, or when it has gone nowhere for half a second while meaning to. It then follows the corners of its way, the
  crowd steers everyone together, and the velocity is its `Walking::wanted`, turned toward at a turn a second.
  Walkers that do not navigate are in the crowd as ones who do not give way.
- **One on a link is led by its wish alone** (`Led`, `leading.rs`): the wish into a ladder climbs it and the wish away comes down, a leap is
  the walk's own leap with the pace that lands it, taken with a run up where there is ground for one, a vault is a wall run at. So collisions, saves, tapes and the network hold
  as they do for a person, and it ends the same at 30, 60 and 144 frames a second (`a_climb_ends_alike_at_every_rate_of_frames`, and so for a drop, a leap and
  a vault). It is in the crowd as one who does not give way.
- **One that does not get over in time, or lands beside it, keeps from that link for twenty seconds** and looks for another way; on a ladder it first
  comes back down.
- **Nothing of a link is kept in a save**: one who hangs on a ladder with somewhere to go and no link takes up the one it is on, toward whichever end is
  the shorter way (`off_a_ladder`, `a_save_made_halfway_up_a_ladder_goes_on_up_once_loaded`).
- **A link is waited for in turn** (`Queues`): who comes within four metres takes a place, the first goes to its foot, the rest stand off, further the later they came, clear of whoever comes off.
  On a ladder one follows another up a height and a third apart; nobody sets out against someone coming, so a crowd going both ways shares one
  (`a_crowd_going_up_and_down_one_ladder_shares_it_and_all_arrive`). A first that does not come in six seconds goes to the back, so one hemmed in locks nobody out
  (`the_first_of_a_queue_that_never_comes_lets_the_next_go_before_it`).
- **A door is asked**: its crossing is told `asks_to_pass` with who asks, once a second, and the walker goes through once nothing stands between the ends
  (`Physics::room_past`), or gives it up after ten seconds (`a_door_is_asked_to_open_and_waited_for_and_gone_through`).
- **One that has gone as far as it can says so**: `falls_short` is set and told once the goal's tile is laid and no way reaches it, or it has stood short for three seconds; it looks again
  every second and goes on if a way comes (`one_who_does_not_climb_goes_round_by_the_ramp_or_says_it_cannot_get_there`).
- **A mind sends its walker through `navigates`** (`minds.md`): it gives one that has none `navigates`, sets its
  `speed` and `within`, and sends it again as what it goes to moves.
- **Arriving stops it** and tells it and all above it `arrived` (`an_agent_walks_round_the_wall_and_up_the_stair_to_where_it_was_sent`).

## What ground is called and what it costs whom

- **A kind of ground is a name a game gives** and the engine has no list of. It is said in three places, each where such words were already said: by a `footing` on an entity, a box, a ball or an
  outline from its place; by the `kind` of a cover of a terrain (`terrain.md`), a road's too; and by the kind of a tile (`2d.md`). There is no second word for any of them.
- **One rule says which holds** (`Footings::kind_at`): a `footing` over all else, of several the one with the highest `over` and then the one whose id comes last; then the tile under the feet, of the highest
  layer; then the cover that lies thickest on a terrain, within half a metre of its ground, so a bridge is not of the road under it. A cover with no `kind` that lies thickest is ground of none
  (`the_highest_of_footings_holds_and_over_a_terrain_any_does`,
  `what_covers_a_terrain_thickest_is_the_kind_of_ground_there_and_painting_it_lays_only_what_it_touches`).
- **From the side a tile counts under the feet and only of a solid map**, so what is painted behind says nothing and one that feels open is nothing to stand on
  (`tiles_seen_from_the_side_are_ground_of_their_kind_under_the_feet`); from above every map counts (`tiles_of_a_kind_are_ground_of_it_from_above_and_paths_painted_are_kept_to`).
- **`costs` of `navigates` says what each costs whoever walks**, a line a kind: `road: 0.5`, `mud: 4`, `lawn: never`. What is not said costs 1. A line that cannot be read is left out and said once in the log,
  and the others hold (`Costs`, `Misread`, `what_ground_costs_in_any_text_is_told_line_by_line_and_read_back_as_the_same`).
- **Only kinds somebody minds are laid**: a name is given its number (`Footings::kinds` knows names, the mesh numbers) when a walker first says what it costs, so a world full of named ground nobody minds has the
  tiles it had (`kinds_nobody_minds_are_not_laid_and_leave_the_mesh_as_it_was`), and one with no `costs` at all looks nothing up.
- **What lies underfoot is signed with a tile** (`Beneath::sign`), so a `footing` moved, renamed or taken away, a tile painted and a cover brushed on lay anew what they touch as a solid does
  (`a_kind_moved_renamed_or_taken_away_changes_the_ways_over_it`): a volume by its shape, a map and a terrain by counters of patches of sixteen cells (`Patches`), so a stroke reaches no further than its
  patch. What a tile asks of a terrain is copied on its thread (`Felt`).
- **One who minds kinds looks for a way again** when what it says of them changes, and, half a second after the last way at the earliest, when kinds were laid since anywhere in its mesh, for a cheap road may have
  come where its way never went, or when it stands on ground it never walks, as one shoved there does (`Mesh::is_never_walked`,
  `one_shoved_onto_ground_it_never_walks_goes_off_it_and_on`). One whose only way is over what it never walks `falls_short`
  (`a_way_over_what_is_never_walked_is_not_taken_and_the_walker_says_it_falls_short`).
- **A way runs along the very border of a kind**, as round a corner, with half the walker over it, since nothing is worn back between kinds. Feet are up to a cell or two over it, and the crowd, which knows walls alone,
  may shove one over while they step round one another. `never` is a rule of ways and no wall: what must keep one out is solid.
- **`costs` is a field as any other**: a save keeps it (`a_save_keeps_what_ground_costs_and_the_cart_keeps_to_its_road_once_loaded`), a script writes it, and it ends the same at every rate of frames and from
  a tape (`a_walk_over_kinds_ends_alike_at_every_rate_of_frames_and_from_its_tape`).
- **What it costs**: a tile takes as long as before, with kinds in it or without, and a way where none is minded 0.023 ms over a hundred metres of 675 polygons where it took 0.020. Over the same ground in
  stripes of three kinds, one of them at half and one at four times the cost, a way takes 0.8 ms, since nothing says which stripe is best and the search looks at far more (`what_a_tile_and_a_way_cost`, in release).

## Scripts

`VERBS` of `navigation/verbs.rs`: `go_to` sends a walker (and gives it `navigates` if it had none), `stop` sends it
nowhere, `arrived` says whether it is there, and `path` gives the points of a way from a walker or a place to a
place, or nothing where there is none; `ground_at` says what the ground at a place is called, or `()`
(`a_script_asks_what_ground_there_is_and_says_what_it_costs`); `can_reach` says whether a walker finds a way to a place by all it can do, and `crosses_by` by what it leaves the ground now
(`a_script_hears_that_its_walker_falls_short_and_asks_what_it_crosses_by`,
`a_script_sends_a_walker_along_the_path_it_asked_for_and_hears_it_arrive`).

## Seen

- **Tiles, links and ways are drawn over the picture** (`Grounds`, `navigation/shown.rs`) as an overlay that stands in the world (`Standing`), sliced (`Sliced`, shared with what scripts draw, `making.md`) by how far it
  is so what hides it leaves it faint: each kind of walker's ground in a colour, and kinds of ground in colours of their own (`KINDS`), ways white, ladders yellow, drops red, leaps pink, vaults
  green, doors blue. `--shows navigation` asks for it of `laurus` and of the editor, F3 comes to it after the aspects (`OnShow`), and the editor's Display menu has it.
  It lies over any aspect and changes nothing of what is played.
- **A world that stands still is surveyed for it** (`a_still_world_is_surveyed`): bodies take their places, what is strewn is looked over and tiles are laid around the
  walkers and the eye, for a plain walker where none navigates and with every kind of ground there is, minded or not, and what that added to the world (`AsFound`) is taken away again and nothing else, so the scene edited is the one saved
  (`where_one_walks_is_shown_over_a_scene_that_plays_and_one_that_is_edited_and_changes_neither`).
- A capture with it plays two and a half seconds at the least, or the heaviest tiles would not be laid yet.

In a flat scene the ground is drawn as a band where one stands, since it is seen edge on.

## Samples

`scenes/climbs.toml` is the sample of links: a messenger goes through a wood, up a ladder, over a gap, off an edge and over a wall, three porters share the
ladder both ways, and one who does not climb takes the ramp
(`the_sample_walkers_go_through_the_wood_up_the_ladder_and_over_the_gap_and_the_wall`).
`scenes/crowd.toml` is that of crowds: two crowds crossing through the gaps of a wall, and one who goes down a stair and
over and back up again, each sent back where it came from as it arrives, all of one prefab, `scenes/crowd/someone.toml`
(`the_sample_crowd_crosses_through_its_wall_and_climbs_its_stair`).
`scenes/yard.toml` is that of a plane: its porters go round by a ladder, down through a walkway and up an edge, past one another
(`the_porters_of_the_yard_make_their_rounds_by_the_ladder_and_down_through_the_walkway_past_one_another`).
`scenes/lands.toml` is that of kinds of ground: a carter for whom the road costs a third goes along its bend, and a herder who never walks it goes beside it
(`the_carter_of_the_lands_keeps_to_the_road_and_the_herder_off_it`).
