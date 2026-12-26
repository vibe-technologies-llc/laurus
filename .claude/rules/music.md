---
paths:
  - "crates/laurus-audio/**"
  - "crates/laurus-runtime/src/music.rs"
  - "crates/laurus-runtime/src/music/**"
  - "crates/laurus-runtime/src/stage/listening.rs"
  - "crates/laurus-runtime/src/net/tests/tunes.rs"
  - "scenes/tunes.toml"
  - "scenes/scripts/tunes.rhai"
---

# Music

One piece plays at a time, in layers that go in step, and goes over into another on its own beat. The world says which
and how loud (`Playing`); the mixer (`sound.md`) alone picks the sample.

## In a scene

- **`music` is a part and each `layer` an entity hung from it**, so inspector, prefabs, scripts, saves and lanes reach
  both; layers hang or go while it plays.
- A layer is heard at its `share`, times what a `follows` shows (`interface.md`, *What a part follows*; no music-only
  value store), and not while its `mind` is in another `state`. It moves over `over` seconds.
- Group `MUSIC`, heard everywhere: no walls, room or ears, and not among `MOST_VOICES`. A piece counts as heard for
  `gives_way` while it sounds and is not leaving.
- A layer may be sung in a language (`sound.md`, *In the language that is spoken*); its length must match within 20 ms
  or it is left out.
- **`loops_from` and `loops_to` are seconds**: zero means the beginning or the end of the longest layer. A piece that
  `loops` plays its beginning once, then goes round between the two, each rounded to a sample, for every layer read
  whole or streamed; a layer that ends first is silent until the turn brings the place back. What lies past `loops_to`
  is heard only of a piece that does not loop, which heeds no range. A range shorter than `SHORTEST_LOOP`, backwards or
  past the end is the whole piece, said once for that music and those two numbers.
- **A `meter` part hangs from the music** with `bar` counted from 1, `tempo` and `beats`. The music holds until its first
  part. Parts are ordered by bar and, two at one bar, by id; one with no id (hung by a script's `make`) comes after those
  with one, as it hangs. The first `MOST_METER_CHANGES` are taken, and copied before a score reaches the sound thread.
- An edited world is silent.

## Into the next scene

- **A piece that `carries` plays on** into the next scene and into its own restart (`Carried`), as the entity it was,
  renamed only where the scene uses the name.
- A piece of the same name there takes over instead; the scene's own starts as from any leading piece.
- Its layers and its changes of tempo come with it.
- The mixer plays it while the scene opens, no sample missed; its beats then go untold.
- A loaded save carries nothing in.

## In step

- **All layers of a `Score` are read at one `Place` and summed in integers**, so none drifts.
- **The mixer's place runs on through every turn** and never goes back: `Reach` says which frame of a layer is read for
  it, so a turn costs no fraction of a sample and a stream's reader is asked for frames in the order it reads them. A
  piece that takes the place of another keeps the part of a sample that one had come to.
- A piece is as long as its longest layer. Another rate is `Error::OutOfStep`, past `MOST_LAYERS`
  `Error::TooManyLayers`; said once, the rest play.
- **A late layer is silent and never holds the others**: it fades out, drops what it missed and fades back in step.
- A layer nobody hears goes on being read, so it comes in at once.
- **Nothing is allocated, freed or waited for on the sound thread**.

## Going over

- **The mixer finds the boundary itself** (`Meter::next`): `comes` is `now`, `beat`, `bar` or `end` (`When`) of the
  piece that goes. The end of a looping piece is its turn.
- **A turn is a beat or a bar only where one begins at `loops_from`**. A range with none inside goes over at its turn.
- The new piece starts where its `seconds` say, bars counted from there.
- `over` is an equal-power cross-fade. A `stinger` starts on that sample, unfaded.
- A piece not read far enough waits for the next boundary.
- **`plays` is all that asks** (scripts, lanes, cues). The left piece is turned off and told `ends`. At scene start
  the one furthest in leads, then by id. A waiting one gives way to a later.
- Rewritten files or new layers take over at the same sample.

## Its clock

- **The beat is counted by what is mixed**: a slowed world does not slow it, and it plays through pause unless it
  `rests`.
- **`seconds` is the place in the piece**, not the time it has played: after a turn it is between `loops_from` and
  `loops_to` again, and saves and who joins are told that. One written past `loops_to` is taken as gone round.
- `Playing` counts by time gone by (`Led`), drawn toward `Desk::leads`. With no sink it counts alone, to the same bar.
- A served game counts as a heard one (`Unheard`, `music_goes_on_unheard`). One nobody hears, as under test, reads no
  layer and knows no length: it goes over at once and turns only where `loops_to` is written, at the same bar as the
  mixer.
- The position is written into `seconds` each frame; writing another moves it.

## The beat a script hears

- Hook `beats` with music, bar and beat from 1, once each, at most sixteen a frame, none for paused time. `beat_of`
  also gives how far into the beat.
- **The bar is that of the place in the piece**, so after a turn the bars of the range are told again, changes of tempo
  and all. Hook, `beat_of`, unheard clock and tape go by `Meter::beat_after` and `Meter::beat_at`.
- It is told up to a frame late, and heard later by the sink's buffer and device. To strike early, ask `beat_of`.
- `go_over(music, when, seconds)` sets `comes`, `over`, `plays` and drops what waited.
- What was heard is taped (`HeardOfMusic`), since the sound card's clock is not the game's.

## Kept and joined

- A save keeps the piece, layers, place and a waiting change, not a cross-fade under way.
- A joiner hears the host's music on their own card (`net.md`); under a quarter second apart is left, as correcting
  would be heard.

## What it costs

`what_a_piece_of_eight_layers_costs`: in the `quick` profile eight stereo layers cost 1.0% of a core at 48 kHz and 9.8% at
44.1 read whole, 1.2% and 5.2% streamed, 0.26% silent (`docs/COST.md`).

## The sample

`scenes/tunes.toml`. `scenes/sounds/tunes/` was composed by a program for it and is nobody's.
