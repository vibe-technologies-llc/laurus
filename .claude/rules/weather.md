---
paths:
  - "crates/laurus-scene/src/weather.rs"
  - "crates/laurus-runtime/src/weather.rs"
  - "crates/laurus-runtime/src/weather/**"
---

# Weather

A `weather` part of the whole scene is rain, snow and what they leave behind. A scene without one, or with one where nothing
falls, is wet or lies, is the picture it was without it.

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
