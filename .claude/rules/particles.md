---
paths:
  - "crates/laurus-render/src/particles.rs"
  - "crates/laurus-render/src/particles/**"
  - "crates/laurus-render/tests/particles.rs"
  - "crates/laurus-render/shaders/wafted.slang"
  - "crates/laurus-render/shaders/basked.slang"
  - "crates/laurus-render/shaders/bathed.slang"
  - "crates/laurus-render/shaders/ranked.slang"
  - "crates/laurus-render/shaders/puffed.slang"
  - "crates/laurus-render/shaders/mingled.slang"
  - "crates/laurus-render/shaders/shared/puffs.slang"
  - "crates/laurus-runtime/src/particles.rs"
  - "crates/laurus-runtime/src/particles/**"
  - "crates/laurus-runtime/src/stage/tried.rs"
  - "crates/laurus-runtime/tests/particles.rs"
  - "crates/laurus-editor/src/editor/tests/particles.rs"
  - "crates/laurus-scene/src/parts.rs"
  - "scenes/campfire.toml"
---

# Particles

A `particles` part lets smoke, flames, sparks or dust go where its entity stands. They are worked out and drawn on the
device; the processor keeps a few numbers of each emitter and never one of a particle.

**`murk` or `particles`?** A `murk` is a medium that is there: mist in a hollow, the smoke that hangs in a room. It is
exact, casts and takes shadows, shows beams and may be entered, and costs by how many there are. `particles` are what is
let go, rises, is blown and is gone. A fire has particles above it and a murk under the ceiling.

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
collisions above all.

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

## The passes

They run after the G-buffer is lit and before the picture is made its shown size, and none is there while no particle
is in view: an emitter with none alive changes no pixel (`an_emitter_with_nothing_alive_changes_no_pixel`).

| Pass | Does |
|---|---|
| `wafted` | works out where each is and was, how it looks and how far ahead it is |
| `celled` | the cells of lamps of `render.md`; rasterized lighting has them already |
| `basked` | traced only: the light of the sky and of what is lit about each emitter, as nine harmonics |
| `bathed` | lights each particle once |
| `ranked` | sorts them, farthest first |
| `puffed` | draws them onto two pictures of their own, light and motion |
| `mingled` | lays those over the light, the depth and the motion of the frame |

- **The processor judges emitters, not particles.** `Emitter::ball` holds every place one of its particles can be
  (`no_particle_is_ever_outside_the_ball_an_emitter_is_culled_by`), and one whose ball is out of view is not sent
  (`an_emitter_none_of_whose_particles_can_be_in_view_is_not_drawn`). Whatever moves a particle in `wafted.slang` has to
  be in that ball too.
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
  (`no_more_emitters_are_drawn_than_there_may_be_and_each_keeps_its_slot`). A long plume has one sky. Rasterized
  lighting has the harmonics of its sky, which nothing shades (`render.md`).
- **Haze and fog lie before each as before a surface there** (`a_puff_is_lost_in_fog_as_a_surface_there_is`).
- **They light nothing and shade nothing.** A flame of a hundred overlapping balls is not a light the tree of lights can
  hold still, and the noise of rays that found it would be worse than its absence: hang a `lamp` in the fire, as
  `campfire` does. They throw no shadow on the ground or on one another, and no ray meets them, so a mirror, glass and
  water do not show them.

## Motion

**Every upscaler is handed the motion and depth of what is seen.** `mingled` writes a frame's `Away` and `Motion`
anew, taking the particles' own where they are more than half of what is seen, by what they hide or by how they shine, so
ours and every vendor's need nothing of their own and a spark leaves no trail
(`a_spark_that_flies_leaves_no_ghost_where_it_was`). The denoiser is handed the surfaces without them, since they are laid
on after it. An emitter in view is part of what a frame looked at, so a picture does not settle while they move.
Stars are drawn at the shown size afterwards and dimmed by what is before them.

## In a scene, a script and the editor

- **Scripts have `burst(particles, how_many)`, `start_particles(particles)` and `stop_particles(particles)`**
  (`a_script_bursts_starts_and_stops_them`), and the part's fields. Stopping lets those in the air live out their lives.
- **A pictured one is waited for as a sprite is** and `PicturesOfParticles` holds each picture once.
- **In the editor what is chosen plays**, or hangs from what is chosen, and all else stands as it begins
  (`in_a_world_that_stands_still_only_what_is_chosen_goes_on`,
  `a_chosen_emitter_plays_in_the_viewport_and_leaves_the_scene_as_it_was`). One that only bursts bursts again a while
  after the last is gone. An emitter has a mark in the viewport, since a click on what it lets go finds what is behind
  (`an_emitter_with_nothing_to_be_seen_is_chosen_by_its_mark`).
- `scenes/campfire.toml` is a fire with its smoke and sparks at dusk, to look at any of this with; `--times` says
  how many were drawn and left out.

## What they cost

At 1920x1080 on the development machine (RDNA 4), `campfire` with 259 particles, in ms of the device. A still picture that
settles is not filtered, and what is played is mingled twice, for the picture shown and for what the still one goes on from:

| | `wafted` | `basked` | `bathed` | `ranked` | `puffed` | `mingled` | all |
|---|---|---|---|---|---|---|---|
| Traced, still | 0.010 | 0.075 | 0.014 | 0.062 | 0.216 | 0.107 | 0.49 of 3.2 |
| Traced, played | 0.010 | 0.066 | 0.014 | 0.068 | 0.203 | 0.134 | 0.50 of 7.8 |
| Rasterized, played | 0.008 | | 0.014 | 0.070 | 0.214 | 0.056 | 0.36 of 1.2 |

**What they cover is what they cost, not how many they are.** With 63 thousand alive, all but `puffed` took 0.3 ms
together; `puffed` took 21 to 27, since 28 thousand of them were balls of smoke up to 3 m across before the eye. So a
thick smoke is fewer and larger ones, and sparks are free.
