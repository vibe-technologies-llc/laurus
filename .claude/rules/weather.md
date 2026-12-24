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

A `weather` part of the whole scene is rain, snow and what they leave behind. A scene without one, or with one where nothing
falls, is wet or lies, is the picture it was without it
(`a_weather_of_nothing_is_the_same_picture_to_the_bit_and_a_little_of_one_is_not`). A flat scene has no sky over it, so its weather
is left out and that is said once in the log (`a_flat_scene_has_no_weather_go_on_in_it`).

## The part

- **What falls is two shares, `rain` and `snow`**, each from 0 to 1, so sleet is both, and nothing is a list of kinds of
  weather a scene would have to choose from. What a front is made of is a game's own.
- **It is turned over a time**: `turns_to_rain` and `turns_to_snow` are where it goes and `turns_within` the seconds it has left,
  counted down by `goes_on` a step of the fixed clock at a time. So it lands on what was asked for exactly, however long it took
  (`a_weather_turns_in_the_time_it_is_given_and_then_stays`), and a save made midway goes on from where it was
  (`a_save_made_while_the_weather_turns_goes_on_where_it_was`). A script says `turn_the_weather`; a lane of a cutscene writes
  `rain` and `snow` themselves (`a_lane_of_a_cutscene_turns_the_weather_alike_at_any_frame_rate`).
- **What it leaves is kept as numbers of the whole scene**: `wet`, `pools` and `lies`. Rain wets at once and fills puddles more
  slowly, both dry after, the puddles last (`rain_wets_and_fills_puddles_and_all_of_it_dries_after_the_puddles_last`). Snow comes
  to lie by the hour as a forecast says it does, stays for as long as `melts_an_hour` is 0, and is washed away by rain. By place it
  is told from where a roof is, never kept: a map of how wet each place is would have to be saved, sent and streamed with a world.
- **They are fields of the part**, so a save holds them, the inspector sets them, a scene may open in snow, and who joined over the
  network is told them as every part of the whole scene is (`net.md`). `weather_goes_on` leaves a guest's alone: the host's is
  the one there is (`who_joined_has_the_weather_of_the_host_and_turns_none`).

## What it leads

- **The `clouds`, the `fog` and the `wind` of the scene are led by it** toward the part's own `clouds`, `visibility` and `wind`, by
  how hard it comes down (`gathers`, which rises early, since a sky is overcast before a shower is heavy). What the scene says of
  them is left as written: `led_by` answers with what is seen, and everyone who asks for the wind asks through it or through
  `wind_that_blows`, or a flag would hang in a storm the clouds flee from
  (`clouds_fog_and_wind_are_led_by_it_and_are_as_written_without`).
- **What a scene has none of is not made**: without `clouds` it rains from a clear sky and without `fog` one sees as far as ever.
- Fog is led in how much of it there is and not in how far one sees, which would hold it back until the last.
- **The light of a covered sky is the clouds' own**: they stand before the sun and light the ground (`render.md`), so a storm is
  dark because its clouds are thick and no share of the sky is turned down beside them.
- What a wind carries is carried on from where it was, so clouds, gusts and waves never jump as it rises.

## A roof, and the open sky

What tells one from the other is asked once, by `Roofer`, and everything asks it: drops, what is wet and what is white.

- **It is a map of what stands highest**, about each eye: two sheets of 512x512 heights, one of a quarter of a metre a texel and one of two metres,
  so 64 m to either side finely and 512 m at all; past that everything is open. A sheet is a torus in the world, so walking keeps what was looked at.
- **It is traced and not drawn**, a ray straight down a texel, since the traced world holds what is out of the picture too. One in
  `TURNS_TO_LOOK_AT_ALL` is looked at anew each frame, with whatever row came into reach, so a wall that breaks or a house that streams in is known
  within half a second. A leaf cut out by its picture is passed as a ray of shade passes it, so a tree lets some of the rain through.
- **Only what is straight above counts.** Wind drives no rain under a porch: a map of heights asked along the wind would
  need a march for each who asks.
- **The edge of a roof is known to half a metre** near by, and two metres where the coarse sheet answers
  (`what_is_under_a_roof_stays_dry_and_bare_and_what_is_beside_it_does_not_within_half_a_metre`). Sixteen texels about a place are
  weighed, and what is less than some 0.35 m above it hides nothing, or ground would shelter itself. A slope
  weighs what lies uphill against its own plane and what lies downhill against the place itself, for the ground at its foot is no roof over it
  (`a_steep_bank_is_as_wet_at_its_foot_as_higher_up`). A wall is asked for a little way out of
  its face, for it would else stand under its own top.
- **What is strewn and lower than a metre and a half is no roof**, or a meadow would keep its own ground dry. A tree is one.
- **What moves is a third sheet**, 32 m across and traced every frame, so a cart shelters what is under it and leaves nothing dry behind it. It is there
  only while something moves.
- **What moves is wet by a number of its own** (`doused`): how open the sky is over its foot, going there over eight seconds. Driven out from under a
  roof it is dry and turns wet as a whole, rather than along a line that slides over it (`what_is_driven_out_from_under_a_roof_is_wet_only_after_a_while`).
  `THINGS_KNOWN` things have one, and one without asks as what stands does.
- **A picture that settles waits** while the map has not been gone round since what stands changed, and while something gets wet (`Lookout::is_changing`).

## What falls

- **Every drop is worked out from its number and the time** (`fallen.slang`), so nothing is kept, a save and who joined see rain and not the same drops, and it falls alike at
  any frame rate. A curtain is a box about the eye that wraps round (`Curtain`): what leaves it below comes in above at another place. Four boxes of rain, from
  9 m to 80, hold few large streaks far off and many fine ones near, and snow has four of its own (`RAINS`, `SNOWS`).
- **What is far is the fog's**: past 80 m a shower is grey and not drops, which is what the part's `visibility` is for.
- **They are particles from there on** (`particles.md`): written into the same records after those of the scene, so they are lit once each by lamps and the
  sky, sorted among smoke, soft against surfaces and told to the upscalers with where they were. They take what room the scene's own leave of
  `MOST_PARTICLES`. The light on each is asked for once and not four times, for a drop throws no shadow anyone sees (`bathed`).
- **Neither a mirror, nor a pane, nor a reference shows them behind it**, as with all particles.
- **The wind carries them by how far it has blown** (`Blown`, a step at a time) and never by its speed times the clock, or a gust that rises after
  an hour would throw the rain a kilometre (`what_falls_has_been_blown_as_far_at_any_frame_rate_while_the_wind_rises`).
- **A drop is there while it is above what stands highest under the sky at its place** (`highestOver`), which is what keeps it out from under a roof
  (`rain_and_snow_are_seen_in_the_open_and_none_of_it_under_a_roof`). Within a metre and a half of the eye they thin away.
- **Splashes stand where rain lands**, on what is level enough that the map is right about it within a hand.

## What is wet

`wearsTheWeather` (`shared/weathering.slang`) changes a surface after it is made, once, for the G-buffer, for every ray, for the probes and for
the glints on glass alike, so a mirror shows a place as wet as it is (`a_mirror_shows_the_ground_wet_and_white_as_the_eye_sees_it`).

- **Water in a rough thing darkens it and lies over it smooth**: what is matt gives back half of what it did, what is smooth already and metal nearly all
  (`wet_ground_is_smoother_by_either_way_of_lighting_and_shows_a_lamp_it_was_too_rough_to_show`). A wall is wetted less than the ground and what faces down not at all.
- **Puddles gather where it is flat**, within some seven degrees of level and nowhere past fourteen, in hollows of a noise laid in the world and wrapped at 256 m, for no scene says where its ground sinks.
  `puddles` says how much of the ground they cover at their fullest. A puddle is water: smooth, level, and ringed by the drops in it.
- **Water with waves takes the rings alone** (`ringsWithRain`), the same three layers of cells that ring a puddle, each cell a ring or none a round.
- **A pane carries drops** (`runsWithRain`): beads that stand, large and small in two layers turned against one another so no grid is seen, dark at the top as a drop
  that shows the world upside down is, and runnels that run down it and leave a trail, by the pane's own axes from where it stands, so they ride on
  a car. They lean its mirror and dim what is behind by their rims (`drops_stand_and_run_on_a_pane_under_the_open_sky_and_on_none_under_a_roof`);
  light goes straight through them, since a thin pane bends none. Either side of it may be the one outside. Past eight millimetres
  a pixel they are not drawn, and nor are rings past twelve centimetres.

- **A scene without weather runs programs with none of it in them**: `KNOWS_NO_WEATHER` is a specialization constant, and `bounced`, `glazed`, `glinted`, `beyond` and `probed` are
  made with it and without (`Weathered`; `Spared` for the last two, which are spared the patterns of lamps as well, `render.md`). A branch the frame never takes still cost a tenth of `glazed` and of `beyond`, for the registers what is behind it wants.
  They are what a world with a sheen, a coat or a grain in it is drawn with too, all but `bounced`, which is made with and without one (`render.md`, *Cloth and its sheen*).
  Where materials worked out by code stand (`materials.md`) the programs joined with them know of weather always, so each code is not linked twice over.
- **A surface worked out by code is wetted and snowed on after its code has had its say**, as a plain one is (`a_material_in_code_is_wetted_and_snowed_on_as_the_plain_one_is`).

## Snow

- **It lies on what faces up**, whole on what leans less than 44 degrees, none past 65 (`a_wall_is_wetted_and_bears_no_snow_and_the_underside_of_a_roof_neither`).
  A dusting is patches and three centimetres cover; five level what is under it. No ground is raised: snow is a colour, a roughness and a
  normal, and a step buried in it still has its edge.
- **What moves shakes it off** within a second, down to a fifth, and is snowed in again over twenty once it rests (`snow_is_shaken_off_what_moves_and_lies_on_it_again_once_it_rests`).
  That is a second number beside how open it stands (`doused`), so a crate no scene calls `static` is as white as the ground it stands on.
- **What treads leaves a track** (`Tracks`, `snow_is_trodden`): a foot to either side a stride for who walks, a rut a wheel, and for any other loose body that touches
  something a band of its width, straight stretches of it one track of up to four metres. Each keeps how deep the snow was as it was pressed, so new snow fills it and it is gone six
  centimetres later, and what melts melts it too (`a_track_is_filled_by_new_snow_and_gone_with_the_old`). They are laid a step of the fixed clock at
  a time (`who_walks_through_snow_treads_the_same_steps_at_any_frame_rate_and_a_crate_lies_in_it`).
- **They are bounded**: `MOST_TRACKS`, the oldest going first, and one a quarter of a metre, the last to be laid there, so a path walked all day is no dearer than one walked twice
  (`a_path_gone_over_and_over_and_a_long_way_both_leave_no_more_than_there_is_room_for`).
- **A rut is as wide as its wheel**, follows it without a gap and is laid where the tyre meets the snow, the wheels of one side each their own
  (`the_wheels_of_a_car_leave_four_ruts_behind_it_with_no_gap_and_alike_at_any_frame_rate`).
- **A surface finds them by the metre it is in** (`Tracked`, `troddenAt`): a table of 128 by 128 cells about the eye lists those that reach into each, made anew when there are
  others or the eye has gone 16 m. So the edge of a sole is sharp at any distance and every ray finds it, where a picture of them would be as coarse as its
  texels. In a track the snow lies a fifth as deep, darker, with a side that leans
  (`trodden_snow_lies_lower_and_darker_where_it_was_trodden_and_nowhere_else`).
- **A save holds them** (`tracks_in_snow`, `what_is_trodden_into_snow_comes_back_with_a_save_and_what_is_no_track_does_not`). Who joined lays those of
  who walks and drives before them and is told of the rest, so all see the same snow (`net.md`, *Tracks in snow*). `LaidBy` says of each what left it.

## Lightning and thunder

- **It strikes by lot and the clock** (`lightning.rs`): every two seconds have one chance, and the number of the chance says whether, when, where and how hard. So no flash is
  kept or told, a tape has the same storm, and so has who joined, on the host's clock and by the same rain (`Tide`). `flashes` is how many a minute there are in the hardest rain, none unless a scene says so.
  The host tells its clock wherever there are flashes, over dry land too (`who_joined_a_storm_on_dry_land_hears_the_very_thunder_the_host_hears`).
- **A chance is weighed once, by the rain it began in** (`Stormed`), and that is kept for as long as its thunder may still be heard, some twenty chances. So a storm that ends is
  heard out, and one that begins has no thunder from before it
  (`the_thunder_of_a_storm_is_heard_out_after_it_ended_alike_at_any_frame_rate`). A save holds it (`has_stormed`,
  `how_hard_it_stormed_comes_back_with_a_save_so_its_thunder_is_heard_out`); who joins after the rain ended has seen no flash and hears none.
- **Where is about a place of six kilometres** and not about the eye, or two who look would see two storms
  (`a_flash_is_where_the_clouds_are_and_the_same_for_all_who_stand_about_one_place`).
- **The clouds glow about it from within** (`litByAFlash`), wherever they are marched, so mirrors, water and the light of the sky on the ground all have it, and a lamp under
  them throws the shadows. No bolt is drawn.
- **Never more than three rises of light in a second**, which is what may bring on a seizure
  (`no_second_has_more_than_three_rises_of_light_in_the_worst_of_storms`): two strokes a flash and more than a second between flashes, however stormy.
- **Thunder comes as late as sound is slow**, quieter the farther it was
  (`thunder_comes_after_the_flash_by_as_long_as_sound_takes_and_from_where_it_was`).

## What is heard

- **A `storm` beside a sound makes it the rain or the thunder of the scene**, as an `engine` makes one that of a car (`sound.md`), so its file, its group and how loud it is
  are a sound's own and a game puts in its recordings. With no file it is made in code as an engine's hum is, so the tree holds none:
  hiss with drops in it that closes on itself, and claps of low noise that die away.
- **Rain is heard everywhere, as hard as it falls**, quieter and duller the less of the sky is open to the ears, which the 64 rays that trace the room each frame tell already (`Room`)
  (`rain_is_heard_as_hard_as_it_falls_and_dull_under_a_roof_with_walls_and_not_at_all_in_the_dry`). On what it falls is not told apart.
- **Thunder stands twenty metres off toward where it struck**, so walls and windows muffle it as they do any sound
  (`thunder_is_heard_again_after_each_flash_and_never_where_there_is_none`).

## What it costs

ms of the device at 1920x1080 while walking through the yard of `scenes/weather.toml` with a pane and a mirror in the picture (RDNA 4, the least of four by turns).
Without weather it takes what it took before there was any: 10.96 traced against 10.96, and every pass within a hundredth. What a pass takes more is below.

| Pass | Rain, traced | Snow, traced | Rain, rasterized | Snow, rasterized |
|---|---|---|---|---|
| `roofed` | 0.02 | 0.02 | 0.02 | 0.02 |
| `surface` | 0.08 | 0.06 | 0.11 | 0.04 |
| `bounced` | 0.41 | 0.38 | none | none |
| `glazed` and `glinted` | 0.51 | 0.12 | none | none |
| `beyond` | none | none | 0.42 | 0.30 |
| `probed` | none | none | 0.03 | 0.03 |
| `aired` | none | none | 0.11 | 0.00 |
| what falls: `basked`, `ranked`, `puffed`, `mingled` | 0.37 | 0.34 | 0.19 | 0.18 |
| the whole frame | 12.54, 1.58 more | 11.99, 1.04 more | 4.84, 0.87 more | 4.49, 0.52 more |

`scenes/weather.toml` is a yard with a roof, a lamp, a pane and a mirror that a front goes over: dry, rain by day, snow by night, someone walking rounds in it.
