---
paths:
  - "crates/laurus-video/**"
  - "crates/laurus-color/src/coded*"
  - "crates/laurus-runtime/src/films*"
  - "crates/laurus-runtime/src/subtitles*"
  - "crates/laurus-runtime/tests/films.rs"
  - "crates/laurus-core/src/av1.rs"
  - "crates/laurus-vk/src/films*"
  - "crates/laurus-vk/src/films/**"
  - "crates/laurus-render/src/footage.rs"
  - "crates/laurus-render/src/projector.rs"
  - "crates/laurus-render/shaders/projected.slang"
  - "crates/laurus-runtime/tests/decoding.rs"
  - "crates/laurus-render/shaders/screened.slang"
  - "crates/laurus-render/tests/footage.rs"
  - "crates/laurus-audio/src/whereabouts.rs"
---

# Video

A video is a WebM or Matroska file with an AV1 picture and an Opus or FLAC sound, shown over the whole screen as a
cutscene or on a sheet in the world. Its sound goes through the mixer and the picture follows the sound.

## The crate

`laurus-video` reads, decodes and converts, and writes films (`filming.md`). It reaches `laurus-color` and `laurus-core` alone (`ALLOWED`) and knows
nothing of the renderer, the mixer or the scene.

- **symphonia's Matroska reader** (`Reading`) seeks to the frame covering a time, not to a key picture, so `Rolling`
  looks back for one (`is_a_key_picture`) and drops what decodes before the place.
- **The sequence header is ours** (`Sequence`). Every count read is bounded, and a side over `MOST_A_SIDE` or a depth
  other than 8, 10 or 12 is refused before a decoder is made.
- **The card decodes AV1 where it can, rav1d where not**, on threads of its own, size capped by `MOST_PIXELS`
  (`dependencies.md`). A packet the decoder will not take after `MOST_TRIES_TO_HAND_OVER_A_PACKET` is an error,
  never a spin.
- `Converter::halves` converts on the processor for `Film::rolls`, which needs no card: the card's pass is held to it.
- **A `Film` rolls on a thread of its own**, `STILLS_AHEAD` stills ahead through a bounded channel, never held whole.
  `Rolling::at` always shows the first still; a failure is taken once (`Rolling::take_failure`).

## On the card

- **The card is reached through a seam, `Screen`** (`Film::rolls_on`), so the crate knows nothing of Vulkan and a
  `Rolling` promises the same either way.
- **The bitstream is parsed here** (`Pictures::steps`), as Vulkan leaves it to the application and rav1d keeps its
  parser to itself. Everything is held to the specification; what does not hold is `Unfit`.
- **The stream's sequence counts, not the container's** (FFmpeg writes one for SVT-AV1 with other tools). Size, depth
  and colour must hold as the film said (`Unfit::OtherwiseThanSaid`).
- **Whatever the card does not take goes to rav1d, wherever it stands**, from the key picture before the last still
  given, so none is lost or shown twice
  (`a_card_that_gives_up_hands_the_rest_to_the_processor_and_no_still_is_lost_or_shown_twice`).
- **Damage inside a tile is where the two differ**: rav1d ends the film; the card shows a wrong picture unsaid and is
  right again at the next key picture.
- Both ways give the very same samples (`the_card_decodes_every_picture_to_the_very_samples_the_processor_does`).
- **In a game a `Developer` fills the seam**, over the `FilmDecoder` of the `Projector` (`render.md`, *Films*), all on
  the film's thread so no frame waits. A file the card gave up is not offered to it again (`LeftToTheProcessor`).
- **Whoever lets films go waits for their threads** (`Developing`), and a test with a `Screen` of its own too: one that
  did not crashed in the driver at process exit.
- rav1d alone takes 12 bits, 4:2:2, 4:4:4, no colour, under 16 pixels a side, tile lists, layers of several sizes,
  and devices that decode AV1 only into the pictures it refers to.

## Into light

- **The arithmetic is `Coded::tabled`** (`laurus-color`), held to `Coded`.
- **`projected.slang` does it on the card**, reading texels as codes, never through a sampler. rav1d's planes go up
  as they came: three bytes a texel over the bus, not eight.
- Held by `the_card_makes_of_any_samples_the_light_the_colour_arithmetic_says` and
  `what_the_card_decodes_becomes_the_light_the_processor_makes_of_it`.

## What it keeps up with

The card does 3840x2160 8-bit at 127 stills a second for under 1 ms of processor each (RX 9070 XT); rav1d on four
threads keeps up with 1280x720 at 24 and 960x540 at 60.

## Colour

- **A video's colour is what its stream says** (H.273 codes, `colour.rs`). Unspecified is taken as BT.709; an unknown
  code is refused, never guessed as sRGB.
- **`Coded` is the arithmetic.** SDR is shown by BT.1886's power; PQ is relative to `REFERENCE_WHITE_NITS` and HLG
  goes through its 1000-nit system gamma, so both put reference white on working white (BT.2408).

## In the game

- **`video` is a part** (`Video`), with `Playhead` for where it stands. Its group is `CUTSCENES` by default.
- **Heard in the language of the voices** (`sound.md`, *In the language that is spoken*): `intro.de.opus` beside
  `intro.webm` replaces the film's sound (`Dubbed`), from the same moment if changed midway. The picture stays.
- **`Films` runs them all.** The clock starts at the first still: the frame's time over the screen, the world's on a
  sheet. **Once the sound is heard the picture follows it** (`Desk::heard_at`, `Whereabouts`, written lock-free).
- **An end, stop or removal calls `ends(video)`** once on every script that has it, among the scripts, so a script can
  stand still in it. One that loops begins again instead.
- **Its sound moves the mouth of who it names** (`lips.md`, *A film's voice*).
- **A script asks how a video is getting on** (`video_state`): opening, playing, paused, over, stopped or failed.
  `Films` writes what a film came to (`FilmReached`: its first picture, its end, a failure, under the file's name) on
  the entity, as verbs see only the world, and the verb reads it with `plays` and `paused`. It is not saved, so an ended
  video says stopped after a load. `play_video` forgets an end at once. A game that draws nothing has no `Films`, so
  one that plays stays opening there.
- **A save keeps where each video stands**, or the place sought and not yet reached. A video a cutscene cues goes to
  its cue instead (`cutscenes.md`).
- Waiting for what is coming moves no video on (`follow_until_all_is_here`), so a capture shows the world's clock.
- **Over the whole screen** the frame shows `Showing::Footage` instead of the world, through the same display mapping,
  interface and subtitles over it. `laurus capture` takes the same path (`Studio::screens_under`).
- **On a sheet** the still is a texture painted again in place (`World::repaint`) on an emissive material, so it lights
  what is near. Its sound stands 5 cm before its front, or a wall it hangs on would muffle it, and is silent while the
  world is paused.
- A video is gathered and exported as a sound is.

## Subtitles

- **WebVTT, by a reader of our own** (`Subtitles`): the crates do not bound what they take. A bad timing loses its
  cue, not the file; what is not WebVTT is `NotSubtitles`.
- **Bounded**: `MOST_BYTES_OF_SUBTITLES` (checked before reading), `MOST_CUES`, `MOST_LETTERS_OF_A_CUE`, six digits
  of hours. Control letters go.
- Leaning, heavy and underlined are kept as `Span`s (`Emphasised`, `interface.md`); other tags are read through.
  `Tag` of `laurus-core` takes a tag apart, for these and for marked words. `Subtitles::at` says overlapping cues together.
- **They lie beside what speaks**, video or sound: `intro.vtt` and `intro.<language>.vtt`, found as scene files are
  (`Subtitled::found_beside`, on rayon). A missing or bad file is said once and left out.
- **Read again as written** (`Watcher`), and looked beside again each time the file speaks, so a language added later
  is found. A packed game looks once.
- **Language**: that of the whole game (`LANGUAGE`, `interface.md`, *Words in every language*); `Automatic` takes the
  system's (`language_of_the_system`), else what is made without a language, else the first found. A language only the
  subtitles have is offered too.
- **Timed by the clock of what speaks** (`Films::speaking`, `Sounds::speaking`), so paused, slowed or looped is said
  as heard.
- **What is near enough is said**: full-screen videos and `everywhere` sounds always; others while they would be heard
  at `QUIETEST_WELL_HEARD` or louder by distance alone, so turning voices off keeps them. Loudest first, equal words
  once, three at most.
- **`Captions` have a world and `Interface` of their own**, drawn last (`Screen::shows_captions`), at the bottom
  within four fifths of the width.
- The font is `subtitle_font` of `project.toml`, else the interface's (`editor.md`).
- Lifted above the keyboard on the screen and above the field typed into (`TypedWith`).
- **The person says** whether (`SUBTITLES`, on by default) and how large (`SUBTITLE_SIZE`, up to twice), kept in
  `preferences.toml`. While a scene is edited only a cutscene's cue at its moment is said.
- **They are timed by the voice of their language**: `line.fr.vtt` by the French voice, stretched to another voice's
  length (`TimedBy`). `line.de.fr.vtt`, French words for the German voice, goes before it as written.
- An export packs the subtitles beside every sound or video gathered from outside the project (`names_beside`).

## Tests and fixtures

Small fixtures made for the tests are in `crates/laurus-video/tests/`; `made_from` writes the lossless ones' pattern
again. **No fixture uses super-resolution**: rav1d's checks abort a debug build on it. The fuzz targets cover films,
sequences, picture parsing and subtitles.
