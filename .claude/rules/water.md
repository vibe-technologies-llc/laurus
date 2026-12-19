---
paths:
  - "crates/laurus-render/src/waves.rs"
  - "crates/laurus-render/src/waves/**"
  - "crates/laurus-render/tests/water.rs"
  - "crates/laurus-render/shaders/shared/world.slang"
  - "crates/laurus-render/shaders/shared/scattering.slang"
  - "crates/laurus-render/shaders/lit.slang"
  - "crates/laurus-render/shaders/blended.slang"
  - "crates/laurus-runtime/src/water.rs"
  - "crates/laurus-runtime/tests/water.rs"
  - "crates/laurus-scene/src/parts.rs"
---

# Water

- **A `water` part is a level sheet** `wide` by `long` metres, standing where its entity does; its shore is wherever the
  ground comes through it. `colour` is what is left of white light after `clear` metres of it, `murky` the share it
  throws back before it is let in, `ripples` how high the wind's waves stand. `Waters` makes the sheet, two triangles,
  and makes it anew when the part or its scale changes. It is only seen: what floats is a `fluid` beside a `solid`
  (`physics.md`).
- **Water is a filled solid with no floor** (`Inside::Filled`, `render.md`) whose material has `waves`. Light that goes
  in is not tinted by the surface, only by how far it goes.

## Waves

- **Waves are leanings of the surface and not heights of it**: nothing is displaced, so the sheet costs two triangles
  and the rays meet what the raster shows.
- **The sea is a sum of fixed trains of waves** (`waves.rs`): their lengths, evenly spread by ratio from 64 m to 3 cm,
  and the ways they go never change; the wind only weighs them, towards where it blows and up to the length it can
  raise. So a wind that turns or rises changes the water smoothly, and how far each has come is worked out in double
  precision from the time that passed, never added up. How steep they are together is what Cox and Munk measured over
  the sea.
- **`MOST_WAVES` is many because few show as a lattice**, plainest in the sun's path on the water: 48 did, 128 do not, for
  a third of a millisecond. Long ones carry the shorter along (`CARRIES_THE_SHORTER_BY`), which breaks up the rest.
- **What a pixel cannot resolve becomes roughness**: each train fades by the phase it goes through across the pixel or
  the ray's width, and the leaning it loses is added to the surface's roughness (`roughenedBy`). So far water is dull
  and bright towards the sun rather than noise.
- **A wave that would mirror what is below the water is tipped up** (`mirroringWhatIsAbove`), or a sixth of the light was
  lost near the eye (`waves_in_a_room_that_glows_evenly_cannot_be_told_from_the_room`).

## Played live

- **What water mirrors and what is seen through it are remembered apart.** Both change slowly; how much of each a wave
  shows changes from pixel to pixel and frame to frame. Filtered together the waves were smeared into cloud. So the
  mirrored half is divided by its share and kept as mirrored light, what comes from beneath by its own and kept as
  scattered light (`partsTheWater`), and `composed` multiplies both by the waves of this very frame.
- A path goes one way or the other, each at least a quarter of the time (`oftenThrough`), and the half that was not
  traced is left as it was (`NOT_TRACED`), not mixed with nothing. Water remembers few frames (`MOST_FRAMES_OF_WAVES`).
- `waves_played_live_are_as_bright_as_waves_traced_to_the_end` holds it, still and moving.

## An eye under it

**Beneath the sheet the scene's fog is the water's own** (`Beneath::murk`), chosen by where the eye is as the frame is
made (`scene_seen_from`): as thick everywhere below the level and ending at it, in the water's colour. So beams, murk and
the surface seen from below come from what the fog already does.
