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

- **A `water` part is a level sheet** (`wide`, `long`, `colour` left after `clear` metres, `murky`, `ripples`), its shore
  wherever ground comes through; `Waters` remakes it on change. What floats is a `fluid` beside a `solid` (`physics.md`), on
  its entity or below.
- **Water is a filled solid with no floor** (`Inside::Filled`, `render.md`) with `waves`; light is tinted by distance, not by
  the surface.
- **Water within water is one water** (`struckWithin`, `WatersCrossed`, `Ray::water`): a path passes other faces until it
  leaves the one it entered (`looksUp` once). Shadow rays take the dimmest, not the sum, and only the highest face is seen and
  lifts. **Where one water at most lies the programs know no second** (`KNOWS_ONE_WATER_AT_MOST`, `Watered`), as an untaken
  branch still cost a twentieth of `lit`.

## Waves

- **One sum gives height to eye and to what floats** (`sea.rs`, `SeaNow::lifted` and `heightOfTheWaves`), within 15 mm
  (`the_water_that_is_drawn_stands_as_high_as_the_water_that_is_felt`).
- **Only waves over a metre lift the sheet** (`LIFTS_FROM`); shorter only lean it, or lattices need centimetres.
- **Fixed trains, 64 m to 3 cm**: the wind only weighs them, so changes are smooth; phases are worked in doubles from elapsed
  time, never accumulated; steepness after Cox and Munk.
- **`MOST_WAVES` is large since few show as a lattice** (48 did, 128 do not); long carry short (`CARRIES_THE_SHORTER_BY`).
- **Wind patches** (`ruffledAt`, `gusting`) raise only sub-metre waves, so nothing felt changes. Rain rings it under open sky
  (`weather.md`).
- **What a pixel cannot resolve becomes roughness** (`roughenedBy`). A wave that would mirror what is below is tipped up
  (`mirroringWhatIsAbove`), else a sixth of light is lost near the eye.

## The sheet that heaves

- **A wind-lifted sheet is a lattice about the eye** (`Swell`, `lines_about`), coarser with distance, lines at whole multiples
  in the sheet's metres so none slides; waves with under four lines fade to leaning.
- **It is bent as a body** (`bent.slang`), both frames' waves on this lattice so motion vectors are vertical motion.
- A calm or tilted sheet is two triangles. Water casts no map shadow (`heaved_anew`).

## Shores

- **A windy sheet is sounded** (`Soundings`, `shore.rs`): depth, time to land by `goes_as_fast_as`, direction, nearest
  standing thing. Over 3 km it is tiled (`Coast`, `tiles_told_of`) only where still things break the water, each from its own
  margin, the sea eased open from 128 to 230 m so tiles meet within 1 cm; well-inland tiles are land, or crests would come up
  through plains.
- **Still solids make shores** (`Physics::still_between`); a place is dry where the first face above looks up or first below
  looks down (a bridge is none). Only land of `SQUARE_METRES_OF_LAND` draws waves; no wave breaks in a windless pool.
- **Trains that feel bottom give height to rollers** (`open_at`, `Surf`): fixed periods with crests at equal time-to-land, so
  they turn, crowd and slow, capped by `HIGHEST_FOR_ITS_DEPTH` and breaking above.
- **One sum on both sides** (`Surf`, `surgedAt`), memoryless, so only the clock is told (within 2 cm at worst).
- **The map is laid on a thread and taken up a fixed number of steps later** (`Shores`, `AllSounded`), as nav tiles, so tapes
  agree; the first is waited for.
- **A world with no step has its shore too** (`Groundwork`), so editor and stills show surf.

## Rivers

- **A `river` runs through its child `point`s by `rank`** (`wide`, `deep`, `speed`); it digs nothing: a `road` with `sinks` a
  little over `deep` digs the bed, and the river is made a little wide.
- **`Course` is the one shape** (`river.rs`): stations every 1.5 m on the `Rail`, level across but in sharp bends, never rising
  (`a_river_never_runs_up_whatever_its_points_say`); drawn and felt within 3 cm (`ribbons_down`).
- **A sharp bend does not fold** (`Bank`): each place belongs to one station, height between all as near.
- **Confluences and forks are by ends** (`courses`): an end in another's water is brought just under its face, backed up
  before, nothing said in the scene; rivers over bridges are left, and far regions' rivers count.
- **It pushes as any `fluid`** (`Flow::down`), walkers too.
- **Over another water only the higher lifts** (`is_outdone`, `shown_of`): end a river a hand under the lake, drawn on under
  so no trough bares it, with the lake's `colour` and `clear`; equal heights count once.
- **Its face is leanings only** (`ranTo`, `running.slang`), by ribbon coordinates in metres; steep falls are white.
- **It is white at what stands in it** (`Whitened`, `rapids.rs`, `Rapids`): reaches of 100 m sounded like shores, foam against
  and behind obstacles and banks, none under 0.4 m/s. Seen, not felt.
- **It runs on the sea's clock, no wind**, all coming round in `SECONDS_OF_A_ROUND` (4096 s) so no number grows. Drawn in
  100 m stretches for precision. No surf or wave height; rings lean only.

## Rooms that hold an amount

- **A `basin` holds cubic metres** (`basins.rs`, `holds`): level follows, so only one number is set, saved and told. One part,
  not solid plus fluid plus water. Overflow is gone.
- **Volume by height is measured from still solids** (`Measure`, `Columns`): columns of 0.1 m or wider, 40 000 at most, only
  what joins the box's middle, so draw the box into the walls. A box with no solid, or carried, is a plain level box.
- **Left out**: room taken by floaters, trapped air, ceiling pressure, momentum; levels come to one and never pass.
- **An `opening`** (`wide`, `high`, `from`, `to`, `Mouth`) joins basins, `water` (without waves), `river` or nothing;
  unsaid ends take the basin it hangs from or ahead within half a metre. Sea and outside are endless.
- **Open by `open` less what solids below `closed_by` cover** (`Outline`), with 3 cm play counted shut; a leaf half a metre off
  shuts nothing.
- **Flow is Torricelli, 0.61 per strip by head** (`runs_between`).
- **Nothing swings or is lost**: openings go in id order, each limited by what is above the sill, room and equal levels, so
  rings of rooms are stable and keep litres. Levels rest within a micrometre; half a millimetre over a sill stops.
- Floating uses the fluids (`Flow::in_a_room`); beside rivers and sea the highest lifts; a level crossing half a millimetre
  wakes what lies there. Streams push before, behind and below an opening (`Ran::velocity_at`).
- **`keeps_out` makes a place dry below the sea.**
- **A broken vessel runs out**: a basin on or below a `breaks` gets five openings, shut by holding pieces.
- **A `gauge`** tells `rises` and `falls` (2 mm hysteresis) once, `is_under` keeping saves from repeating. Scripts:
  `water_level`, `water_over`, `water_through` (`flooding.rs`).
- **By the step**, to the bit; a room holds still in its first seen step, so a loaded game is one step behind.
- **Who joined runs no water** (`are_told_of`): amounts come in parts, levels ease there.
- 200 rooms cost 0.25 ms a step over dry ones (`what_a_step_with_many_rooms_costs`); things are held only against waters over
  their own ground (`stands_over_the_ground_of`, `Round`).

### Seen

- A room's water is a sheet (`Waters::follow_the_rooms`), moved without remaking; still it is two triangles, stirred it takes
  rings and foam. An eye under its level is under water; not in a `keeps_out` cave under the sea, where a passing sea sheet is
  still seen.
- **Water above the lower level falls as a sheet or rope** (`Falling`, `Falls`), dressed as a river, reshaped only on ~12%
  change; it meets nothing and splashes no drops. Where it lands it foams (`Ran::foams`).
- Left out: walls never stay wet after (`weather.md`); non-box rooms are several boxes with wide openings; flat scenes seen
  from above run no water. Sample `scenes/lock.toml`.

## Rings and wakes

- **What moves presses the face, answered as deep water** (`Rings`, `rings.rs`): 64 m about the eye at 1/8 m, by Fourier
  transform (`rippled.slang`, `rolled.slang`, `ringed.slang`). A spring lattice was refused: one speed for all lengths.
- **Exact at any step**, one round a frame, damped never fed, pressing and height capped.
- **Cells belong to the world** (`wrapped`, `stirredAt`), a torus the eye goes about on, so a wake stays put.
- **`Stirs` tells what presses, per step** (`waters_are_stirred`): bodies and walkers, less the deeper; too deep
  (`LEAST_DRAUGHT_THAT_SHOWS`, `LEAST_CHURN_THAT_SHOWS`) is not told. Six seconds are kept for a new or moved eye.
- **Running water carries its rings** (`drift` of a `Round`), so a drifting raft leaves no wake and who stands does; one drift
  per field, so bends err a little.
- **No cost when still** (`lies_still` for 12 s, or nothing within 48 m).
- **Wakes rock what floats, computed where felt** (`Wakes`, `sea/wake.rs`), from `Stirs` alone, the same law as drawn (within
  an eighth), since the drawn field follows the eye and felt must not.
- **Felt as a plane through the rider** (`Ridden`) by hull, screws and rudders, never its own trough; rivers' rings only lean.
- Only movers over 1 m and 0.1 cubic metres count, eight at most; under 1 cm nothing is kept awake.
- **What floats asks only rings that reach it** (`Wakes::near`, `Ringing::reaches`), same to the bit
  (`what_it_costs_to_be_rocked_by_wakes`).
- **A piece of what broke is rocked and rocks nobody** (`Stir::is_a_piece`, `rides_together`).

## Foam

- **Foam is water that gives back light, not paint** (`coveredByFoam`, `isFoamed`): its share of transmission goes to an even
  white.
- A lace of bubbles of three sizes laid in the world, averaged below a pixel so upscalers hold still.
- Surf foam comes from rollers, wake foam is a number beside the rings (`SPLASHES_FROM`, screws), gone in seconds.
- **Where more lights from above than comes from beneath every path counts** (`partsTheWater`), or a fifth of dull skylight is
  lost.

## The clock it runs on

- **`Tide` is the steps taken**, so tapes, saves and rates agree (`stepped`, `shown`).
- **Who joined sees the host's sea** (`Tides`), told only with wind over water, moving tiles or a storm (`weather.md`); their
  own boat is put right.
- **A boat sailed again meets the waves it met** (`seas_of_the_last`, `drives_again`).

## Played live

- **Mirrored and beneath light are remembered apart** (`partsTheWater`), multiplied by this frame's waves in `composed`, or
  waves smear into cloud.
- A path takes one way, each at least a quarter (`oftenThrough`); the other half is `NOT_TRACED`, not mixed; water keeps few
  frames (`MOST_FRAMES_OF_WAVES`). `waves_played_live_are_as_bright_as_waves_traced_to_the_end` holds it.

## An eye under it

**The scene's fog is the water's beneath a sheet** (`Depths::murk_seen_from`, `scene_seen_from`), level with the wave over the
eye, so beams and surface from below come free. `Depths` (`depths.rs`) alone says what water is over a place (room, then
sheet, then river, none where `keeps_out`); ears ask it too (`sound.md`).
