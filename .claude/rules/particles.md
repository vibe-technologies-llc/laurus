---
paths:
  - "crates/laurus-render/src/particles.rs"
  - "crates/laurus-render/src/particles/**"
  - "crates/laurus-render/tests/particles.rs"
  - "crates/laurus-render/tests/strikes.rs"
  - "crates/laurus-render/shaders/wafted.slang"
  - "crates/laurus-render/shaders/flown.slang"
  - "crates/laurus-render/shaders/splashed.slang"
  - "crates/laurus-render/shaders/basked.slang"
  - "crates/laurus-render/shaders/bathed.slang"
  - "crates/laurus-render/shaders/ranked.slang"
  - "crates/laurus-render/shaders/puffed.slang"
  - "crates/laurus-render/shaders/mingled.slang"
  - "crates/laurus-render/shaders/shared/puffs.slang"
  - "crates/laurus-render/shaders/shared/wafting.slang"
  - "crates/laurus-render/shaders/shared/flights.slang"
  - "crates/laurus-runtime/src/particles.rs"
  - "crates/laurus-runtime/src/particles/**"
  - "crates/laurus-runtime/src/stage/tried.rs"
  - "crates/laurus-runtime/tests/particles.rs"
  - "crates/laurus-editor/src/editor/tests/particles.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "scenes/campfire.toml"
  - "scenes/spray.toml"
---

# Particles

A `particles` part lets smoke, flames, sparks or dust go where its entity stands. They are worked out and drawn on the
device; the processor keeps a few numbers of each emitter and never one of a particle.

**`murk` or `particles`?** A `murk` is a medium that is there: mist in a hollow, the smoke that hangs in a room. It is
exact, casts and takes shadows, shows beams and may be entered, and costs by how many there are. `particles` are what is
let go, rises, is blown and is gone. A fire has particles above it and a murk under the ceiling.

**One emitter or an effect?** The part is one emitter, said in fields. Several that let one another go, a look that follows
more than three moments, or what a scene or a script gives by name is a file of nodes that an `effect` part plays (`effects.md`).

## The part

- **It is written in units of the world**: metres, seconds, and what glows in `nits` under the scene's exposure, in the
  colour beside it. `weight` is times a stone's, negative for what rises, and `drag` both slows them and hands them
  to the scene's `wind`, so what has none is not blown.
- **A look is three moments**, `young`, `ripe` and `old`, each a size, a colour, an opacity and a glow, with `ripe` saying
  when the middle one is. Three were chosen over a curve of any length: they are plain fields, so the inspector,
  scripts and prefabs know them with nothing written for them.
- **`picture` is one of them or a sheet** of `columns` by `rows`, played once over a life
  (`a_sheet_of_frames_is_played_once_over_a_life_and_nothing_is_left_after_it`). With none each is a soft ball, eaten at
  its edge as far as it is `ragged`. `streaks` draws each out along so many seconds of its way.
- **`number` is all the chance there is**: the same number does the same on every machine, every time.

## Simulated without being kept

**Where a particle is follows from its birth and its age in one step** (`placeAt`): thrown, falling and dragged is solved
exactly, the wind is a difference of two sums and the swirl of the air a lookup. So there is no state on the device:
nothing to seed, run ahead, compact, keep across a cut or read back; the same place comes out at any frame rate, and
the place a frame before, which motion needs, is as exact. What it gives up is whatever depends on the way each one went,
so an emitter whose particles are to meet things keeps a little of each, and it alone (*Meeting what is around them*).

- **What the processor keeps is a `Trail`** (`trail.rs`), knots of when, how many had been born, where the emitter stood
  and how it was turned, and the two sums of the wind. It goes on by the fixed step alone (`particles_let_go`), so it stops
  with the game's clock (`a_game_paused_leaves_every_particle_where_it_is`) and is the same however long the frames are
  (`the_same_is_let_go_however_long_the_frames_are_and_every_time`). A frame between two steps is shown between them.
- **A knot that says nothing new is not kept.** An emitter that stands and lets go evenly has two, for ever
  (`what_lets_go_steadily_keeps_two_knots_and_as_many_alive_however_long_it_goes`), the older no further back than a
  life, so what the device is told is as exact after a day as at first; one that flies about and bursts has
  at most `MOST_KNOTS`, losing the one that matters least, and counts right all the same
  (`what_flies_about_and_bursts_keeps_no_more_knots_than_there_may_be_and_counts_right`).
- **An emitter goes on unseen at the cost of its trail**, and one that comes into view is where it would have been.
  `already_going` begins it with a life behind it
  (`what_is_going_already_is_seen_whole_in_the_first_frame`), the wind too
  (`the_wind_carries_what_the_air_drags_as_if_it_had_always_blown`).
- **How a particle lives is read from the part as it is now**, so changing `speed` or `drag` in a game moves those in the
  air. Where and when each was let go is kept.
- **A burst is a count that only rises** (`let_go`): it is a field like any other, so saves and the network carry it with
  nothing of their own. A loaded save begins its trails anew, as if they had gone for long.

## Meeting what is around them

`strikes` says what one does where it strikes something: `passes`, which is nothing at all and what a part does unless asked,
`bounces`, `slides`, `stays` or `goes`. A drop goes and splashes, a spark bounces, a leaf or ash stays, smoke slides along a
ceiling. `keeps_along` and `keeps_against` are the shares of its speed it keeps
(`what_bounces_keeps_the_shares_of_its_speed_that_are_said`), `solid` how much of its size is hard, and `most_strikes` how often
it may before it is gone. One that asks and strikes nothing flies as one that does not ask, and one that does not ask is the same
to the bit whatever is beside it (`what_meets_nothing_flies_as_if_it_had_not_asked_and_what_does_not_ask_is_the_same_to_the_bit`).

**What is kept is a `Flight` for each on the card**: its last launch (where, how fast, at what age, how often it has struck and what
it does now), where it was shown, its last strike, and what it lies on. Between two strikes it goes by the very formula of the others, from that launch
and not from its birth, so only the stretch it went since is traced. Tracing the whole way from birth every frame would keep
nothing, but cost a life of rays for each, and a door that opens now would change what struck it long ago. The list is written
anew from the one before it, each found by the number of its birth, so nothing is handed out, compacted or read back. It is 96 bytes for
each, and every eye has its own.

- **Things are met by rays through the traced world**, whether or not they are in view
  (`drops_thrown_at_a_wall_strike_it_and_none_is_seen_behind_it_though_the_wall_is_not_in_view`,
  `what_strikes_a_wall_behind_the_eye_comes_back_before_it`). What is solid to them is what is solid to the eye: glass stops them, what is
  cut out of a leaf does not, and water is met from above (`a_pane_stops_them_and_a_surface_cut_away_does_not_and_water_is_met_from_above_alone`).
  Murk and other particles are never met. Nothing here asks the physics, so what has no `solid` stops them as well.
  These rays are cast for no pixel, so the picture of rays (`render.md`) does not count them.
- **One let go inside a block comes out of it** (`what_is_born_inside_a_block_comes_out_of_it_and_strikes_another_from_outside`): a back that is met
  with another back behind is a block one is in, and is left. The backs of ground, of water and of what is filled are left always, those of a
  single sheet never, so a sheet stops them from both sides.
- **Stretches are cut at the fixed steps of the game, never at frames** (`seconds_a_step`). What is left from the last step to the moment shown
  is traced each frame to be shown and is not kept, so what a frame happened to see decides nothing. After four seconds of
  bouncing about a room one is within 5 mm of the same place at 24, 30, 60, 144 and 250 frames a second and when it is seen only at the end
  (`what_flies_strikes_at_the_same_places_at_every_frame_rate_and_when_it_is_seen_only_at_the_end`). It is not to the bit, since a surface is
  met from another eye by numbers rounded otherwise, and things that move are met where a frame has them. A pause takes no steps.
- **An emitter that comes into view is gone through again from each birth**, at the same cuts, through the world as it now stands, so nothing pops or
  begins late. Its flights are held as long as it is seen. The same is done when a field of it, or the place of anything, changes while no time
  passes, which is what the editor does
  (`a_wall_that_is_moved_while_no_time_passes_is_struck_where_it_now_stands`). It is bounded by `MOST_STRETCHES_AT_ONCE` and `MOST_STRETCHES_OF_ONE`, past which the stretches are
  made of more steps, and curves are cut across.
- **What slides goes along the surface**, turned a little by chance so that smoke spreads where it strikes
  (`smoke_spreads_along_the_ceiling_it_rises_against_and_none_goes_through`), keeps `keeps_along` of its speed with every second and leaves at an
  edge. One that bounces too slowly to leave in a step slides.
- **What stays lies flat on what it struck and goes along with it**, by the triangle it is on, so on a figure in motion too
  (`what_stays_goes_along_with_the_thing_it_struck`). Its three moments are then how a mark spreads and dries. Once that thing is gone it
  is let go and falls (`a_door_that_is_shut_stops_them_and_one_that_opens_lets_go_what_lay_on_it`). It fades as it is carried and is gone at
  `CARRIED_AT_MOST` metres, since the ball that culls its emitter has to end somewhere. Sprigs and waves move by the shader alone, so what lies there keeps its place in the world.

**What strikes tells the picture and nothing else.** `splashes` names an entity whose `particles` are let go at each strike, as many as its `burst`,
outward from what was struck (`what_strikes_lets_a_splash_go_outward_from_what_it_struck_and_no_more_than_there_may_be`). They are worked out from
the strike that is kept, with nothing read back. There are places for `MOST_STRIKES_TOLD` of them at most, within `MOST_PARTICLES`; a strike whose place
another's splash still has is left out whole, so none is cut short. Drops of a splash meet nothing.

- **Marks of drops are what `stays`, not `leave_mark`**: entities are few, are saved and told over the network, and to make them the strikes would have to be read back
  a frame or two late. So nothing of a strike is in a save, a guest's drops fall where that guest's card has them, and a game that has
  to know what was hit asks a ray itself.
- **A flat scene refuses it**: its sprites and tiles are not in the traced world. All pass there, and the log says so as the emitter begins
  (`in_a_flat_scene_none_meets_anything`).
- **For very many short-lived drops**, such as rain, `goes` costs least: a flight that is over traces nothing.

## The passes

They run after the G-buffer is lit and before the picture is made its shown size, and none is there while no particle
is in view: an emitter with none alive changes no pixel (`an_emitter_with_nothing_alive_changes_no_pixel`).

| Pass | Does |
|---|---|
| `wafted` | works out where each is and was, how it looks and how far ahead it is |
| `fallen` | the same for the rain and the snow of a scene's weather (`weather.md`) |
| `flown` | the same for those that meet things, with the rays of the stretch they went |
| `splashed` | what those let go where they struck |
| `celled` | the cells of lamps of `render.md`; rasterized lighting has them already |
| `basked` | traced only: the light of the sky and of what is lit about each emitter, as nine harmonics |
| `bathed` | lights each particle once |
| `ranked` | sorts them, farthest first |
| `puffed` | draws them onto two pictures of their own, light and motion |
| `mingled` | lays those over the light, the depth and the motion of the frame |

- **`flown` and `splashed` are there only while something that asks is in view**, and those that do not ask come first in the
  list, so `wafted` knows of none of it. Where something that `stays` is in view, `bathed` and `puffed` run as variants that know of what lies flat.
- **The processor judges emitters, not particles.** `Emitter::ball` holds every place one of its particles can be
  (`no_particle_is_ever_outside_the_ball_an_emitter_is_culled_by`), and one whose ball is out of view is not sent
  (`an_emitter_none_of_whose_particles_can_be_in_view_is_not_drawn`). Whatever moves a particle in `wafted.slang` has to
  be in that ball too. The ball of one that meets things has room for how it is thrown back, carried and splashes, and what would still
  leave it is not shown (`no_particle_that_meets_things_is_ever_outside_the_ball_an_emitter_is_culled_by`).
- **A frame is bounded**: `MOST_EMITTERS` in view and `MOST_PARTICLES` alive in them, nearest first. What is past it is
  left out, told in `ParticlesDrawn` and said once in the log
  (`as_many_are_drawn_as_live_and_the_most_there_may_be_are_those_nearest`).
- **They are sorted, not blended without order**: every one has an opacity of its own and flames lie in smoke, which the
  ways of blending out of order get wrong. A bitonic sort in blocks that fit a group
  (`what_is_nearer_lies_over_what_is_farther_however_many_there_are`).
- **They are soft where they meet a surface** by how deep a ball each is, and thin away before the eye
  (`a_puff_behind_a_surface_is_not_seen_and_one_half_in_it_is_half_there`). One narrower than a pixel is drawn wider and
  thinner, so a far spark does not flicker.

## Light

- **Each is a soft ball, lit once a frame from five sides** and shaded across by them. Light at an angle to a side counts
  by the cube of half of one more than its cosine: a white wall's answer facing the light, and round the edge of
  it. The less it hides the more comes through from behind.
- **Facing the light and the eye, one that hides all is as bright as a surface of its colour**, by paths and by raster, by
  a lamp and by the sun, to within 2%
  (`a_puff_is_as_bright_as_a_surface_of_the_same_reflectance_lit_and_seen_from_the_same_side`). It measured 1%.
- **Sun and lamps send four rays each to a particle**, whichever way the scene is lit, so smoke is dark in a shadow;
  the lamps are those of its cell. Rasterized lighting traces here because a map of depths is only drawn where a
  surface needs it, and thousands of rays are cheap.
- **Sky and what is lit round about are gathered an emitter at a time**, 64 paths a frame and 512 in the first, averaged
  over 64 frames in a slot it keeps while it is seen
  (`no_more_emitters_are_drawn_than_there_may_be_and_each_keeps_its_slot`). A long plume has one sky.
- **Rasterized, each particle asks the probes** (`render.md`, *Probes*) from where it is, along each of its sides, as a surface
  there would, and so does the fog before it. So smoke goes dark as it drifts indoors, and one plume may be bright below and dim
  above. In a room lit by a lamp it has 0.89 of the light it has traced, by day through a window 0.97 to 1.00 on the sides that face
  the window or lie across from it and 1.46 on the dark side, where a surface held up there has as much too: a probe knows the light
  behind it too broadly (`a_puff_in_a_room_is_lit_by_what_the_walls_give_back_as_traced`,
  `a_puff_in_a_closed_room_takes_no_light_of_the_sky`). Past the probes, and in an effort without bounces, it has the harmonics of the open sky.
- **Haze and fog lie before each as before a surface there** (`a_puff_is_lost_in_fog_as_a_surface_there_is`).
- **They light nothing and shade nothing.** A flame of a hundred overlapping balls is not a light the tree of lights can
  hold still, and the noise of rays that found it would be worse than its absence: hang a `lamp` in the fire, as
  `campfire` does. They throw no shadow on the ground or on one another, and no ray meets them, so a mirror, glass and
  water do not show them.

## Motion

**Every upscaler is handed the motion and depth of what is seen.** `mingled` writes a frame's `Away` and `Motion`
anew, taking the particles' own where they are more than half of what is seen, by what they hide or by how they shine, so
ours and every vendor's need nothing of their own and a spark leaves no trail
(`a_spark_that_flies_leaves_no_ghost_where_it_was`). One that meets things is told from where it was shown, and drawn out no
further back than its last strike, so neither goes through what it bounced off
(`a_spark_that_bounces_leaves_no_ghost_where_it_was_nor_beyond_what_it_struck`). The denoiser is handed the surfaces without
them, since they are laid on after it. An emitter in view is part of what a frame looked at, so a picture does not settle while they move.
Stars are drawn at the shown size afterwards and dimmed by what is before them.

## In a scene, a script and the editor

- **Scripts have `burst(particles, how_many)`, `start_particles(particles)` and `stop_particles(particles)`**
  (`a_script_bursts_starts_and_stops_them`), and the part's fields. Stopping lets those in the air live out their lives.
- **A pictured one is waited for as a sprite is** and `PicturesOfParticles` holds each picture once.
- **In the editor what is chosen plays**, or hangs from what is chosen, and all else stands as it begins
  (`in_a_world_that_stands_still_only_what_is_chosen_goes_on`,
  `a_chosen_emitter_plays_in_the_viewport_and_leaves_the_scene_as_it_was`), what meets things as well
  (`a_chosen_emitter_whose_particles_meet_things_plays_as_any_other_does`). One that only bursts bursts again a while
  after the last is gone. An emitter has a mark in the viewport, since a click on what it lets go finds what is behind
  (`an_emitter_with_nothing_to_be_seen_is_chosen_by_its_mark`).
- **A splash's entity lets nothing go itself**: it stands with `plays` off and its `burst` is the count of a strike.
- `scenes/campfire.toml` is a fire with its smoke and sparks at dusk, and `scenes/spray.toml` a pipe that sprays a wall, with drops that
  splash, leave it wet and run down it, sparks that bounce and smoke that parts at a slab, to look at any of this with; `--times` says
  how many were drawn and left out.

## What they cost

At 1920x1080 on the development machine (RDNA 4), `campfire` with 259 particles, in ms of the device. A still picture that
settles is not filtered, and what is played is mingled twice, for the picture shown and for what the still one goes on from:

| | `wafted` | `basked` | `bathed` | `ranked` | `puffed` | `mingled` | all |
|---|---|---|---|---|---|---|---|
| Traced, still | 0.010 | 0.075 | 0.014 | 0.062 | 0.216 | 0.107 | 0.49 of 3.2 |
| Traced, played | 0.010 | 0.066 | 0.014 | 0.068 | 0.203 | 0.134 | 0.50 of 7.8 |
| Rasterized, played | 0.008 | | 0.050 | 0.070 | 0.214 | 0.056 | 0.40 of 1.6 |

Asking the probes is 0.04 of `bathed` rasterized, for 259 particles as for 50 thousand.

**What they cover is what they cost, not how many they are.** With 63 thousand alive, all but `puffed` took 0.3 ms
together; `puffed` took 21 to 27, since 28 thousand of them were balls of smoke up to 3 m across before the eye. So a
thick smoke is fewer and larger ones, and sparks are free.

**Meeting things costs a ray or two a particle in a frame, and one that does not ask pays nothing**: `flown` and `splashed` are not in its
frame. In ms of the device at the same size, played at sixty frames a second among a few models, drops of 12 mm that fall four metres and
live two seconds, over what the passes above take for as many that pass through:

| | `flown`, 1 000 | `flown`, 30 000 | the frame they come into view, 1 000 | 30 000 |
|---|---|---|---|---|
| `passes` | 0 | 0 | 0 | 0 |
| `goes` | 0.016 | 0.022 | 0.15 | 0.28 |
| `stays` | 0.018 | 0.028 | 0.15 | 0.30 |
| `bounces` | 0.028 | 0.036 | 0.61 | 0.62 |
| `slides` | 0.039 | 0.070 | 0.96 | 1.28 |

`splashed` adds 0.015 where each of the 30 000 that goes lets four drops go. The frame an emitter comes into view traces up to a whole life of
steps for each. A world of more triangles makes each ray dearer, and none of it has been timed in one.
