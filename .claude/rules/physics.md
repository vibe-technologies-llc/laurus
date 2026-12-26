---
paths:
  - "crates/laurus-physics/**"
  - "crates/laurus-runtime/src/person.rs"
  - "crates/laurus-runtime/src/behind.rs"
  - "crates/laurus-runtime/src/behind/**"
  - "crates/laurus-runtime/src/heading.rs"
  - "crates/laurus-runtime/src/heading/**"
  - "crates/laurus-runtime/src/game.rs"
  - "crates/laurus-runtime/src/driving.rs"
  - "crates/laurus-runtime/src/driving/**"
  - "crates/laurus-runtime/src/ragdolls.rs"
  - "crates/laurus-runtime/src/ragdolls/**"
  - "crates/laurus-runtime/src/shelter.rs"
  - "crates/laurus-runtime/src/shelter/**"
  - "crates/laurus-runtime/src/blown.rs"
  - "crates/laurus-runtime/src/blown/**"
  - "scenes/**"
---

# Physics

`laurus-physics` is bodies, solid shapes and a person's walk over **rapier**, named in no signature. `Game` runs its systems in
`Fixed::Collide`.

## The parts

- **`solid` is what a thing is to the touch**: `box`, `ball`, `capsule`, `cylinder` of `size` (full extent, never half), or the
  `hull` or `mesh` of its `model`, `tilemap` or flat `shape`. `lets_through` stops nothing and only tells who is in it.
- A solid without a body stands still. A `body` is `loose` or `led`. **Solids below a body are one with it** (nearest ancestor).
- **A loose body is never a `mesh`** (no inside); warned and given no shape. `kilograms` wins over `density`.
- `sounds_like` (`Sounds`) is packed into the collider, so `Hearing` needs no world. A terrain's covers say otherwise by the
  place (*Ground that grips*).
- **`Barriers` stops sound where there is no solid**: a model's triangles shared per model (`Forms::barrier_of`), joint-moved
  parts as a `Leaf` (`Barriers::hangs`). No body, walk or script ray asks it. `Hearing` takes it as `Drawn` or `by_the_solids`
  (`sound.md`).
- A `walker` stands on its place and is no `solid`.

## Where a body is heavy

`body.heavy_at` says where the middle of its mass lies, in metres in its own axes from its place, and `hard_to_turn` how many
times as hard to turn it is as its solids make it (`heavy.rs`). The mass stays. With `heavy_at`, the inertia is that of the
solids about their own middle, borne at the said one. Pieces broken off inherit neither.

- **Said in the colliders' own mass properties**, each at the one point with its share of the inertia, so rapier's sum is what
  was said and everything that reads its middle of mass (water, wind, boats, hanging, `keeps`) reads the said one. What they
  were is remembered and put back before each weighing.
- **A change wakes the body and marks its colliders moved in it**: rapier recycles contacts, arms and all, past a change of
  mass alone, and a sleeper whose weight had moved stood where it was.
- In a flat scene the depth of `heavy_at` is dropped.
- A rope and a spring go to the body's place, not to its middle of mass, so neither moves them.

## Kept still

A loose `body` may be `kept_from_moving` along, and `kept_from_turning` about, any of the world's axes (`none` to `xyz`).

- Turning is rapier's locked axes (`dressed`), and speed of spin written for a kept axis is dropped.
- **Moving is a joint to the fixed ground at its middle of mass (`keeps`), not a locked axis**: rapier's friction has no
  inverse once a tangent axis is locked and turning is too, so such a thing slid for ever. It is made again where the game
  puts the body and when it is weighed, and is no joint to what asks whether something is held (`is_held_by_a_joint`).
- In a flat scene X and Y turns stay locked and Z moves by the plane's own restoring, whatever is written.

## Layers

`solid` and `walker` have a `layer` and `passes`. **Two meet unless either passes the other**, so the exception is said once.
Contacts, walk, fluids and `lets_through` heed it. 31 names (`Layers`); more are warned and ignored.

## Ground that grips

A `ground` cover says `friction`, `bounce` and `sounds_like`; what it leaves unsaid is the terrain's `solid`'s. The cover that
shows most at a place decides (`Land::cover_at`, what gives it its `kind`), so holes and terrains beside one another are alike.

- **The seam is `Surfacing`**, asked by place and held in `Physics` by entity: the runtime inserts `Surfaced` on a terrain whose
  covers say any of the three, and takes it off when none does. A copy made aside for foretelling shares it.
- **Contacts ask by a solver hook** (`Hooked`), once a manifold, at the middle of its points, and combine with the other solid
  as two solids do. Only a terrain that says `friction` or `bounce` gets the hook: rapier recycles no contact of a hooked pair,
  so ground saying nothing goes to the bit as before.
- **A wheel holds by `grip` times what it stands on over the friction of a solid saying nothing** (0.7), from any collider of a
  `solid` (`IS_A_SOLID`); legs, limbs and soft ones count as 1. Scripts read `made_of` of a wheel and of a blow (`stuff_met`).
- A walk heeds no friction. **Cloth and soft bodies solve their own contacts and meet the terrain's own friction.**
- A look-up costs 0.8 µs; losing recycling and asking takes a step of 400 crates on a hooked floor from 1.25 to 1.43 ms,
  before the look-ups.

## What can be asked

- `ray`, `sweep` and `within` look past what `Past` names (the asker, listed entities and layers). A script gives layers as
  text or a list mixing entities and layer names (`Takes::Passed`).
- `ray_all` gives each entity met once, nearest first, bounded by `Allowance::looks_at`.
- `Met::made_of` is what the ear takes the shape for (`stuff_of`, *What lies between* in `sound.md`), `None` for a walker's
  round shape, which says no stuff; verbs give it as `made_of`.
- `sweep`, `sweep_box` (whole size, turned to a bearing) and `sweep_capsule` (upright, whole height) are one cast over a shape,
  taken from the middle of it.
- `would_meet` sweeps a body's own solids, leaving out what it rests on or slides along.
- `ground_under` is what feet ask (`motion.md`), by the walker's layers, past itself and other walkers; steep or begun-inside is
  no ground.
- `lets_through` is never met. **Before the first step nothing is solid** and all find nothing.

## Pushed by scripts

`push` and `twist` queue a `Shove` on the entity (`shove`, `shoves.rs`), which `bodies_are_told` gives rapier as an impulse
before `soft_ones_give` (`soft.md`) and `bodies_move`.

- **Never worked into `Moving`**: writing a speed replaces what water, wind and wheels gave the body that step.
- So `velocity` says it after the next step, shoves add up, and one lands on top of a `set_velocity` of the same step. A save
  made between the call and the step does not hold it.
- A body not yet made, or waiting for its form, keeps what it was given. Its mass is worked out anew before it is taken.
- A led body, a walker and what has no `body` and is not `soft` (`soft.md`) refuse. A force over time is an impulse of the force times a step's seconds.
- In a flat scene only what lies in the picture pushes, and a twist turns about the way through it.

## The world in doubles

`rapier3d-f64`: singles shake at 10 km, and moving the origin would be one more thing every system had to know.

## Place and body

- **Physics has the last word on a loose body, the game on everything else.** `Embodied` remembers the place and `Moving` the
  speed last written; a differing one is the game's and the body goes on from it.
- With `Between` what moves by steps is shown between two (`scene.md`); a script's move over 2 m is shown at once.
- A removed body lets go of its shapes by a hook, since the removed list is cleared each frame.
- **A place follows its body's pose, never its speed**: rapier lifts sunken things out with no speed, so the last pose told is
  kept (`lay`) and a place is left only with neither speed nor another pose.
- A body hanging from another is placed after it.

## What is told without a step

An edited world has no bodies, so shapes and joints are read from parts by the same code a step uses, so **what is drawn is
what is felt**.

- `bulk_of` and `joint_of` (`bulk.rs`, `allowed.rs`; `Made`, `Held`, `Meeting`, `limits`) tell shape and what a joint allows, in
  the joint's own axes (`Turning::arm_at`). Hulls by edges up to `MOST_EDGES_TOLD_OF_A_HULL`, else boxes.
- `treads_of` (`treads.rs`) is where wheels would touch; strewn things are not met.
- A playing game is asked instead for what it holds: `solids_about` (`about.rs`) gives the colliders near the eye,
  nearest first, with how each moves, and `weighed_of` how a thing is solid and how heavy (`making.md`).
- **`Groundwork` is what a foot stands on**, kept (`groundwork_is_laid`) only for a `foot`, water or what is laid on ground
  (`along.md`, then while played too), rebuilt only for changed solids. A flat scene has none. `Hanging` climbs both the world
  and a system's `Whereabouts`.

## What a blow was like

`Touches` says which pairs began to touch and let go in a step, `impacts` beside `began` what each `Impact` was (`impact.rs`).

- **It is worked out only while asked** (`Physics::tells_impacts`), as rapier tells of the pair, before the solver stops anything:
  `speed` is that of the two at the place, out of one another, never negative. The push is read after the step.
- **At several places it is the side met deepest, and the middle of its contacts**, so what lands flat is met in the middle.
- `facing` leads out of the other; `-impact` is the blow as the other has it.
- **`push` counts what the solver left** (`left_to_stop`): rapier finds a pair up to 2 cm early, and a slow one is stopped a step or
  more later.
- What was led over 2 m in a step was set down, not swung, and has no speed.
- **What lets through has a place and no `Knock`**: one within both, or where they first met if they crossed within the step.
- A tilemap is one solid: its deepest tile speaks for it and the pushes of all are summed. Any other pair is told solid by
  solid, so a thing of several may be told of twice while `touching` names it once, until the last lets go.
- **`touching(world, entity)` reads the narrow phase**, so it needs no history: what lay there, came or sleeps is in it, what is gone
  is not. Nobody touches themselves.
- **A solid made anew where it touches tells nothing**; one taken off a thing that stays lets go; a thing that is gone is not told of.
- `what_it_costs_to_be_told_of_blows`: with 1000 balls tumbling, nothing to be measured; `touching` 1.5 µs for one of them.

## What slept when saved

A save and a region that went name the loose bodies that slept (`SleepsOn`). A body made anew has touched nothing yet, and rapier wakes
whatever begins to touch, so a heap would settle again and lie otherwise. Before the first step they are part of,
`what_slept_finds_what_it_lay_on` has rapier find what touches what in a step of no time, and `what_slept_sleeps_on` lets them sleep
at once in the next, so no contact is solved and none moves by a bit. An island still sleeps whole or not at all.

- **They wake as any body does.** One given speed is awake from the start, and so is one that nothing bears any more, as where the
  scene edited since has no table: what is borne is followed upward from what bears by itself (`borne_among`), so pieces that only lean on
  one another do not hang in the air (`a_heap_asleep_whose_table_the_scene_no_longer_has_falls_once_it_is_loaded`).
- **The sleepers of one save wait for one another.** One whose form is not made yet is no body to touch, and what lay on it would fall
  through. Until the last is whole, those that are lie asleep whether borne or not (`LiesTillAllHaveCome`); with each that comes all of
  them are felt out anew together, and what nothing bears falls once the last has come. One struck or sent off meanwhile goes, and is
  not halted later. While a model is never found, what was loaded lies as it did until something touches it.
- **Solids are handed to rapier in the order of their entities' numbers** (`by_number`), never in that of a hash: the order says how a
  heap falls, and one more resource in the world moves every entity's number by one. Numbers given back and given out in another order still draw
  another heap.

## Heavy on light

- **While anything loose bears another more than 40 times as heavy, everything awake is solved harder**
  (`holds_what_is_heavy_on_what_is_light`, `bearing.rs`: 24 turns for 4, contacts at 120 a second). A contact's spring is as
  stiff as the lighter is heavy, so a chip was pressed deep, thrown out or through the ground for good.
- It must be pressed by 5 times its own weight, so a leaning pebble asks nothing; told from last step's contacts, so alike at
  any rate.
- Whole step, not the pair: turns only for those two were tried and left the light as deep. Stiffer throws things up in a
  plane; fewer turns cannot follow. Cost is next to nothing (*What it costs* in `breaking.md`).

## What is weighed

`carries` (`loads.rs`) says in kilograms what stands on a thing: **the push of its contacts along gravity over the step the solver
took**, normal and friction, by gravity and the step, over all its solids (`solids_pressed_on`). So a heap counts through what
lies on the thing, half elsewhere counts by half, what is loose does not count its own weight (a push from below is none), and
a lift that speeds up says more.

- **What stands by a cast is added, once**: a walker on what it stands on (contacts with legs are left out), and through loose
  things beneath by the shares in which they are held (`share_that_reaches`); a wheel on what its tyre is on, by `Rolling::load`.
- **Averaged over `SECONDS_A_LOAD_IS_AVERAGED_OVER` for each that presses**, so a crate set down is told right after it, alike at
  any step. What no longer presses (taken, lifted off, leapt) goes at once; what is taken from within a heap goes within it.
- **What sleeps is held, not sampled**, since its impulses are frozen. A save keeps what was told (`weighed`), for after a load
  sleepers lie with no impulse solved; a thing first asked over such wakes them once, and reads from the next step.
- **Only a thing with a `Weighing` is measured**, made by the first ask (`carries`, or `gives_way_under` for `carries_up_to`),
  and filled from the last step at once. It costs about 0.02 ms a step for what stands on a floor among 100 bodies, by the
  thing's own contacts, not the heap's size.
- A joiner's loose bodies are led and solve no contact, so only the host's answer is true.

## At rest

`leaves_the_solver` (`at_rest.rs`) takes what is put to rest (`scene.md`) out of rapier: body, solids, joints and pushes go as if it
were taken away, so what touched it is told it let go and what lay on it falls. `Moving` keeps its speed and `SleepsOn` that it
slept, so it comes back as after a save. Limbs start again from where they lay.

- **A joint whose held end rests holds nothing** (`Rested`), rather than the body above to the world.
- A script that lay at rest is not told twice of what it still touches, and is told of what left meanwhile (`HasFelt`).

## Joints

`hinge`, `rail`, `socket`, `weld`, `rope` and `spring` (`joints.rs`) are parts of an entity standing where the joint is:

```toml
[entities.hinge]
place.at = [4.0, 1.0, 0.0]
hinge = { least = 0.0, most = 100.0 }

[entities.door]
parent = "hinge"
place.at = [0.5, 0.0, 0.0]
solid.size = [1.0, 2.0, 0.1]
body = {}
```

- **What hangs from a joint is held to the body above it, or the world**; a joint with nothing below holds the body above to the
  world (a bridge's two ends). No id is named, so prefabs work.
- The axis is the joint's up (not for a flat hinge). **Limits are said from the held thing's `place`**, nothing remembered from
  first making, so a door loaded half open knows its range.
- Hinge and rail have a motor (speed and strength; strength with no speed brakes).
- A hinge `rests_at` a bearing, a rail a place along its way (`closers.rs`), with `pull` (a quarter turn or a metre away) and
  `slowed` (1 stops there, less swings through, more creeps, 0 forever), damped by the weight it carries so light and heavy slow
  alike; what it hangs from is taken as still. It is a spring: a load holds it short by load over `pull`.
- **How far a hinge or rail stands (`measure_of`) is read from the parts**, in degrees or metres from the zero the limits and the
  rest are said from, so it is there before the first step and for sleepers; with nothing below, from the joint as made.
  Speed is from `Moving`.
- A socket `rests_at` a bearing, pitch and roll, said as a `turn` in `place` is and measured from the joint, with `pull` and
  `slowed` as above; nothing leaves it free. A script moving it drives it.
- **A socket is drawn by a torque of our own, not a motor** (`swung.rs`): rapier has no motor for the two coupled axes of a
  cone. It is a force held over the step (`add_torque`, taken back after), so a sag under weight is exact and nothing creeps;
  it brakes by the share of the speed that stops at its rest in whole steps, by the inertia of both ends about the joint, and
  never pulls harder than a step can follow. Limits outdo it.
- **The motor has the last word**: any `strength` disables the closer. Limits outdo both, and a rest past one presses on the
  stop. A closer goes the shorter way round.
- **Closed or driven joints sleep only when truly still** (`resting.rs`; rapier's 0.1 m/s left doors ajar). `sleeps_below` only
  lowers; `lets_go_of` restores. A motor is still at a twentieth of its speed (`motors.rs`); a brake sleeps as any body.
- A motor reaches full strength only 0.02 m/s or rad/s off speed, so a slow lift needs spare strength.
- A socket `leans` (a true cone, two coupled axes; per-axis limits are none) and `twists`, said from the held's `place`. The
  cone's least is below zero, or hanging straight locks. Upside down twist and lean cannot be told apart, so give `leans` too.
- A limit is met once passed, by a quarter step's turn. A joint with nothing below measures from how it was made.
- A rope and a spring go from the joint to the place of what hangs, the two still colliding; other joints' pairs do not. A
  `cable` only draws it (`ropes.md`).
- A spring's `shortest` and `longest` are a second joint beside it (`stopped.rs`), a limit along the line between its ends that
  is aimed anew each step: rapier's limit on a distance has no least. Crossed, the two are sorted. One that has gone through its
  shortest keeps its old aim, so it is pushed back the way it came.
- `breaks_over` is newtons of pull, not twist. Broken is `is_broken` (saved, scripts mend it); `broke` is told.

## In a flat scene

`[flat]` (`2d.md`) is felt in one `Plane` (`plane.rs`); 3D goes through none of it.

- **Everything solid is at one depth whatever its Z**; layers keep things apart. A step writes a place only within the plane
  (`Plane::place_after`), never depth or tilt.
- **Turns about X and Y are locked; depth is not**, but restored after each step by `Physics::goes_a_step`. Rapier 0.36 solves
  friction on two axes by one 2x2 system that has no inverse with Z locked, so things slid for ever.
- A contact's facing is laid into the picture (`faces_within_the_plane`), or leaning hull sides push through it and nothing
  sleeps. Changes under 1e-12 are left, since putting back wakes.
- Things slide, roll and stop as in 3D to 3%, so `drag` is for air only. A walker pushes at most 8 tenths of its weight.
- **A box is felt as deep as its longest side** (else it escapes through depth), weighing and floating by its written depth
  (`thinned_to`, `volume_of`).
- **What is turned out of the picture is felt by its silhouette** (`TurnedOut`, `Fitted::seen`), so `solid.size` is the true
  size. A ball stays one; a cylinder end-on is a ball (rapier's rim contact wanders); the rest are drawn-out outlines, weighing
  and turning by true shape (`Balance`). A hollow `mesh` is cut by the plane per piece. A tilemap turned partway is felt as
  facing. Solids the game turns are remade (every step while spinning); walkers stay upright, limbs lie on bones.
- **Balancing on something round**: rapier keeps a contact's arms from the step's start, so rocking gained energy;
  `takes_what_balances_where_it_is_met` corrects the twist after the step (`as_hard_to_turn_in_the_picture`). Not saved; 3D is
  left as is.
- **Contacts spring twice as fast as 3D** (`contacts_felt_in`), or light things sink visibly under heavy. 3D keeps rapier's
  value since vehicles and boats are tuned to it (but see *Heavy on light*).
- Spin out of the plane is switched off (`Plane::holds`): rounding grew to a full tumble.
- Broken pieces are solid as silhouettes (`breaking.md`).
- **Tiles are solid by one outline** (`mesh` beside a `tilemap`, *How tiles feel* in `2d.md`): boxes catch at seams. Tiles only
  seen go in a tilemap without `solid`.
  - Of any grid: the outline is that of its cells (`Lattice`), merged alike, a hexagon's six sides kept.
  - Kept in 64-tile blocks (`Tiled`, `Paving`; 32 cost twice). **A straight run is never cut at a block border** (`Runs`): fast
    bodies lost speed. Corner-sharing blocks hold a millimetre of each other's (`GoesOn`). A painted map equals a fresh one.
  - Painting wakes only what touches the change (`Sorting::painted`). Resize, metres, feels, `solid`, bearer or over an eighth
    painted remakes all. `Touches` tells a map as one thing met once (`TilesTouched`).
  - What lets through or is fluid is boxes and wedges (`Bulk`), since an outline has no inside; still one thing (`Pool`).
- **A platform** (`is_a_platform` or tile feel) bears from above only. The walk decides (`Around::treads`: feet above at step
  start); down-leap or crouch drops one at a time (`is_asked_to_drop`). Loose bodies: `KeptApart`; rapier's helper was refused,
  turning a pair away for good after a side touch.
- A tile wall ending at a platform starts a fiftieth of a tile lower (`TILES_A_WALL_BEGINS_BELOW_A_PLATFORM`).
- A flat `shape` is solid by its outline (`mesh`, or `hull` if loose). A hinge turns within the picture, as `roll`; a rail
  along the joint's up.
- A walker walks along X; other moves are as in 3D. `lets_by` walkers pass other walkers, from the side only
  (*In a flat scene* in `navigation.md`).
- **A ladder is climbed in front** (`is_climbed` and `lets_through`, or a ladder tile; `Fronts`, saved as `in-front`): up takes
  hold, sideways steps off, its top is a platform, leap lets go.
- Asks (`ray`, `sweep`, `within`, `would_meet`) drop depth.
- **`falls = false` is ground seen from above**: nothing falls, a walker is a disc without leaps or steps, loose things rest by
  friction by `gravity` (`Plane::grips`; naught is adrift).
- A person's keys go across and up the picture; the pointer turns no eyes.
- **A vehicle or boat is made as seen** (`Craft`): from the side heading +X, from above +Y, `bearing` 180 mirrors; 90 into the
  picture is not taken. From the side the side wish is throttle (`within_the_picture`).
- From above wheels bear weight without springs and are the car's grip; fluid is under all in it, else a hull is aground.
- A wheel is borne by a platform it is over and passes one it only brushes (`is_over`).
- Only rotation about the view axis is shown (`turned_as_seen`). No view goes behind seats. Network joiners drive as in 3D
  (*Driven again*).

## Fluids

- **A `fluid` fills its `solid`'s shape**, which stops nothing; water or wind by `density` and `speed`. It lifts and holds back
  at eight points per shape, so things tip and right. It holds back alike every way, but for a `boat` hull (`Keel`).
- `river` (`Rivers`) and `basin` (`Flow::in_a_room`) are fluids without a solid (`water.md`).
- Surface is the level top of the shape. Sleepers are woken when the fluid changes, shrinks or moves.
- **A moved fluid wakes only what now feels it otherwise** (`Poured`): a deep stone under a tide sleeps on, as does all in a
  sheet following the eye. Water at rest costs 0.06 ms for 100 sheets.
- A tile pool's surface is per column (`Columns`); what is in it is found by the pool's reach, not rapier's pairs, which a
  rebuilt block lacks for a step. Painting wakes only the changed columns.
- Under wind-lifted water the surface is the drawn waves (`Seas`, `Swells`, `Shores`, `water.md`). Nothing sleeps within
  `WAVES_FELT_BENEATH` of the highest wave. A crest above the shape's top, which touches nothing, is looked for apart.
- **Rings and wakes are not felt**: they lie about each viewer's eye, so hosts, tapes and joiners would differ.
- A walker feels fluid by the same arithmetic (`Steeped`).

## Solid models

- A `mesh` terrain is a heightfield (`Form::ground`, `terrain.md`), remade after strokes; with road, neighbour or holes a
  `LaidForm` of its own, holes cut from the heightfield with a mesh remainder so all meet one rim (`Gaps`,
  `Form::ground_left_by`).
- A model gets a `Form` only when solid, shared by file; **a body waits for its form** where put.
- **Corners closer than 2 cm are felt as one** (less on small things). **What light passes through is not solid.**
- **A hull is held by every corner of its side** (`WholeFacets`, `facets.rs`): parry 0.31 takes four
  (`local_support_feature`), so 8-sided columns fell. Our dispatcher adds the whole overlap where a side has over four corners,
  keeping parry's deepest point and pressures; goes once mended upstream.
- **A `LaidForm` without model or terrain is the solid whatever `shape` says**, and nothing until it arrives (`along.md`).
- **What is `SolidByItself` needs no `Solid`** (blocks, `rooms.md`): ask `IsSolid` in a query and `Solid::of` for what it says, or
  such things are passed over.

## What is strewn

`strewn` with `solid` makes each plant solid (`thickets.rs`, `plants.md`).

- Only cells (`METRES_OF_A_CELL`) near a walker or loose body exist, dropped after `STEPS_KEPT_WHILE_NOTHING_IS_NEAR`.
- **`ray`, `sweep`, `within` ask the sowing itself** (`thickets/asked.rs`), so they answer with nobody near. `room_toward` and
  hearing meet only what stands.
- Rows along a curve are `Thicket`s too (`along.md`). The runtime answers `Grows` from the drawn sowing; nothing stored.
- One entity for all, and `bodies_take_their_places` passes it by.

## What stands still

- `still.rs` feeds navigation read-only: `Physics::still_between` gives fixed or body-less non-sensor solids as `Stood`
  (`Stood::felt`, `Felt` marks filled, climbed, in front, platform); strewn as `Grove`s (`Physics::groves_between`,
  `Grove::felt`); `still_as_it_was` signs the set.
- Before the first step ask `Physics::of_what_stands_still_in` (`unmoved.rs`, `has_placed_nothing`). **Never run
  `bodies_take_their_places` early**: tidying took the motion and bodies never moved again.

## The walk

`walking.rs` and `around.rs` are our own over rapier's broad phase. Rapier's controller was refused: lost steps to rounding,
crept on slopes, up to 47 ms a step.

- `Around` gathers nearby triangles once a step; a cast is Newton on a convex distance, so it never oversteps. **Each shape kind
  needs its own gather case**, or it is silently walked through.
- It keeps 1 cm from everything. It tries the ground first and steps up only when stopped, never onto loose things, which it
  shoves as hard as soles hold.
- Pushing what leans, it feels for ground beside (`landed_beside_what_leans`), or a tipped crate reads as too steep a slope.
- An edge holds if a ray finds ground just past it. Led ground carries it. In air it keeps its way.
- **It never backs out of a surface further than it came that step** (`slid`, `nudged`), or it is pushed into what is behind.
- **Only pieces of broken things shove it** (`pieces_lean_on_walkers`), never faster than they came, resisted by
  `HOLD_OF_A_SOLE`; who holds a ladder or edge is not moved. Crates do not (they would shove back). The piece gets nothing back.
- `Doing` is one of eight (scripts: `doing`); crouched is `is_low`.
- **The one wish (`Walking::wanted`) and `leaps` steer all of it**, so scripts do all a person does.
- **`Ushered` takes a walker to a place that is said** (a `landing`, `motion.md`): no weight, wish or shove, but it slides along
  what is solid and pushes what is loose as ever, keeping 0.2 mm and not 1 cm, or it could not stand at a place by a wall.
- **`through` lets nothing stop it, and it pushes nothing**; rays, touches and other walkers find it still. `WentThrough` keeps
  where it last stood free. Once it is not led through, however that came, it is pushed out to the nearest room, or put
  back there, and is solid again in that step.
- `WalkedApart` is passed over and walked by `walks_alone` (`net.md`, *What one plays moves at once*).
- A save keeps `Midstride` (`walking`); the held solid is not written but felt for again (`Walking::resumed`); vaults and wall
  runs resume in air. A rope held or left is written by its id, and one that is gone is not held. An older save stands them still.

### Crouching

- `crouches` asks, `is_low` is how it is; it rises when there is room. Both are `walker` fields, so scenes and saves keep low.
- Feet stay, the collider changes shape, so what it stands in hears nothing. Low, it stays off edges
  (`on_foot_and_kept_from_edges`).

### Nimble moves

Fields of `walker`, neutral unless set (`nimble.rs`, `ledges.rs`).

- **All is state in `Walking` and arithmetic on `Around`**, so a retaken step ends the same; `Around` widens only by
  `furthest_felt`.
- `gravity` speeds falls, leap height unchanged. `gathers` is pace ramp: 0.08 for a player, 0.2 for a seen figure's legs
  (`motion.md`). `keeps` is momentum: a wall ends a run.
- `leaps_late` and `leaps_early` forgive; one push a leap. With late leaps an edge is left at its height (`is_run_off`), but
  stairs and walkable crests are followed (`is_walkable_just_past`) or hills throw runners.
- Crouch at a run `slides`, over edges.
- `vaults` goes over low things that are fixed, standable and roomy above; a top just past `step` is vaulted too, so set both.
- `reaches` grabs a ledge (`Held::ALedge`).
- `runs_on_walls` (`weight_on_a_wall`, `rises_along_the_wall`, `wall_ahead`): needs a leap and speed along; a wall is not taken
  twice before another or ground; rise and fall are eased, never cut. `kicks_off` never twice off one facing, so one wall cannot be climbed, two can.
- **Speed carries from move to move**; only leap, kick and obstruction change it at once. A hit behind a cast counts only if
  still closing.
- `is_thrown` sets a speed, dropping holds.

### Ladders

- **A `solid` that `is_climbed`** is a word on the solid, read off the collider, so any shape, prefab or trunk. Give a box, not
  rungs.
- Walking, falling or swimming in, or walking off above, takes hold; wish in or up climbs at `SHARE_OF_A_PACE_CLIMBED`.
- Felt anew each step, so leaning ladders work and a climbed body carries the climber.
- A leap lets go, not retaken until stand, swim or wish away (`let_go_of`).

### Ropes

A `cable` that `is_climbed` (`ropes.md`), no solid; the walk knows it by `Dangles` (`roped.rs`).

- **It is taken by a ladder's rules at the hands**, the nearest point of the way it really hangs within `REACH_OF_A_HAND`: wishing
  toward it, coming at it through the air, or wishing up beside it. Not while crouched, on a ladder or an edge. One left is not
  taken again before standing, swimming or wishing away (`OffARope`).
- **Held it is a rope and metres along it** (`OnARope`), and the body a weight under its end (`Swing`): a pendulum as long as the rope
  above the hands, in speeds, with a share of speed lost to the air. The walk slides the body there, so walls and floors have the last word
  and what they stop is taken from the speed. A hand with slack falls until the rope is taut.
- **It never gains by itself**: with no wish the speed is held to what the height fallen gives, and under a bound it rests to the bit.
- Wish up and down climbs at `SHARE_OF_A_PACE_CLIMBED`, stopping `METRES_UNDER_ITS_END_ONE_STOPS`; past the lower end lets go, and down
  onto ground stands. Wish across pumps, up to `DEGREES_PUMPED_TO_AT_MOST`; however fast one comes or
  climbs, the swing stays under `DEGREES_SWUNG_TO_AT_MOST`.
- **A leap keeps the speed of the swing** and adds its own and a little along the wish; wishing down with it only drops. In the air
  that speed is kept as long as nothing is met (`keeps_the_speed_of_a_swing`).
- The body that bears the end is pulled at that point by what the rope holds back, at most
  `TIMES_ONES_WEIGHT_THE_END_IS_PULLED_BY_AT_MOST`, and gives way as heavy as it is there.
- **One at a time**: who comes to a rope that is held goes past it, by the order they walk in. Two on one would be a double pendulum.
- A person climbs where they look, as they swim, and down by crouching, which neither lowers nor stays.
- In the plane of a flat scene seen from the side the hands are on the rope itself; seen from above there is none.

### Swimming and wind

- It swims once displaced weight equals its own, until half is out or ground bears it; `density` against the fluid's says depth
  (850 floats eyes above).
- Swimming wishes relative to water; at the surface wish-up does nothing, so nothing bobs.
- It climbs out at edges up to `step` plus `HIGHER_THAN_A_STEP`, never loose ones.
- Wind is the same push, held by soles when standing.

## On foot

A `person` is a `walker` someone can be, a `view` below for eyes (`Seat`, context `on-foot`; `F` toggles flight; `is_played`
starts sat). Only the eyes turn, at once, or looking lags.

- Crouch holds or toggles (`crouch_stays`, the person's `CrouchStays` wins) at `creep` pace; dives in water. Eyes move smoothly,
  offset `lowered` saved.

### Through the eyes

- `carried` on the `view` (`carried.rs`): `rolls`, `dips`, `bobs`, `widens`. **Only what is drawn moves**
  (`Bearing::stands_for`).
- Offset is worked out by step and shown between (`a_view_is_borne`, `a_view_is_carried`); look direction is the frame's,
  never late. Springs soften steps, not leaps (would feel late). It ducks under what is low (`head_kept_under`). Each step is
  told as `step`.
- `View movement` (`ViewMoves`, `VIEW_MOVES`) scales all but springs; `Less motion` (`CALM`) turns it off.

### When it is jolted

- A script's `jolt` (`Jolts`, `jolts.rs`) is unsaved. **Only the picture moves** (`as_it_is_shaken`): aim, ears, walk, regions,
  cuts, overlays and mirrors stay.
- Worked out from age on world time (`Tide`), so alike at any rate, slowing and pausing with it. Gone by 0.3 to 0.9 s.
- They add up to at most 2.4, 1.8 and 2.8 degrees and 5 cm; a flat view only shifts. Distance is from each viewer (joiners:
  *Jolts* in `net.md`). `View movement` and `Less motion` apply.

### Seen from behind

- `trails` (`behind/afoot.rs`, `Trailing::stands_for`) moves only what is drawn; in a seat, `seat.behind` rules.
- **A ball of `clear` feels for room from inside the body out** (`Physics::room_past`, passing walkers and loose things), so nothing solid is between view and
  figure. It draws in early (`SECONDS_TO_DRAW_IN`, `SPEED_GATHERED_DRAWING_IN`), out over `draws_back`, and leans from walls
  (`ROOM_WANTED_BESIDE`).
- Only height lags (`rides`, `MOST_LAG`), exactly for even motion, so frame lengths end alike.
- `heads` turns what is below a walker the way it goes (between walker and model, which faces back; mirrors a flat sprite,
  `2d.md`).

## Vehicles

A `vehicle` is a loose `body` on `wheel`s below it (`vehicles.rs`, `vehicles_drive`). **Our own model**: rapier's ray-cast
controller has no slip or tyre curve and creeps on slopes.

```toml
[entities.car]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200.0
vehicle = { torque = 300.0 }

[entities.front-left]
parent = "car"
place.at = [-0.8, -0.25, -1.3]
model.file = "models/tyre.glb"
wheel = { steers = true, drives = true }

[entities.seat]
parent = "car"
place.at = [-0.4, 0.5, 0.3]
seat = {}
```

- **A car faces -Z; a wheel turns about X and springs along Y.** Its place is the hub with spring out, found below the car up
  to the next body, by no id.
- A wheel casts a cylinder down `travel`; load from `stiffness` and `damping`, never pulling. The contact is moved to tyre
  mid-width or parked cars rock. `anti_roll` moves load across an axle.
- Tyre curve `sin(C atan(B s))` (`tyres.rs`), one circle of grip, falling to `sliding_share`. **A nearly still tyre holds at
  peak** (`METRES_A_SECOND_A_TYRE_SLIDES_FROM`) so cars stand on slopes.
- `Rolling` also says what a wheel stands on, where, and how fast its tyre slides along (forward of rolling) and across (to
  the right), for scripts (`wheels`); seeming wheels of a joiner have no slide.
- Each wheel is solved implicitly against the car (brake as friction that can lock), `SOLVED_OVER` sweeps.
- Torque curve (`peak_at`, `redline`), `gears`, `reverse`, `final_drive`, split over `drives`. `holds_grip`
  (`SHARE_OF_ITS_GRIP_A_WHEEL_IS_DRIVEN_TO`) stops launch spin.
- **Automatic shifting goes by road speed, not wheels**, or spin shifts up and back. Unless `shifts_by_hand`, negative throttle
  brakes, then reverses.
- `Driving` is asked and answered; `Rolling` is per wheel. A sleeping unasked car stays asleep.
- **Wheel places stay as written**: `wheels_turn` shows motion in `Standing` only, so a step reads the true hub.
- Tests: `crates/laurus-physics/tests/vehicles.rs`, and alike at 30 and 144 fps.

### Seats

A seat drives the nearest `vehicle` or `boat` above.

- **A `seat` is where the sitter's eyes are**, sat in as its child. A seated `walker` leaves the world (`walkers_walk`).
- `E` or west gets in within `METRES_A_SEAT_IS_REACHED_FROM` (farther, scripts hear them: `script.md`), out at `out`, leaving handbrake on or engine running down
  (`sits_down`, `stands_up`, `people_get_in_and_out`). Driving enters `at-the-wheel` (`the_driver_drives`).
- `V` toggles a view behind (`behind.rs`, `view-behind`; `ViewsBehind` outlives getting out). It is the view, not an entity
  (`watched`), worked out per frame after `wheels_turn`, level, lagging exactly so alike at any rate. `behind` 0 is none.
- It never goes through what stands (`Physics::room_toward`, ignoring loose and pass-through): in at once, out slowly.
- A save keeps gear, rpm, inputs and steer (`driving`), not wheel spin. Without `steered` it is straight.

Sample `scenes/drive.toml`.

## Boats

A `boat` is a loose `body` held up by a `fluid`, pushed by `screw`s and turned by `rudder`s below it (`boats.rs`, `boats_sail`,
after fluids):

```toml
[entities.boat]
solid.size = [1.8, 0.8, 4.8]
body.kilograms = 1500.0
boat = { rpm = 2400.0 }

[entities.screw]
parent = "boat"
place.at = [0.0, -0.45, 2.0]
screw = { across = 0.3, advances = 0.3 }

[entities.rudder]
parent = "boat"
place.at = [0.0, -0.45, 2.5]
rudder = { wide = 0.4, high = 0.5 }
```

- Screws and rudders are their own parts, since where they stand matters (an outboard is a screw that `steers`); `rpm` and
  `steers` are the boat's.
- **Only the fluid floats it**, no sea level. A body that is also a `vehicle` is a car.
- `Keel`: `drags_ahead` and `drags_aside`, sideways lift turns it; `HELD_BY_THE_WAVES_IT_MAKES` damps heave.
- A screw pushes `PUSH_OF_A_SCREW` x density x `across`^3 x turns x (turns x `advances` - inflow), unclamped, by its submerged
  share.
- A `rudder` pushes by flow, stalling (`blade.rs`); a resting boat does not answer.
- **The wash of a screw** (`wash.rs`) feeds the rudder, **bounded by that water's momentum**, or a hard rudder outdoes the
  screw and spins the boat.
- Steering turns the bow where steered; backing misses the wash. Turn width goes by rudder, hardly by speed.
- `Driving` is shared: `gear` 1, -1, 0; `touching` counts submerged screws; `brake` does nothing. `Rolling` shows turns.
- A boat at rest sleeps, one in a stream does not (`carries`).
- Tests: `crates/laurus-physics/tests/boats.rs`. Sample `scenes/basin.toml`.

### Driven again, and seeming to drive

For the network (`underway.rs`):

- **`drives_again` redrives a vehicle and what it tows** (`Again`, `Underway`, `Hands`, `tied_to`) in a small rapier world of
  copies; the real world is not moved. It costs by what is near (about 1.2 ms for 24 steps), mostly wheels. In a flat scene it
  redrives in the plane (`of_the_same_kind`, `Physics::goes_a_step`).
- `goes_on_as` sets one vehicle, `all_go_on_as` tied ones at once, or a trailer is left behind.
- `seems_driven` animates a led one, pushing nothing. `bodies_about` finds what may be shoved. `walks_alone` gives a body only
  while standing; `walks_over_again` shoves nothing.

## Ragdolls

A figure with a `ragdoll` becomes jointed bodies when struck or falling, and returns to its motion on rising (`ragdolls.rs`,
`limbs.rs` of `laurus-physics`):

```toml
[entities.guard]
walker = {}
model.file = "models/figure.glb"
motion.clip = "stand"
ragdoll = { rises_after = 1.5, rises_with = "get-up" }

[entities.guard-head]
parent = "guard"
bone = { joint = "head", width = 0.22 }
```

- **Physics knows no rig**: `Limbs`, `Limb`, `Bends`, `Laid`, `Blow` (`limbs_hold`, `limbs_follow`).
- Made from the rig (`planned`, `plan.rs`): joints reaching `SHARE_OF_THE_HEIGHT_A_LIMB_IS_AT_LEAST`; no lone root, fingers,
  toes. A `bone` overrides (`socket`, `hinge`, `stiff`, sizes, limits). What a `swing` moves is no limb (`motion.md`).
  A head with a `Skull` is a limb even if short, as wide and as high as its skin where no `bone` says.
- Kind by joint name. **No limb weighs under a third of a neighbour**
  (`LIGHTEST_AS_A_SHARE_OF_WHAT_IT_IS_JOINED_TO`): rapier joints give way between unlike masses.
- **Limits are held after the step too** (`kept_together`, `RADIANS_A_LIMB_MAY_GO_PAST_A_LIMIT`), since rapier's carry past on
  hard blows. `MORE_SOLVED_OVER` adds iterations.
- A figure's limbs pass each other (`KeptApart`).
- `pressed_by` serves `struck` and `jolted` (`breaking.md`).
- `is_limp` is set by `go_limp`, `strike`, `struck_over`, `falls_at` (`figures_go_limp`).
- **No pop**: limbs start from the last shown pose and speeds (`Glimpses`); pose is written back through the motion.
- The walker leaves the world while limp (`Limp`) and follows the hips (`limp_figures_lie_and_rise`).
- Rises on `rise`, a leap once still (`who_is_played_rises`) or `rises_after`; eyes are turned back, `rises_over` blends
  (`motion.md`).
- A save keeps limbs (`Lain`, `limp`) and `still_for`; old bare lists lie anew.
- **A ray goes on against a figure's limbs, within its round shape or outside it** (`ragdolls/aimed.rs`: `ray`, `ray_all`,
  `ray_on_limbs`; Rust games call the same) and names the `joint`. `met.entity` is what meeting the round shape would give
  (the walker), and `strike` given a walker strikes the figure it wears.
  - A limb behind something else is not met first. `Past` and layers hold for a hand held wide as for the round shape.
  - **Between the limbs the body is met**, with no `joint`, so a game that asks only whether someone was hit hears it; one
    that wants a limb rays again past that entity.
  - A standing figure is taken where its body stands this step with its joints as the last frame posed them, so at most a
    frame's motion off; a limp one is the step's own `Limbs`. Sweeps and `would_meet` name no limb, and nothing that asks
    `Physics::ray` itself meets a limb.
  - **Outside the round shape** (`held_out.rs`) a figure is looked for by its reach, a sphere about its posed joints, kept
    with its `Posture` until it is posed anew, and padded by its plan's longest limb (`widest_limbs_are_forgotten` on a
    changed `bone` or `swing`). The solver's broad phase finds whose solid is within the widest reach of the ray
    (`owners_near_a_ray`), which `reaches_are_measured` keeps each frame after the posing: about 70 µs a frame for 1000
    standing figures, and under 1 µs a ray that passes none of them.
  - The plan is made once for each rig, its `bone`s and `swing`s (`Shapes`). At most `MOST_FIGURES_A_RAY_LOOKS_THROUGH`
    figures are posed against a ray, nearest first; a ray at one costs about 15 µs in a dev build.
- A still figure may twitch up to `TIMES_AS_FAST_A_LIMB_TWITCHES_AND_STILL_LIES`, or contacts remade on load restart the wait.
- Wind (`wind_blows_on_limbs`, `is_blown_about`) pushes as cylinders, never past air speed, sheltered; a sleeper wakes after the
  wind turns by `METRES_A_SECOND_A_WIND_TURNS_BY_TO_WAKE_A_LIMB`. Fluids float limbs as any body.
- Tests `crates/laurus-physics/tests/limbs.rs`; sample `scenes/ragdoll.toml`.

## What the wind blows

A `body` with `blown` (1 for a blunt thing) is pushed by the `wind` (`winds_push`).

- **It is asked for**, on hinges and ropes too: blown bodies stay awake and old scenes must play as before.
- It is the flags' wind (`Gusts`), at eight points a solid, by the faces turned to it (`Faces`), never faster than the air.
- **What the wind cannot move sleeps**, until its would-be push changes by `SHARE_OF_ITS_WEIGHT_THAT_WAKES_IT`.
- Flat: within the picture (`Physics::laid_down`).
- By the step (`wind_blows_on_bodies`), bit-alike at any rate. A save keeps `has_blown`, or a changed wind lands in other gusts.
- A wind `fluid` pushes everything asked or not. Cost 0.06 ms a step for 100 bodies, 0.65 for 1000.

Sample `scenes/gale.toml`.

## Shelter from the wind

The `wind` reaching a cloth, solved cable, limp figure or blown body is a share from what stands upwind of its middle
(`Physics::upwind_of`, `Upwind`); a cable that only hangs is looked at along its spans (`ropes.md`).

- Seven rays against the wind (`LOOKS_UPWIND`); full shelter within `METRES_A_SHELTER_TAKES_ALL_THE_WIND_WITHIN`, none past
  `METRES_UPWIND_A_SHELTER_IS_LOOKED_FOR`. A downward hit on up-facing ground is no shelter.
- Solids, undrawn-solid `model`s and dense high strewn shelter; `lets_through`, fluids, thin things
  (`NARROWEST_THAT_SHELTERS`) and a shape the place is inside do not. Nothing upwind gives exactly one.
- A model without solid is met by its `Barrier` (`Unsolid::drawn`, `is_passed_by`), as the step has it (`Walls`), so alike at
  any rate; clip-swung parts count at rest, cut-out leaves not at all.
- Strewn takes a share as fog does (`Windbreak`, `Screens`, `Stature`), dropped below `LOWEST_THAT_SHELTERS`, about
  `ABOUT_AS_MANY_LOOKED_AT` plants a strip.
- Flat: solids only. **A body is no shelter to itself** (`Unsolid::itself`), nor what it bears.
- Asked again only when changed (`Upwind::as_it_was`), at most `MOST_ASKED_IN_A_STEP` a step in turns.
- Eased over `SECONDS_TO_COME_INTO_THE_WIND` (first answer at once), `Sheltered`, saved as `sheltered`.
- In `Fixed::Answer` (`shelter_is_looked_for`); limbs feel nothing until known; no wind, nothing asked.
- 100 flags cost about 0.02 to 0.07 ms a step.
