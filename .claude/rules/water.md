---
paths:
  - "crates/laurus-core/src/sea.rs"
  - "crates/laurus-core/src/sea/**"
  - "crates/laurus-physics/src/swells.rs"
  - "crates/laurus-physics/src/fluids.rs"
  - "crates/laurus-render/src/swell.rs"
  - "crates/laurus-render/tests/water.rs"
  - "crates/laurus-render/shaders/bent.slang"
  - "crates/laurus-render/shaders/shared/swelling.slang"
  - "crates/laurus-render/shaders/shared/world.slang"
  - "crates/laurus-render/shaders/shared/scattering.slang"
  - "crates/laurus-render/shaders/lit.slang"
  - "crates/laurus-render/shaders/blended.slang"
  - "crates/laurus-runtime/src/water.rs"
  - "crates/laurus-runtime/src/net/tides.rs"
  - "crates/laurus-runtime/tests/water.rs"
  - "crates/laurus-scene/src/parts.rs"
---

# Water

- **A `water` part is a level sheet** `wide` by `long` metres, standing where its entity does; its shore is wherever the
  ground comes through it. `colour` is what is left of white light after `clear` metres of it, `murky` the share it
  throws back before it is let in, `ripples` how high the wind's waves stand. `Waters` makes the sheet and makes it
  anew when the part or its scale changes. What floats is a `fluid` beside a `solid` (`physics.md`), on the sheet's own
  entity or below it, which is how the two know of one another.
- **Water is a filled solid with no floor** (`Inside::Filled`, `render.md`) whose material has `waves`. Light that goes
  in is not tinted by the surface, only by how far it goes.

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

## The clock it runs on

- **`Tide` is the time of the sea**: the steps the game has taken, so a tape, a save and any number of frames a second
  come to the same waves. `stepped` is for what steps, `shown` for the frame between two steps, where bodies are shown
  too. The wind only weighs the trains, so a wind that turns moves nothing back or forth.
- **Who joined sees the sea of the host** (`Tides`): the host tells where its sea has come with every telling, in a dozen
  bytes and only where a wind blows over water, and who joined shows it as late as all else the host tells, so others'
  boats ride the waves seen (`who_joined_sees_what_floats_ride_the_very_waves_it_rode_on_the_host`). Their own boat is
  ahead of it and is put right as any error is.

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
made (`scene_seen_from`): as thick everywhere below the level and ending at it, in the water's colour. The level is that of the wave over the eye
(`murk_seen_from`), so an eye at the face goes under as a crest passes. So beams, murk and
the surface seen from below come from what the fog already does.
