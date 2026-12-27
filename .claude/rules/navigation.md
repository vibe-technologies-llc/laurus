---
paths:
  - "crates/laurus-navigation/**"
  - "crates/laurus-runtime/src/navigation.rs"
  - "crates/laurus-runtime/src/navigation/**"
  - "crates/laurus-physics/src/coming.rs"
  - "crates/laurus-physics/src/decks.rs"
  - "crates/laurus-physics/src/lying.rs"
  - "crates/laurus-physics/src/still.rs"
  - "scenes/**"
---

# Navigation

Sent walkers find their way: a mesh in tiles around those who need it, links where one leaves the ground, searched ways and
ORCA crowds, all driving the walk's one wish (*The walk* in `physics.md`). `laurus-navigation` reaches no workspace crate
(triangles in, points and velocities out); `laurus-runtime` feeds it and drives (`navigation/`).

## Taken and written

- **Tiles are laid by `rerecast`** (pure Rust Recast). Recast's C++ and off-mesh links were refused: links cannot cross a tile.
- **After polygons it is ours, in doubles.** landmass was refused (single floats; worlds are far from origin and replayed to the
  bit), oxidized-navigation too (lives in Bevy).

## Tiles

- **A tile is `METRES_OF_A_TILE`, named `TileAt`**, cells about half a radius (`Stride::cells`). Same `Stride` and `passes`
  share a mesh; those who may leave the ground (`Able::leaves_the_ground`) share tiles that read `LEAPT_ACROSS_AT_MOST` further.
- **A tile is laid in its own frame**, origin taken in doubles first.
- **Filled shapes are sliced** with unwalkable planes (`Shape`), as Recast sees surfaces only.
- **Heights are tenths of a step** (`Stride::rise`) and a step counts a cell short, so no ledge rounds into one.
- **Tiles read a border past their edge** (`Stride::reach_past_a_tile`) and join where sides overlap within a step. Empty tiles
  are not laid. Terrain holes are edges (*Holes* in `terrain.md`).
- `Mesh::lay` and `Mesh::lift` add and remove a tile; `Mesh::laid_as` counts laying.

## Kinds of ground

- **A polygon is all one kind** (`Footing`, `Footing::PLAIN` none). `Tile::built_over` asks each walked cell after wearing by
  the radius; both sides of an edge ask at the same places; small patches are kept.
- **Costs are the walker's, never the mesh's** (`Able::tolls`, `Toll::Times` 0.01 to 1000 or `Toll::Never`), so tiles are
  shared.
- **The guess never overstates** (`Tolls::least_of`, at most 1), so a far cheap road is found.
- **Ways bend between kinds as light does** (`Gate::touched_between`, `pulled_over_kinds`), pulled within searched polygons.
- **`Never` ground is no ground** (but within two cells of a border); one shoved onto it leaves by the shortest.

## Links

- **A `Link` leads one way** over what the mesh does not lay (`By`, `over`, `costs`; `goes_back` is two). Ends (`Sought`,
  `End`) are tied to polygons again when tiles change, so links cross tiles.
- **Ladders come from `Shape::is_climbed`** (`ladder_of`), up only if it stands above its top by over a step.
- **Ledges are found with the tile** (`past_the_ledges_of`): drop, leap or vault per metre of wall, at walker width, a whole
  foot landing, never through rails or under low roofs; `DROPPED_AT_MOST` is also the most `drops` may say;
  `MOST_IN_A_TILE`.
- **What one can do is asked by the search** (`Able`), a leap only if the arc carries (`Able::pace_of_a_leap`).
- **`crossing` authors the rest** (`to`, `by`, `goes_back`, `shut`, `serves`, `costs`, `within`).
- **A door is a wall in the mesh** across its crossing, since a swinging leaf is a body.

### Passages

`navigation/passage.rs`; a `crossing` by `passage` (a portal, a hatch, a door into a room far off).

- **Whoever comes to the near end as to a `walk` one is set down at the far end at once**, on the ground found there, facing from
  `from` to `to` (kept where that is straight up), its speed gone, drawn from there (`Between`) and not swept between. What
  sweeps nothing already for one set down elsewhere (cloth, swings, soft bodies) does so here.
- **It waits while anyone stands there** (`Standers`, led or not), in the queue of the link, which serves both directions so
  that two going opposite ways take turns, and gives up as at a door.
- **It costs 1 m and `costs`, however long** (`METRES_A_PASSAGE_COSTS`), so the straight distance is no lower bound: while a passage
  the walker can take is in the mesh the search guesses the lesser of it and the way to a near end, the metre and the least from
  a far end to the goal.
- **Tiles are laid about its far end while its near end is within reach of who `navigates`** (`lays_about_passages`), and on from
  there, however far off; a goal beyond the reach of the far end is walked toward as any unlaid one. While neither end is near a
  walker, it is not there, and a walker heads for the goal as if there were none.
- Way points jump from one end to the other; who looks ahead along a way stops at the near end.

### Lifts

- **A `crossing` by `lift` rides the first led body below it in the tree**, so no id is named and a prefab of one works. None: a warning,
  and nobody is led. The game moves the lift; the engine never calls or moves it. In a flat scene the crossing counts as shut.
- **Its shaft is a loose wall in the mesh** from under the lower floor to over the upper one (`Shafts`, `lifts.rs`), so nobody walks where it
  comes down, and it is relaid only once the lift has rested elsewhere for half a second. The ends lie beside it, 2 m off at the most.
- **`Physics::deck_of` finds the floor one stands on** (`decks.rs`): the lowest top with 1.4 m of room over the middle of the footprint, so a
  cabin's roof is none.
- **It is in where it stands level (20 cm, or a step if less) and slower than 0.1 m/s**; only then is it stepped on or off. Where it leaves before one
  is aboard, one goes back to wait; not aboard in 6 s and its way, it is avoided as any link that failed.
- **As many ride as have places** (`Lift::place_for`, by their own widths, the farthest from the way in first), nobody boards while another
  gets off there, and whoever is nearest the way out goes first. Who waits stands clear of the shaft (`waits_clear_of`), up and down in
  queues of their own (`Line`).
- **`asks_to_pass` is told each second to the crossing and to the lift**: by the first who waits while it is not level with them, by the first
  aboard while it stands where they do not get off. `told` is heard by the frame, so a lift called so differs by a step between frame rates; one
  moved in `each_step` alone does not.
- **Given up after 30 s without its coming**, counted anew each time it is in; after 60 s aboard one gets off at either end, and
  `falls_short` is said while it is in at neither.
- **Its cost is a guess** (`By::Lift`): ten seconds of waiting and a metre a second of riding, as metres walked; `costs` adds what a slow one needs.
- **Aboard with a goal and led by nothing one takes the better end** (`aboard_a_lift`): after a load, and when sent elsewhere on the way.

## In a flat scene

`Seen` says depth, side or above (`2d.md`); only feeding (`tiles.rs`) and driving (`agents.rs`) know (`Seen::laid`,
`Seen::told`).

- **From the side a tile is worked out, not rastered** (`Profile`): solids cut by the plane (`cut_by_the_plane`), columns a
  quarter radius wide; only solids take room, so one walks under low platforms.
- **Tilemaps give filled cells** (`filled_with`, `TilesStood`, `Physics::still_between`) and are signed by painted patches
  (`Physics::still_as_it_was`), so only nearby tiles are relaid. Of any grid, by the cells' own outline and kind.
- Runs are polygons a fifth of a metre deep, joined one way where a platform meets a slope; only the plane's row is laid.
- **Links come from runs** (`runs.rs`), plus through platforms and up edges (`LEAPT_UP_AT_MOST`). A front ladder leads to every
  floor (`Link::in_front_at`).
- **From the side one lets the other by** (`made_room`, `navigation/passing.rs`), no crowd: left waits for right; held three
  seconds goes first, and who goes first follows nobody, or two could wait forever; faster keeps behind slower; unled ones
  are let by and passed, but stop who is sent to them. Who stands back is `lets_by` (`physics.md`), so nobody is pushed off.
  Who stands on another's goal steps along and returns.
- **A queue on a short walkway never backs off its edge** (`kept_off_an_edge`).
- **Down a front ladder one goes level with the floor** before stepping off (`climbs_in_front`), since the walk steps off at
  most 3 cm above.
- **From above the picture is the ground**: solids are walls (`stood_upright`), no climbing or dropping, crowd as 3D.
- A flat walker is not turned (`heads` mirrors).

## Ways

- **`Mesh::way` searches polygons entering each side where the way over is shortest** (`touched_between`), then a funnel; a
  polygon twice keeps the lower total, not the lesser gone.
- **`Mesh::way_of` and `Mesh::way_toward` take `Able` and links**, the funnel taut between them (`Way::crossed`).
- Ends snap within 2 m and a walker's height; `way_toward` goes as far as it can (`reaches`, `MOST_SEARCHED`), so unlaid goals
  are walked toward.

## Crowds

- **`Crowd::steered` is ORCA** in doubles; non-yielders (persons, unled walkers) are gone around whole.
- **Keep a little right** (`KEEPS_TO_THE_RIGHT_BY`), or head-on pairs stand forever. Neighbours in arrival order, so it is
  deterministic.

### Where two cannot pass

`navigation/yielding.rs` over `room.rs` of the mesh, in depth and from above; from the side `made_room` does it.

- **A strait is a stretch of one's way narrower than two need** (`Mesh::room_across`, felt each half metre as one comes to it and kept
  with the way): walls, drops, ground that costs more than what is walked and ground never walked are its borders. Wide places
  shorter than two need are none, so a corner or a crossing does not cut it.
- **Whoever comes to one holds it** (`Turn`), and who would come against a holder does not go in: it waits off the holder's way
  (`Mesh::way_aside`). Any number hold it one way, so a file goes as one lot; after 8 s of someone's waiting nobody new goes in before them.
- **Inside, one lot goes back**: the one with less far to go (half a metre counts as nothing), then the one that was yielding, then by scene
  id, never by the order of the world. All of a lot go, each to a place of its own; a lot that cannot leaves it to the other. The wait
  begins outside, so a file is not turned round for who can wait.
- **A place to let by** is the nearest reached without passing who comes, a body off their way and off who waits, or abreast where the
  ground is wide enough for both.
- **Nothing waits for ever**: 6 s with nobody moving (60 s in all), or as long stood still before someone in the way, and it looks for a
  way that keeps off that place for 20 s (`Able::keeps_off`, as if 100 m longer), and if it is refused again goes on regardless for 8 s.
- **Among those who take turns nobody is steered off the ground**, since ORCA knows no edges; who is held by one looks for a way anew.
- No save keeps a turn: it is settled again by the same rule.
- It costs a hundred who cross on open ground a twentieth of leading them, ten sample walkers 10 us a step in a build for tests
  (`what_taking_turns_costs_the_sample_crowd_and_who_meet_at_planks`).
- **Not done**: a wait is not foreseen through a link; one who arrived in a strait bars it as a person does.

### What moves

- **What moves is stepped around** (`Physics::what_comes`, `coming.rs`; `comers.rs`): loose bodies not under
  `LIGHTEST_GONE_AROUND` until they lie in the mesh, and led ones until a second after they last stirred. A led thing that stays
  longer is not heeded and is walked against.
- **A thing is a few discs along its length** (`Comes`, `MOST_ROUNDS_ALONG_A_THING`), each at the speed of its own place, so a car
  bars no street and a turning boom is quick at its tip. What was set down elsewhere in a step has no speed.
- **Heeded are the nearest** (`MOST_ROUNDS_HEEDED_BY_ALL`, `MOST_ROUNDS_HEEDED_BY_ONE`), counted from where they come in 2 s, so a
  car is heeded from further than a cart. Not what bears the walker or is above it in the tree, is over its head, under its feet
  (a step for what is led) or passed by its layers (`Meets`).
- **All discs of a thing are passed on one side** (`Oncoming`), and it is never walked ahead of: ORCA's blunt end was tried and had one
  back off from a barrel for ever. It counts only once it would be met within 2 s, by how one goes or wants to go.
- **Who cannot get away in time does nothing rash**: it goes aside at its own pace, never faster, never leaping, never off the ground
  (`kept_on_the_ground`), and is then met as anything solid is.
- One who arrived steps aside of it and back (`Ground::is_come_over_by`). On a link nobody steps aside. From the side nothing of
  this holds.
- Twenty carts among a hundred who walk cost 0.18 ms a step over the 0.6 of leading them
  (`what_a_hundred_among_twenty_things_that_move_cost`).

## In the world

- **`navigates` leads a `walker`** (`to`, `speed`, `radius`, `within`, `arrived`); a save keeps the goal, not the way.
- **Tiles are laid only around who `navigates`** (`REACH_OF_AN_AGENT`, sixteen a step), lifted a quarter beyond;
  `navigates = {}` gives `path` a mesh.
- **A tile is made on threads and laid a fixed number of steps later** (`tiles_are_laid`, `STEPS_TO_GATHER_A_TILE`,
  `STEPS_TO_LAY_A_TILE`, `TRIANGLES_LAID_IN_A_STEP`, `Promised`), never by the clock, so all machines agree.
- **Made of what stands still** (`Physics::still_between`, `Physics::groves_between` for trunks, `Stood::felt`, `Grove::felt`),
  signed (`Physics::still_as_it_was`) a few tiles a step and rebuilt on change, regions too.
- **What lies loose is gone around** (`Physics::lying_between`, `lying.rs`): loose bodies still for half a second (or at rest
  when first seen), relaid as they creep, taken out as they go (`Physics::lying_as_it_did`, asked only while someone
  searches: `Physics::notes_what_lies`). Not things under `LIGHTEST_GONE_AROUND` (shoved), limp limbs or what is led. **Nothing
  loose is stood on or vaulted** (`Shape::is_loose`); from the side it is left out and shoved.
- **So is what a joint holds**, by the same rest and creep: a door that stands open narrows its corridor, one that swings to and fro
  is in no tile until it rests. A heavy door shut without a `crossing` is a wall. **A leaf that would bar the way of a `door`
  crossing is left out** (`Placed::is_barred_by`: within a radius and a half of its line), shut or ajar, since that has its wall and
  its link; open beside it the leaf is laid.
- **Never cooked**: a tile takes about 5 ms (to 0.5 s for the heaviest leaving the ground) off the step, so no stored form to
  migrate. A way costs under 0.5 ms.
- **What one may do is on `navigates`** (`climbs` by default, `drops`, `leaps`, `runs`, none unless said).
- **`agents_go` drives in `Fixed::Decide`**: ways are found off thread, sixteen a step, on send, relay, short fall or stall;
  velocity goes to `Walking::wanted`.
- **On a link it is led by the wish alone** (`Led`, `leading.rs`), so collisions, saves, tapes and network hold and rates agree;
  in the crowd it does not give way. A failed link is avoided 20 s (a ladder first come down).
- **At rest (`scene.md`) a walker is out of the crowd and off its link** and looks for a way anew on waking; a solid, link or footing at
  rest is as one taken away. A thing only hidden stays in all of it.
- **No link is saved**: a loaded walker on a ladder takes the shorter end (`off_a_ladder`).
- **Links are queued** (`Queues`), ladders followed a third apart, never against comers; a first that does not come in 6 s goes
  last (not for a lift, which nobody can come to while it is away).
- **A rope is a link of its own sort**, told in *Ropes that are climbed*.
- **A door is asked**: `asks_to_pass` each second, passed when clear (`Physics::room_past`), given up at 10 s. A lift: *Lifts*.
- **`falls_short`** is set when unreachable or short for 3 s, retried each second. Arriving stops and tells `arrived`. Minds
  send through `navigates` (`minds.md`).

### Ropes that are climbed

`ropes.rs` of the mesh, `resting.rs` and `roping.rs`; what a rope and who hangs from it do is in `ropes.md` and `physics.md`.

- **A link leads from the ground about a rope's free end to each ledge higher up within a leap of it, and back** (`By::Rope`,
  `LinkId::Hung`): one a ledge and a side of it, at most `MOST_LEDGES_OF_A_ROPE`. It costs 3 m a metre climbed and 4 more, dearer than
  a ladder; `rope` in `costs` of `navigates` multiplies that or says `never`.
- **It is made of the rope's rest** (`Hanging`: where it hangs from, how long), known once that has stayed within 5 cm for half a second
  (`RestingRopes`, four ropes looked at a step), so a swing changes nothing, and it goes when the rope is cut, moved or borne off.
  Worked out anew with the tiles about it.
- **What is solid and still must leave room** for a body beside the rope and from it to the ledge (`Room`, by `Physics::room_past`), else
  no link; with none on the ledge's side of the rope it leads up alone.
- **Who takes one climbs and leaps** (`climbs`, `leaps` of `navigates`, which is 0 unless said), leaps as far as the ledge at a run and
  as high as the free end, and is not told by the game to let ropes be (`Walking::is_letting_ropes_be`).
- **`Roping` goes it**: under the rope on the side away from the ledge, so that the body is not caught below it; taken, leapt at where
  it ends too high or hangs off a ledge; climbed until the feet are over the ledge; left by a leap, swung first where a leap at a
  walk would fall short (`pace_in_the_air` reckons as the walk does); landed. The whole of it is wishes, as for any link.
- **It is waited for** until it comes near where it rests, half a second long where it is leapt at, and nobody has it, given up at 10 s.
  One goes at a time whatever ledge they mean (`Line::of`).
- **What goes wrong**: too long on it and one turns back to where they came from, then lets go; off it anywhere but on the
  ledge is a failed link. One loaded on a rope takes the better end (`off_a_rope`), and lets go after 3 s where no link is.
- **Everyone else led goes past ropes** (`goes_past_ropes`), or a way past one would end on it. It is not the game's `lets_ropes_be`, which
  forbids the link.
- **Not done**: seen from the side; from ledge to ledge of one height; a rope the wind holds off its rest is given up.

## What ground is called and what it costs whom

- **A kind is a name the game gives**: by a `footing`, a terrain cover's `kind` (`terrain.md`), or a tile kind (`2d.md`).
- **One rule says which holds** (`Footings::kind_at`): `footing` (highest `over`, then last id), else the highest tile, else
  the thickest cover within half a metre of the ground; a kindless cover is none. From the side only solid tiles under the feet
  count; from above all maps.
- **An outline is `points` in the plane of its place** (`laid_in_its_place`, right and ahead, or up in a flat scene), read and
  written by `corners_of` and `corners_written`; the editor drags its corners (*handles* in `editor.md`).
- **`costs` of `navigates`** is a line a kind (`road: 0.5`, `lawn: never`), unsaid 1; bad lines are logged and left out
  (`Costs`, `Misread`).
- **Only minded kinds are laid** (`Footings::kinds`), so unminded ground changes nothing.
- **What lies underfoot is signed with tiles** (`Beneath::sign`, `Patches`, `Felt`), so moves and painting relay only what they
  touch.
- **Who minds looks again** on changed costs, new kinds in its mesh or standing on never-ground (`Mesh::is_never_walked`).
- **A way keeps a walker's radius in from dearer ground** (`keeping.rs`, `Mesh::drawn_in`): once the search has chosen its
  polygons, and only for one with tolls, each end of a portal that touches ground costing more than what is walked there is drawn
  in until it is the radius off that border, at most two radii along the portal and never past its middle. So a narrow path is
  walked down its middle, ground crossed on purpose is crossed as before, and kinds that cost alike are no border. Walls are
  not added to, and the search is untouched. From the side nothing is drawn in.
- **A crowd does not steer one onto what it never walks** (`kept_off_what_is_never_walked`): the step slides along the border,
  and one already on it goes freely. `never` is still no wall to who is
  led by nobody; what must keep out is solid.
- `costs` is saved and scriptable. Stripes of kinds make a way 0.8 ms against 0.02 (`what_a_tile_and_a_way_cost`).

## Scripts

`VERBS` of `navigation/verbs.rs`: `go_to`, `stop`, `arrived`, `path`, `ground_at`, `can_reach`, `crosses_by`.

## Seen

- **Tiles, links and ways are drawn over the picture** (`Grounds`, `navigation/shown.rs`) as a `Standing` overlay, `Sliced` (as
  `making.md`), kinds in `KINDS` colours: `--shows navigation`, F3 (`OnShow`), editor Display. It changes nothing played.
- **A still world is surveyed for it** and what that added is taken away again (`AsFound`), so the edited scene is the one
  saved.
- A capture with it plays at least 2.5 s. Flat ground shows as a band.

## Samples

`scenes/climbs.toml` (links), `scenes/crowd.toml` (crowds), `scenes/yard.toml` (flat), `scenes/court.toml` (round isometric walls), `scenes/lands.toml` (kinds), each held
by a test such as `the_sample_crowd_crosses_through_its_wall_and_climbs_its_stair`.
