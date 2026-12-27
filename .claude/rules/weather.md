---
paths:
  - "crates/laurus-scene/src/weather.rs"
  - "crates/laurus-runtime/src/weather.rs"
  - "crates/laurus-runtime/src/weather/**"
  - "crates/laurus-render/src/weather.rs"
  - "crates/laurus-render/src/weather/**"
  - "crates/laurus-render/tests/weather.rs"
  - "crates/laurus-render/shaders/roofed.slang"
  - "crates/laurus-render/shaders/doused.slang"
  - "crates/laurus-render/shaders/fallen.slang"
  - "crates/laurus-render/shaders/shared/overhead.slang"
  - "crates/laurus-render/shaders/shared/weathering.slang"
  - "crates/laurus-render/shaders/shared/tracked.slang"
  - "crates/laurus-physics/src/tracks.rs"
  - "crates/laurus-runtime/src/sound/storm.rs"
  - "scenes/weather.toml"
---

# Weather

A `weather` part of the whole scene is rain, snow and what they leave. Without one, or with one where nothing falls,
is wet or lies, the picture is the same to the bit. A flat scene has no sky, so it is left out and logged once.

## The part

- **Two shares, `rain` and `snow`**, not a list of kinds; what a front is made of is the game's.
- **Turned over time** (`turns_to_rain`, `turns_to_snow`, `turns_within`, `goes_on` by fixed steps), so it lands
  exactly and a save midway goes on. A script says `turn_the_weather`; a cutscene lane writes `rain` and `snow`.
- **What it leaves is numbers of the whole scene** (`wet`, `pools`, `lies`). By place it is told from roofs and from
  patches a scene authors, never kept: a wetness map would have to be saved, sent and streamed.
- All are fields, so saves, inspector and network have them. `weather_goes_on` leaves a guest's alone.

## Patches

A `patch` says more or less of `wet`, `pools` and `lies` within a box, in the units of the scene's (`lies` in
metres): a drift, a cleared path, a dry yard, a leak under a roof. It is authored, so nothing is saved.

- **What it says stands instead of the scene's number**, what it leaves unsaid is the scene's. A roof lessens the
  scene's number alone, so a patch holds under one; slope, walls, tracks and what moves shaking snow off still
  apply. A wet patch lifts no rain: rings and runnels are only where rain reaches.
- **The smallest has the last word**: the list is applied from the largest box to the smallest, each blended in by
  `fades` metres inward from its faces.
- **A frame holds the `MOST_PATCHES` nearest the eye by their boxes**, in `Frame`, and every point walks them all
  (`Weathering::isPatchedAt`), so the eye, mirrors and rays agree. Those farther are left out and logged once.
- **A patch makes weather of a scene that has none**: the renderer runs its weather programs where there is one, and
  takes `puddles` as the part's default. A patch that says nothing is none, and with no patch the picture is the same
  to the bit. A flat scene has neither.
- Physics does not ask them. Tracks are laid only while the scene's own `lies`, so a drift in a scene without snow
  takes none.

## What it leads

- **Clouds, fog and wind are led toward the part's `clouds`, `visibility` and `wind`** (`gathers` rises early). The
  scene's fields stay as written: ask through `led_by` or `wind_that_blows`, or a flag hangs in a storm.
- What a scene has none of is not made: no `clouds`, rain from a clear sky.
- Fog is led in amount, not in sight distance, which would hold it back until the last.
- A storm is dark because its clouds are thick (`render.md`); no sky share is turned down beside them.
- Wind carries on from where it was, so nothing jumps as it rises.

## A roof, and the open sky

`Roofer` alone answers it, and drops, wet and white all ask it.

- **A map of highest things about each eye**: two tori of 512x512, 0.25 m and 2 m a texel; past 512 m all is open.
- **Traced, not drawn**, as the traced world holds what is out of view. A part is refreshed each frame
  (`TURNS_TO_LOOK_AT_ALL`), so changes are known within half a second. Cut-out leaves pass as for shade.
- **Only what is straight above counts**: no rain under a porch, since asking along the wind would need a march each.
- Roof edges are good to half a metre near, 2 m far. What is under 0.35 m above hides nothing, or ground would
  shelter itself; slopes weigh uphill by their own plane; walls ask a little out from the face.
- Strewn things under 1.5 m are no roof, or meadows stay dry; trees are.
- What moves is a third sheet, traced every frame, only while something moves.
- **Moving things are wet by a number of their own** (`doused`, over eight seconds), so they wet as a whole, not along
  a sliding line. `THINGS_KNOWN` have one.
- A still picture waits while the map is behind or something is getting wet (`Lookout::is_changing`).

## What falls

- **Every drop is worked out from its number and the time** (`fallen.slang`): nothing kept, alike at any frame rate.
  Boxes wrap about the eye (`Curtain`, `RAINS`, `SNOWS`); past 80 m a shower is fog.
- **Then they are particles** (`particles.md`), in what room of `MOST_PARTICLES` the scene's leave, lit once, not four
  times (`bathed`). No mirror or pane shows them.
- **Wind carries them by how far it has blown** (`Blown`), never speed times clock, or a late gust throws rain a km.
- A drop exists above `highestOver` its place. Splashes stand on what is level enough.

## What is wet

`wearsTheWeather` changes a surface once, for the G-buffer, every ray, probes and glints alike, so mirrors agree.

- Water darkens rough things and lies smooth over them; walls less than ground, what faces down not at all.
- Puddles gather within some 7 degrees of level, none past 14, in hollows of noise wrapped at 256 m, as no scene says
  where ground sinks.
- Waves take the rings alone (`ringsWithRain`). Panes carry beads and runnels by their own axes, so they ride a car
  (`runsWithRain`); light goes straight through.
- **A scene without weather runs programs with none of it**: `KNOWS_NO_WEATHER` specialises `bounced`, `glazed`,
  `glinted`, `beyond` and `probed` (`Weathered`, `Spared`; `render.md`, *Cloth and its sheen*). A branch never taken
  still cost a tenth, in registers. Programs joined with code materials always know weather.
- Code materials are wetted and snowed on after their code.

## Snow

- Whole on what leans under 44 degrees, none past 65. Colour, roughness and normal only: no ground is raised.
- What moves shakes it off to a fifth within a second and is snowed over again in twenty (`doused`), so a resting crate
  is as white as the ground.
- **What treads leaves a track** (`Tracks`): feet, ruts, and bands of loose bodies. Each keeps the depth it was pressed
  at, so new snow fills it and melting takes it. Laid by fixed steps.
- **Bounded**: `MOST_TRACKS`, oldest first, and one per quarter metre, so a path walked all day costs no more.
- Surfaces find them by a cell table about the eye (`Tracked`, `troddenAt`), not a picture, so edges stay sharp for
  every ray.
- A save holds them (`tracks_in_snow`, `LaidBy`). Network: `net.md`, *Tracks in snow*.

## Lightning and thunder

- **It strikes by lot and the clock** (`lightning.rs`): a chance every two seconds, so nothing is kept or told and
  tapes and guests see the same storm on the host's clock (`Tide`), which is told wherever there are flashes.
  `flashes` is per minute in the hardest rain, none by default.
- **A chance is weighed once, by the rain it began in** (`Stormed`), so thunder is heard out and none precedes a storm.
  A save holds it (`has_stormed`); a late joiner has none.
- Placed about a six-kilometre place, not the eye, so two who look see one storm.
- Clouds glow from within (`litByAFlash`), so mirrors and ground light have it. No bolt is drawn.
- **Never more than three rises of light in a second** (seizures).
- Thunder comes as late as sound is slow.

## What is heard

- **A `storm` beside a sound makes it the scene's rain or thunder** (`sound.md`), so a game can use recordings; with no
  file it is made in code, so the tree holds none.
- Rain is heard everywhere, duller under cover (`Room`). What it falls on is not told apart.
- Thunder stands 20 m off toward the strike, so walls muffle it.

## What it costs

At 1080p (RDNA 4) `scenes/weather.toml` takes 1.6 ms more in rain traced, 1.0 in snow, 0.9 and 0.5 rasterized.
Without weather it costs as before there was any.

At 1080p in `scenes/weather.toml`, walking 8 patches that cover nothing seen costs 0.1 to 0.2 ms a frame, and 32 about
0.6, so the list is walked whole and not looked up by cells.
