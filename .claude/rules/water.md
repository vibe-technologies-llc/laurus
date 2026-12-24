---
paths:
  - "crates/laurus-core/src/sea.rs"
  - "crates/laurus-core/src/sea/**"
  - "crates/laurus-core/src/river.rs"
  - "crates/laurus-physics/src/basins.rs"
  - "crates/laurus-physics/src/basins/**"
  - "crates/laurus-physics/tests/basins.rs"
  - "crates/laurus-physics/src/swells.rs"
  - "crates/laurus-physics/src/fluids.rs"
  - "crates/laurus-physics/src/stirs.rs"
  - "crates/laurus-physics/src/wakes.rs"
  - "crates/laurus-physics/src/shores.rs"
  - "crates/laurus-physics/src/rivers.rs"
  - "crates/laurus-render/src/swell.rs"
  - "crates/laurus-render/src/rings.rs"
  - "crates/laurus-render/tests/water.rs"
  - "crates/laurus-render/shaders/bent.slang"
  - "crates/laurus-render/shaders/rippled.slang"
  - "crates/laurus-render/shaders/rolled.slang"
  - "crates/laurus-render/shaders/ringed.slang"
  - "crates/laurus-render/shaders/shared/foam.slang"
  - "crates/laurus-render/shaders/shared/rings.slang"
  - "crates/laurus-render/shaders/shared/stirred.slang"
  - "crates/laurus-render/shaders/shared/surf.slang"
  - "crates/laurus-render/shaders/shared/running.slang"
  - "crates/laurus-render/shaders/shared/ruffled.slang"
  - "crates/laurus-render/shaders/shared/transform.slang"
  - "crates/laurus-render/shaders/shared/swelling.slang"
  - "crates/laurus-render/shaders/shared/world.slang"
  - "crates/laurus-render/shaders/shared/scattering.slang"
  - "crates/laurus-render/shaders/lit.slang"
  - "crates/laurus-render/shaders/blended.slang"
  - "crates/laurus-runtime/src/depths.rs"
  - "crates/laurus-runtime/src/depths/**"
  - "crates/laurus-runtime/src/water.rs"
  - "crates/laurus-runtime/src/water/**"
  - "crates/laurus-runtime/src/rivers.rs"
  - "crates/laurus-runtime/src/flooding.rs"
  - "crates/laurus-runtime/src/flooding/**"
  - "crates/laurus-runtime/src/net/tides.rs"
  - "crates/laurus-runtime/tests/water.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "scenes/cove.toml"
  - "scenes/lock.toml"
---

# Water

- **A `water` part is a level sheet** `wide` by `long` metres, standing where its entity does; its shore is wherever the
  ground comes through it. `colour` is what is left of white light after `clear` metres of it, `murky` the share it
  throws back before it is let in, `ripples` how high the wind's waves stand. `Waters` makes the sheet and makes it
  anew when the part or its scale changes. What floats is a `fluid` beside a `solid` (`physics.md`), on the sheet's own
  entity or below it, which is how the two know of one another.
- **Water is a filled solid with no floor** (`Inside::Filled`, `render.md`) whose material has `waves`. Light that goes
  in is not tinted by the surface, only by how far it goes.
- **Water within other water is one water** (`struckWithin`, `WatersCrossed`): a path knows whose face it went in through (`Ray::water`), and until it
  leaves by that one it goes straight on through the face of any other, coming in or going out, as if it were not there. Only when it leaves another's with none
  above it (`looksUp`, one short ray, asked nowhere else) is it out of the water, as where what it went in through has ended. A shadow ray counts the
  water that dims it most and not the sum. So a river runs in under the sea, one river into another, and what is seen is the highest face alone, which is what
  lifts too, in light traced and by the sun alike (`water_within_other_water_is_not_seen_and_dims_nothing`). **Where one water at most lies, the programs know of no
  second** (`KNOWS_ONE_WATER_AT_MOST`, `Watered`, as `KNOWS_NO_WEATHER` does in `weather.md`): `lit`, `reused` and `bounced` are made without a word of it, since a branch
  no ray takes still cost a twentieth of `lit`. Where two do, it is 0.4 ms of `lit` and 0.2 of `bounced` at 2560×1440 with the whole mouth of `scenes/cove.toml` before the eye.

## Waves

- **One sum says how high the water stands, to who sees it and to what floats** (`sea.rs`, in `laurus-core`, which the
  physics and the renderer both reach): `SeaNow::lifted` works it out on the processor, `heightOfTheWaves` in a shader
  from the very trains, and `the_water_that_is_drawn_stands_as_high_as_the_water_that_is_felt` holds the two within 15 mm
  and a fiftieth of the highest wave, over ten metres about the eye. Further off the lattice is wider and shows less.
- **Only waves longer than a metre lift the sheet** (`LIFTS_FROM`, wholly from two): shorter ones are leanings alone, or a
  lattice would need centimetres between its lines. Every wave leans it, so the light falls on all of them alike.
- **The sea is a sum of fixed trains of waves**: their lengths, evenly spread by ratio from 64 m to 3 cm,
  and the ways they go never change; the wind only weighs them, towards where it blows and up to the length it can
  raise. So a wind that turns or rises changes the water smoothly, and how far each has come is worked out in double
  precision from the time that passed, never added up. How steep they are together is what Cox and Munk measured over
  the sea.
- **`MOST_WAVES` is many because few show as a lattice**, plainest in the sun's path on the water: 48 did, 128 do not, for
  a third of a millisecond. Long ones carry the shorter along (`CARRIES_THE_SHORTER_BY`), which breaks up the rest.
- **The wind comes in patches** (`ruffledAt`): over tens of metres it raises the short waves more or leaves them nearly smooth, which is what shows a gust from
  afar and breaks up a lake that is alike everywhere. The patches go with what the wind has blown, as the clouds do, plain in a light wind and
  fainter in a strong one (`gusting`). Only waves under a metre heed them, which lean the water and never lift it, so nothing felt changes
  (`patches_of_wind_go_over_the_water_with_it_and_change_how_it_leans_and_not_how_high_it_stands`). They cost under a tenth of a millisecond.
- **Rain rings it** where the sky is open (`weather.md`).
- **What a pixel cannot resolve becomes roughness**: each train fades by the phase it goes through across the pixel or
  the ray's width, and the leaning it loses is added to the surface's roughness (`roughenedBy`). So far water is dull
  and bright towards the sun rather than noise.
- **A wave that would mirror what is below the water is tipped up** (`mirroringWhatIsAbove`), or a sixth of the light was
  lost near the eye (`waves_in_a_room_that_glows_evenly_cannot_be_told_from_the_room`).

## The sheet that heaves

- **A sheet the wind lifts is a lattice of lines about the eye** (`Swell`, `lines_about`): a quarter of a metre apart
  within ten, twice as far with each doubling, none where no wave shows, some 390 to a side however large the water is.
  Lines lie at whole multiples of their distance in the sheet's own metres, so as the eye goes by one comes or goes and
  none slides, and no wave swims. A wave with fewer than four lines to it fades from the height and stays in the leaning.
- **It is bent as a body is** (`bent.slang`, `render.md`): corners written to its two rooms by turns, its bottom refitted.
  Both the wave now and the one of the frame before are worked out on this frame's lattice, so the motion told to the
  denoiser and the upscalers is that of the water up and down
  (`a_wave_tells_how_far_it_went_since_the_frame_before`). A tenth of a millisecond for all of it.
- **A calm sheet is two triangles**: with no wind, no `ripples`, or a sheet that does not lie level, nothing is bent and
  it is drawn as if there were no waves at all.
- **Heaving does not disturb the shadow maps** (`heaved_anew`): water casts no shadow a map would show.

## Shores

- **A sheet a wind lifts is sounded** (`Soundings`, `shore.rs`): on a grid over it, half a metre a place or a five hundredth of its longer
  side, how deep the water is, how long a wave takes from there to the land at the speed its depth allows (`goes_as_fast_as`, marched
  outward from the land), which way that is, and how near the nearest thing is that stands in it.
- **A sheet over three kilometres is sounded in tiles** (`Coast`): half a kilometre each, two metres a place, with a margin of a quarter of a kilometre about it, and only where
  something that stands still comes up through the water within that margin (`tiles_told_of`), so an ocean costs what its coast does. What lies in a tile is
  worked out from what is within its margin alone, so none waits for another; for that the sea is eased into the open one from 128 m off the land to 230,
  and two tiles meet within a centimetre (`a_coast_in_tiles_has_no_seams_and_the_waves_of_one_sounded_whole`). Where there is no tile it is open; well inland a tile is four places
  of land, for an open crest would come up through a plain (`no_wave_stands_inland_however_low_the_land_lies`). The first are waited for, later ones come a second after what stands
  there. A smaller sheet is sounded whole as ever.
- **What stands still and solid makes the shore** (`Physics::still_between`): terrains, quays, rocks, posts; what moves
  does not. A place is dry where the first face over the water looks up or the first below it looks down, so a bridge is no shore and
  a block is (`a_bridge_over_the_water_is_no_shore_and_what_stands_through_its_face_is`). A terrain has a shore only where it is
  solid.
- **Only land draws waves to itself**, `SQUARE_METRES_OF_LAND` of it at least; a post has foam about it and lets the waves by. No wave breaks in a pool the
  wind has no way over.
- **A train of waves that feels the ground gives its height to rollers** (`open_at`, `Surf`): six more of fixed periods, whose crests lie where
  the time to the land is the same. So they turn to the beach, draw together and slow down as they near it with nothing simulated, heap up, and
  stand no higher than the depth lets them (`HIGHEST_FOR_ITS_DEPTH`). What would be higher breaks: its crest topples forward and foams, and
  the last of it runs up the sand and back.
- **It is the same sum on both sides**, `Surf` on the processor and `surgedAt` in the shaders, from the one map (`the_surf_that_is_drawn_stands_as_high_as_the_surf_that_is_felt`, `the_surf_of_a_sheet_sounded_in_tiles_is_drawn_as_it_is_felt_over_their_edges`:
  within 5 mm and a hundredth of the highest wave on the whole, 2 cm and a twelfth at worst, on the steepest faces, where a lattice cuts the corner). It has no memory, so a save, a tape and
  whoever joined need nothing more told than the clock.
- **The map is laid on a thread and taken up a fixed number of steps later** (`Shores`, `AllSounded`), as a tile to walk on is (`navigation.md`), so a tape finds it at the
  same step; the first is waited for. What stands there is looked at twice a second. 74 ms for a sheet of 256 m.
- **A world that takes no step has its shore too** (`shores_are_sounded_at_rest`): what stands still is asked of `Groundwork`, which lays the solids of a scene that is
  only looked at, so the editor and a still picture show the surf a game does and no crest of the open sea stands in the sand as a pool
  (`a_shore_is_sounded_in_a_world_that_takes_no_step_as_it_is_in_one_that_plays`). It is laid afresh by the first step there is, and a tape sees nothing of it.
- **It costs no more than the open sea**: drawing `scenes/cove.toml` at 2560×1440 takes no longer than with no shore, since most waves are gone where rollers
  are.

## Rivers

- **A `river` part runs through the `point`s right below its entity**, by their `rank`, as a dolly does (`cutscenes.md`): `wide` from bank to
  bank, `deep` for what floats in it, `speed` for what it carries. A river lays water and digs nothing: its bed
  is the terrain's own, or a `road` on the same entity whose `sinks` is a little more than the river is `deep` digs it along the same points
  (`terrain.md`), and the river is made a little too wide, so that the ground hides its edges.
- **`Course` is the one shape of it** (`river.rs`): a station every metre and a half along the `Rail` through its points, level from side to side but in a sharp bend, and
  never higher than the station before, whatever its points say (`a_river_never_runs_up_whatever_its_points_say`). The ribbon that is drawn is
  its stations joined (`ribbons_down`), and what floats is told the height between two of them, 3 cm apart at most
  (`a_river_is_drawn_as_high_as_what_floats_in_it_feels_it`).
- **A bend sharper than half the width does not fold** (`Bank`): the inner bank ends where another station is as near, so each place in the river belongs to
  one of them, and there it lies between the heights of all that are as near, which tilts the face a little across the bend and nowhere else
  (`a_bend_sharper_than_half_the_width_does_not_fold_and_has_one_height_at_each_place`). Six centimetres at most lie between what is drawn and felt in one.
- **Rivers meet and part by their ends** (`courses`): a river whose first or last points lie in another's water, within the deeper of the two and at least a metre
  of its face, is brought to just under that face as far as it lies in it, and what comes before an end like that is backed up, so it neither drops into the other nor
  runs up out of it (`a_river_that_runs_into_another_ends_just_under_its_face_and_never_runs_up`, `a_river_that_parts_from_another_leaves_it_at_its_height`).
  So a confluence is one river ended in another and a fork one begun in another, with nothing to say so in a scene, and one that goes over another by more on a
  bridge of rock is left as it is. Rivers of regions shown from afar count too, or a face would shift as its neighbour came near.
- **What floats in it is pushed as in any `fluid`** (`Flow::down`), with no solid: carried along the course and down with it, slower towards the banks, and
  urged down by the tilt of the water itself. A walker is carried too, and swims where it is deep.
- **Where a river and other water lie over one another only the higher lifts** (`is_outdone`), or what drifts out at the mouth would be held up twice
  (`where_a_river_meets_a_lake_only_the_higher_of_them_lifts`). So a river ends a hand's breadth or more under the face of the lake it
  runs into, lower than its waves fall, and is drawn on under it until no trough can bare its end (`shown_of`). A river is given the `colour` and `clear` of
  what it runs into, or where the one becomes the other is seen. Of two rivers of one height the one laid first lifts
  (`two_rivers_of_one_height_hold_up_what_floats_in_both_but_once`). Air is much lighter than it and outdoes nothing.
- **Its face is leanings alone, no height** (`ranTo`, `running.slang`): ripples that run down with the water, and others that stand where they are, as long as a wave
  that goes upstream as fast as the water comes down. They are told where they are along the river and across it (the ribbon's texture coordinates, in metres),
  so they turn with its bends. Where it falls steeply it is white, by the foam the sea has, which it carries along.
- **It is white at what stands in it** (`Whitened`, `rapids.rs`): each reach of a hundred metres is sounded as a shore is, on a grid of a quarter of a metre laid along the river
  and across it, with what is there lowered by how high the river lies, so one that falls is sounded as a level one is. Water is white where it runs up against
  something, where it closes behind it and, less, where it rubs along a bank, the more the faster it runs and not at all under 0.4 m/s, and that is carried down with it for a second or so
  (`a_river_is_white_where_it_strikes_a_rock_and_behind_it_and_along_its_banks`, `the_foam_of_a_reach_goes_on_in_the_next`). The amount stands where it is and the lace of
  it runs on with the water. Only what is solid and still counts, as for a shore (`Rapids`, `AllSounded`): what is new in a river is met by foam a second later
  (`a_river_foams_at_what_stands_in_it_and_no_more_once_that_is_gone`), and it is known in a world that takes no step. A reach with nothing in its way has no map and
  reads none. It is seen and not felt.
- **It runs on the sea's clock and needs no wind.** All of it comes round after 4096 s (`SECONDS_OF_A_ROUND`), for which its speed is taken to a sixty-fourth
  of a metre a second, so no number grows with the time played (`a_river_runs_without_a_wind_and_comes_round_to_where_it_was`).
- **It is drawn in stretches of a hundred metres**, each about a middle of its own, so a long one is as finely placed as a short one and what is not seen is
  not drawn. 0.08 ms more in `surface` at 2560×1440 with the river of `scenes/cove.toml` before the eye.
- **What is in it rings it, and the rings go down with it** (`Stir::carried`, *Rings and wakes*). It has no surf and no height of waves, its rings lean its face
  and do not lift it, and nothing in it changes how it runs.

## Rooms that hold an amount

- **A `basin` is a box that holds so many cubic metres** (`basins.rs`), and `holds` is all there is to know of it: the level is worked out from
  it, so a script, the editor, a save and the network change or tell one number of the part. It is one part and not a `solid`, a `fluid` and a `water` beside one another, for
  their shapes would have to be changed by turns to say one height. What does not fit runs over and is gone.
- **How much lies under each height is measured from what stands still and solid in the box** (`Measure`, `Columns`): columns a tenth of a metre wide or wider, no more than 40 000,
  each free between the faces it goes through, and only what is joined to the middle of the box counts, so what is beyond a wall the box is drawn into, or walled in, holds none. So the box is
  drawn into the walls and the floor, a floor may be uneven and a pillar takes its room
  (`a_room_is_measured_by_what_stands_still_in_it_and_not_by_what_moves`). Ground that passes over the box is its roof, within it its floor. It is sounded as a shore is, the first waited for and later ones by the
  step (`AllSounded`). A box with nothing solid in it, and one that is carried by a body, is a plain box, level whichever way it is tilted.
- **It leaves out** the room that floating things take, air that cannot get out, the pressure in a room filled to its ceiling, and the push of water that goes on by itself: levels come to one height and
  never past it.
- **An `opening` is `wide` by `high` and faces the way its entity does, out of `from` and into `to`** (`Mouth`), between two of a basin, a `water`, whose height is taken without its waves, a `river` at the place nearest to
  it, and nothing. One that says neither end takes the basin it hangs from, or the one behind it, and another basin ahead of it, each within half a metre, so a doorway stands in the wall between two boxes; with none there its water is gone. The sea
  and what is outside give and take without end.
- **It is open by its share `open`, less what of its face the solids below `closed_by` cover** (`Outline`): a leaf that swings, slides or is drawn up opens as much as it bares, a wall in pieces where a
  piece is loose or gone (`a_sluice_opens_by_as_much_as_its_gate_is_drawn_up`, `a_wall_whose_piece_is_gone_lets_water_through_where_that_was`). Three centimetres of play count as shut, or no gate would
  close, and a leaf half a metre off its face shuts nothing.
- **What runs through is Torricelli's**, 0.61 of each strip of the opening by the head at every height of it, free, drowned or half drowned (`runs_between`). A tank runs dry through its floor
  within 3% of the time the law gives (`a_tank_runs_dry_through_its_floor_in_the_time_torricelli_gives`), a weir, a hole and a drowned door agree with theirs to the thousandth.
- **Nothing swings and nothing is lost.** Openings are taken by turns, in the order of their ids, each from what the one before left, and none takes more than what stands above its
  sill, than there is room for, or than brings the two levels to one. So any number of rooms in a ring is stable at the step there is, whatever is opened, and keeps its litres
  (`rooms_in_a_ring_keep_their_water_to_the_litre_over_an_hour_of_doors_that_open_and_shut`). Levels rest within a micrometre, and half a millimetre over a sill runs no
  more, or a room would run dry for ever; where the sill is the floor that film goes at once.
- **What floats, wades and swims in it does so by the fluids there are** (`Flow::in_a_room`, `physics.md`), beside a `river`, a sea and one another the highest alone lifts. It wakes what lies at its
  face only as the level crosses each half a millimetre, so bodies sleep on water that rests.
- **A stream pushes** (`Ran::velocity_at`): what is before an opening by the speed it leaves with, falling off as a jet widens, what is behind it by how much is drawn there, and where it falls to a
  lower face, there. What stands beside it feels none (`a_stream_carries_off_what_stands_in_an_opening_and_not_what_stands_aside`).
- **`keeps_out` makes a place dry below the sea**: no other water is in the box, and only its own lifts there (`a_cave_below_the_sea_that_keeps_it_out_is_dry_and_floats_nothing`).
- **A vessel that broke runs out by itself**: a basin on or below what `breaks` has five openings once that is broken, its sides and its floor, shut by the pieces that still hold, into the basin it stands
  in or away (`a_vessel_that_broke_runs_out_by_itself_into_the_room_it_stands_in`).
- **A `gauge` is a height to ask about**: it tells its scripts and those above it `rises` as any water comes over the place of its entity and `falls` two millimetres below it, once each, and
  `is_under` says which it was last, so a save repeats neither. A script asks for `water_level` of a basin, `water_over` a place or an entity and `water_through` an opening, and changes the
  amount and the doors by their parts (`flooding.rs`, `a_script_reads_the_water_and_hears_as_it_comes_over_a_gauge_and_goes`).
- **It goes by the step**, the same to the bit at every frame rate and on a tape (`a_lock_let_into_a_cellar_stands_the_same_to_the_bit_at_every_frame_rate`). In the first step it is seen in, a room holds still, for what stands in it is not
  found before the next, so a game that comes back from a save is one step behind and else the same (`a_flood_goes_on_from_a_save_as_it_went_on_without_one_and_no_gauge_tells_twice`).
- **Who joined runs no water** (`are_told_of`): the amounts come with the parts the host tells, the levels follow from them there, eased over a few steps, and the streams are worked out there for what they push
  (`who_joined_sees_the_levels_of_the_host_and_runs_no_water_of_their_own`).
- **It costs by the room that is loaded and by what floats awake**: 200 rooms, a door between each two, take 0.25 ms a step beyond the same rooms dry, 20 of them 0.02, running or at rest. What the
  water keeps moving costs some 2 µs a step for each thing, in rooms as in a plain sheet, where one that stirs on dry ground is under one: 400 crates 1.1 ms with the rooms they are in while levels change and 0.3 once they
  sleep (`what_a_step_with_many_rooms_costs`). It is worked out on one thread: what water does to the eight parts of a thing is about a third of that, too little to hand to others. A thing, and the rings it makes, are held against
  the waters over its own ground alone (`stands_over_the_ground_of`), and an opening asks only the rooms whose round reaches it (`Round`).

### Seen

- **The water of a room is a sheet as any other** (`Waters::follow_the_rooms`), as wide as its box and level, moved up and down with nothing made anew, eased between two steps and left out where it is dry.
  The walls it is drawn into hide its edge. With `ripples` at 0 no wind reaches it and it is two triangles until something stirs it, when it takes the rings, the wake and the foam of any water. An eye between
  its level and its bottom is under water, in the editor too (`a_room_shows_the_water_it_holds_and_an_eye_in_it_is_under_water_before_a_step_is_taken`); one in a dry room under the sea is not
  (`an_eye_in_a_cave_that_keeps_the_sea_out_is_in_the_air`), though the sheet of a sea that passes through the room itself is still seen, and what is seen through its opening is the sea with no face to it.
- **Water that comes through above the lower level falls as a sheet, or as a rope through a floor** (`Falling`, `Falls`): a shell along the path its speed and its weight give it, thinning as it falls,
  dressed as a river that `runs`, so it is white where it is steep. Its shape is laid anew only as a measure of it changes by some 12% and stretched to it meanwhile
  (`a_shape_is_laid_anew_only_as_the_water_changes_by_much`). Where it is gone outside it falls on what stands below, by a ray. It meets nothing on its way and splashes no drops; a game puts `particles` there.
- **Where it lands, or where it comes in drowned, it foams** (`Ran::foams`): a stir that churns and rocks nothing.
- **What it leaves out**: walls that dry after it are not wet, since what is wet is told to the shaders of a scene as a whole and not of a place (`weather.md`); nor does a sheet end where a room is not a box,
  so one of another shape is made of several with an `opening` as wide as they meet. In a flat scene seen from above nothing falls and so no water runs, and none of it was made for one seen from the side.
- `scenes/lock.toml` shows all of it: sluices a script draws, a raft that rises, and a cellar whose door is opened on it.

## Rings and wakes

- **What moves in the water presses its face down, and the water answers as deep water does** (`Rings`, `rings.rs`): the
  height and the push of 64 m about the eye, an eighth of a metre a cell, turned into waves by a Fourier transform, each
  gone on by its own speed and turned back (`rippled.slang`, `rolled.slang`, `ringed.slang`). So a wake opens as a wake
  does and rings run out long waves first, none of it drawn by hand (`rings_spread_as_waves_over_deep_water_do`, against
  the integral that solves it). A lattice of springs carries every length at one speed and was passed over for that.
- **It is exact however long the step**, so one round a frame does, over as many steps of the game as have passed, and nothing
  can blow up: a wave turns and is damped, never fed. What presses is held in depth and in number, the height is
  clamped, and `what_goes_round_and_round_raises_the_water_to_a_bound_and_it_lies_down_once_it_is_gone`.
- **Cells belong to the world, not to the eye** (`wrapped`): the field is a torus the eye goes about on, what comes in at one side
  is still water, and towards the edge the waves die out (`stirredAt`). So a wake lies where it was left
  (`a_wake_lies_where_it_was_left_as_the_eye_goes_by_and_as_an_eye_that_comes_later_finds_it`). Nothing is kept for the
  rest of a lake.
- **`Stirs` tells what presses, a step at a time** (`waters_are_stirred`): every loose or led body and every walker in a river or in a `fluid`
  under a `water`, by where it floats, how wide it is and what it pushes aside, less the deeper it is under. What lies so deep that nothing
  of it shows at the face (`LEAST_DRAUGHT_THAT_SHOWS`, `LEAST_CHURN_THAT_SHOWS`) is not told, so rubble on the bed of a lake lets it lie still and costs it nothing. The last six
  seconds are kept a tenth apart, and an eye that is new or was set elsewhere works its rings out from those.
- **Water that runs carries its rings** (`drift` of a `Round`): the whole field is moved by how far the water went, a turn of each wave's phase and so exact, its foam with it,
  and what pressed it before is asked for where that water was. So a raft that goes with a river leaves no wake and whoever stands in one does
  (`rings_in_a_river_spread_as_in_a_lake_and_go_down_with_it`, `what_a_river_carries_along_leaves_no_wake_and_what_it_runs_past_does`). A field has one way to go: that
  of what stirs the water, the nearest to the eye the most, so round a bend or over a mouth its far rings go astray a little.
- **It costs nothing where nothing moves**: with all of it still for twelve seconds (`lies_still`), or none of it within 48 m of
  the eye, there is no field, and a lake with no wind is two triangles again
  (`what_falls_into_still_water_rings_it_and_the_water_is_drawn_as_before_once_it_lies_still`). While there is one, the four passes take
  0.07 ms on an RX 9070 XT.
- **What goes by rocks what floats** (`Wakes`, `sea/wake.rs` in `laurus-core`): a boat heels and heaves in the wake of a ship and a swimmer bobs in it
  (`a_boat_at_rest_is_rocked_by_the_wake_of_a_ship_that_goes_by`). The field the eye sees lies about the eye, on the card, and what is felt must be the same wherever anyone looks, so
  the wake is worked out where it is felt: all that a hull pressed, a tenth of a second at a time over the last twenty, each by the exact answer of deep water, which
  one table holds for every size and time. It is the very law the drawn one goes by, losses and all, so the two stand within an eighth of each other
  (`a_wake_that_is_drawn_stands_as_high_as_the_wake_that_is_felt`), and it is worked out from `Stirs` alone, by the step.
- **It is felt as a plane through the middle of what rides it** (`Ridden`), by its hull, its screws and its rudders, and never by what made it: its own trough already holds it up.
  A river's rings are not lifted when drawn, so there they lean what floats and do not lift it.
- **What went less than a metre in that time, or pushes less than a tenth of a cubic metre aside, is felt by nobody**, and no more than eight are, the heaviest. So a pond of
  crates at rest costs nothing. A wake keeps no boat awake once it is under a centimetre.
- **What floats asks the rings that reach it and no others** (`Wakes::near`). Eight wakes are up to sixteen hundred rings, wherever in the world they are, and a ring is felt no farther out than it has come and its table goes
  (`Ringing::reaches`, `a_wake_is_felt_nowhere_beyond_where_it_is_said_to_reach_and_somewhere_near_it`), so a wake is passed over whole by a box about its rings and each ring by its distance, in the order they were in. What is felt is
  the same to the bit as if all had been asked (`what_floats_asks_the_rings_that_reach_it_alone_and_feels_the_same_to_the_bit`). Twenty boats a ship goes by are 0.1 ms a step, and with eight ships 0.6 (`what_it_costs_to_be_rocked_by_wakes`).
- **A piece of what broke is rocked and rocks nobody** (`Stir::is_a_piece`, `a_piece_that_goes_by_rocks_nothing_and_a_crate_as_heavy_does`), though its rings are drawn as any thing's. Pieces are many, small and close,
  so those within a metre of one another feel a wake as one (`rides_together`, `pieces_afloat_are_rocked_by_a_ship_that_goes_by`).

## Foam

- **Foam is water that gives back light, not white paint**: how much of a place it covers (`coveredByFoam`) takes that share from
  what goes through and hands it to an even white, rough one (`isFoamed`), and the light does the rest, traced and
  rasterized (`foam_is_as_bright_in_the_light_as_what_is_as_white_and_thins_until_the_water_is_dark_again`).
- **What it covers is a lace of bubbles of three sizes, laid in the world**, whose holes open as it thins, and which gives way to its mean where a pixel cannot
  tell them apart, so it holds still under the upscalers.
- **In the surf its amount comes from the rollers themselves**: thick at a crest that breaks and thinning for as long as it is since
  one passed, and about whatever stands in the waves.
- **In a wake it is a number a place, kept beside the rings**: churned up by what goes fast or falls (`SPLASHES_FROM`) and by the
  blades of a screw, gone in some seconds.
- **Where more is lit from above than comes from beneath, every path of a pixel counts** (`partsTheWater`): only one in four goes
  through, and what the others brought would be lost, a fifth of the light of a dull sky.

## The clock it runs on

- **`Tide` is the time of the sea**: the steps the game has taken, so a tape, a save and any number of frames a second
  come to the same waves. `stepped` is for what steps, `shown` for the frame between two steps, where bodies are shown
  too. The wind only weighs the trains, so a wind that turns moves nothing back or forth.
- **Who joined sees the sea of the host** (`Tides`): the host tells where its sea has come with every telling, in a dozen
  bytes and only where a wind blows over water, tiles move or a storm flashes (`weather.md`), and who joined shows it as late as all else the host tells, so others'
  boats ride the waves seen (`who_joined_sees_what_floats_ride_the_very_waves_it_rode_on_the_host`). Their own boat is
  ahead of it and is put right as any error is.
- **A boat sailed again meets the waves it met** (`seas_of_the_last`, `drives_again`): each step taken over is given the sea
  of its own time, or a joined player's boat would be set right by a tenth of a metre with every answer of the host
  (`a_boat_sailed_again_over_waves_meets_each_of_them_as_it_did_the_first_time`).

## Played live

- **What water mirrors and what is seen through it are remembered apart.** Both change slowly; how much of each a wave
  shows changes from pixel to pixel and frame to frame. Filtered together the waves were smeared into cloud. So the
  mirrored half is divided by its share and kept as mirrored light, what comes from beneath by its own and kept as
  scattered light (`partsTheWater`), and `composed` multiplies both by the waves of this very frame.
- A path goes one way or the other, each at least a quarter of the time (`oftenThrough`), and the half that was not
  traced is left as it was (`NOT_TRACED`), not mixed with nothing. Water remembers few frames (`MOST_FRAMES_OF_WAVES`).
- `waves_played_live_are_as_bright_as_waves_traced_to_the_end` holds it, still and moving.

## An eye under it

**Beneath the sheet the scene's fog is the water's own** (`Depths::murk_seen_from`), chosen by where the eye is as the frame is
made (`scene_seen_from`), and beneath a river's as deep as it goes: as thick everywhere below the level and ending at it, in the water's colour. The level is that of the wave
over it, so an eye at the face goes under as a crest passes. So beams, murk and
the surface seen from below come from what the fog already does.

`Depths` (`depths.rs`) is gathered of the world as it stands in a frame and is the only one to say which water is over a place, and how high its face is there: what a room holds first, then the first
open sheet, then a river, and none in a room that `keeps_out` the rest. The ears ask it too (`sound.md`), so nobody hears water they do not see.
