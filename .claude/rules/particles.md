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

A `particles` part lets smoke, flames, sparks or dust go where its entity stands. The device works them out and draws
them; the processor keeps a few numbers an emitter and never one of a particle.

**`murk` or `particles`?** A `murk` is a medium that is there: it casts and takes shadows, shows beams and may be
entered. `particles` are what is let go, rises, is blown and is gone.

**One emitter or an effect?** The part is one emitter. Several that let one another go, a look of more than three
moments or values given by name are a file of nodes an `effect` plays (`effects.md`).

## The part

- **Units of the world**: metres, seconds, `nits`. `weight` is times a stone's (negative rises); `drag` slows and
  hands them to the scene's `wind`.
- **A look is three moments** (`young`, `ripe`, `old`), chosen over a curve: plain fields, so inspector, scripts and
  prefabs know them unaided.
- `picture` may be a sheet played once over a life; with none each is a soft ball.
- **`number` is all the chance there is**: same number, same result on every machine.

## Simulated without being kept

**A particle's place follows from birth and age in one step** (`placeAt`), so there is no state on the device, any
frame rate gives the same place and the place a frame before is exact. What depends on the path each went needs
*Meeting what is around them*.

- **The processor keeps a `Trail`** of knots (births, the emitter's place, the wind's sums), going on by the fixed step
  alone (`particles_let_go`).
- A knot that says nothing new is not kept: a steady emitter keeps two for ever, at most `MOST_KNOTS`.
- An unseen emitter costs its trail only. `already_going` begins it with a life, and the wind, behind it.
- **How a particle lives is read from the part as it is now**; where and when it was let go is kept.
- **A burst is a count that only rises** (`let_go`), so saves and the network carry it. A loaded save begins its
  trails anew.

## Carried by their emitter

`carried` makes what is aloft go with its entity, as a glow about a sword. Still nothing is kept of a particle.

- **The processor writes every knot with the emitter's place and turn of now** (`written`), births, ages and the wind's
  sums unchanged, so a birth is found as ever. Weight and wind still act in the directions of the world.
- **The emitter of a frame before is told beside it** (`Emitted`), and a birth is taken back to it (`carriedBack`) to
  find where one was: the motion written is the emitter's. One not seen a frame before is taken to have stood still.
- Swirls are asked in the emitter's own place (`stirredAt`), so they do not boil as it moves.
- The culling ball is about where the emitter is now alone.
- **Not heeded where one `strikes`**: a strike is met by launches kept on the card. The log says so once; a flat scene,
  which passes all, heeds it. Drops of a splash are never carried.
- One that is not carried is the same to the bit.

## Meeting what is around them

`strikes`: `passes` (default), `bounces`, `slides`, `stays` or `goes`. One that does not ask is the same to the bit
whatever is beside it.

**What is kept is a `Flight` each on the card** (96 bytes, per eye): the last launch, strike and what it lies on.
Between strikes it flies by the same formula from that launch, so only the stretch since is traced; tracing from birth
would cost a life of rays, and a door opening now would change old strikes. The list is rewritten from the last, found
by birth number: nothing handed out, compacted or read back.

- **Things are met by rays through the traced world**, in view or not: glass stops them, cut-outs do not, water is met
  from above only; murk and particles never. Nothing asks physics. These rays are not in the picture of rays.
- One born inside a block comes out: backs of blocks, ground, water and fills are left, single sheets stop both sides.
- **Stretches are cut at fixed steps, never frames** (`seconds_a_step`); the rest up to the moment shown is traced to
  be shown and not kept. Within 5 mm after 4 s at any frame rate, not to the bit.
- **An emitter coming into view is gone through again from each birth**, and so on a change while no time passes (the
  editor). Bounded by `MOST_STRETCHES_AT_ONCE` and `MOST_STRETCHES_OF_ONE`, past which stretches take more steps.
- What slides spreads a little by chance. One too slow to bounce slides.
- **What stays lies flat on its triangle and goes with it**; it falls when the thing goes, and is gone at
  `CARRIED_AT_MOST` metres, as the culling ball must end. What moves by the shader alone (sprigs, waves) does not carry
  it.
- **What strikes tells the picture and nothing else.** `splashes` names an entity whose particles go at each strike,
  from the kept strike, at most `MOST_STRIKES_TOLD` places; one with no place is left out whole. Splash drops meet
  nothing.
- **Marks of drops are `stays`, not `leave_mark`**: entities would need strikes read back late. So no strike is saved,
  a guest's drops fall where their card has them, and a game that must know asks a ray.
- A flat scene passes all, and the log says so: sprites and tiles are not traced.
- For very many short drops `goes` costs least.

## The passes

After the G-buffer is lit and before the picture takes its shown size; none with no particle in view.

| Pass | Does |
|---|---|
| `wafted` | where each is and was, how it looks, how far ahead |
| `fallen` | the same for rain and snow (`weather.md`) |
| `flown` | the same for those that meet things, with rays |
| `splashed` | what those let go where they struck |
| `celled` | the cells of lamps of `render.md` |
| `basked` | traced only: sky and lit surroundings per emitter, nine harmonics |
| `bathed` | lights each particle once |
| `ranked` | sorts, farthest first |
| `puffed` | draws light and motion onto pictures of their own |
| `mingled` | lays those over the frame's light, depth and motion |

- `flown` and `splashed` run only while something asking is in view; those not asking come first in the list. With
  `stays` in view `bathed` and `puffed` run as variants.
- **The processor judges emitters, not particles.** Whatever moves a particle in `wafted.slang` must be inside
  `Emitter::ball`, or it is culled. A striker's ball has room for bounces, carry and splashes; what leaves is not shown.
- **Bounded**: `MOST_EMITTERS` and `MOST_PARTICLES`, nearest first; the rest told in `ParticlesDrawn` and logged once.
- **Sorted** (bitonic), as order-independent blending gets flames in smoke wrong.
- Soft where they meet a surface; one under a pixel is drawn wider and thinner, so sparks do not flicker.

## Light

- **Each is a soft ball, lit once a frame from five sides**, more coming through from behind the less it hides.
- One that hides all, facing light and eye, is as bright as a surface of its colour, within 2%.
- **Sun and lamps send four rays a particle in either lighting**: shadow maps are drawn only where surfaces need them.
- **Sky and bounce are gathered per emitter** (64 paths a frame, averaged over 64 frames, in a slot kept while seen),
  so a long plume has one sky.
- Rasterized, each asks the probes (`render.md`, *Probes*) where it is, as does the fog before it. A probe knows the
  light behind too broadly (dark side 1.46 of traced). Past the probes it has the open sky.
- Haze and fog lie before each as before a surface.
- **They light and shade nothing** and no ray meets them (no mirror, glass or water shows them): the tree of lights
  cannot hold a hundred flames still. Hang a `lamp` in a fire.

## Motion

**Upscalers are handed their motion and depth**: `mingled` writes `Away` and `Motion` anew where particles are more
than half of what is seen, so a spark leaves no trail, and a striker's motion reaches no further back than its last
strike. The denoiser gets surfaces without them. An emitter in view keeps a picture from settling. Stars are drawn
after and dimmed by what is before them.

## In a scene, a script and the editor

- Scripts have `burst`, `start_particles` and `stop_particles`; stopping lets those aloft live out.
- Pictures are waited for as sprites are (`PicturesOfParticles`).
- **In the editor only what is chosen (or hangs from it) plays**; all else stands as it begins. An emitter has a
  viewport mark to choose it by.
- A splash's entity has `plays` off; its `burst` is the count a strike.
- `scenes/campfire.toml` and `scenes/spray.toml` show all of it; `--times` says how many were drawn and left out.

## What they cost

`campfire` (259 particles) is about 0.5 ms of the device at 1080p (RDNA 4).

- **What they cover costs, not how many**: 63 thousand took 0.3 ms outside `puffed`, which took 21 to 27 for big smoke
  balls before the eye. Thick smoke is fewer and larger; sparks are free.
- Meeting costs a ray or two a particle a frame (`flown` 0.07 ms at most for 30 thousand); not asking costs nothing.
  The frame an emitter comes into view traces a whole life of steps (up to 1.3 ms). Not timed in a heavy world.
