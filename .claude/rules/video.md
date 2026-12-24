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

A video is a WebM or Matroska file holding an AV1 picture and an Opus or FLAC sound. It is shown over the whole
screen as a cutscene or on a sheet in the world, its sound heard through the mixer, the picture following the sound.

## The crate

`laurus-video` reads, decodes and converts; it reaches `laurus-color` and `laurus-core` alone (`ALLOWED`), and knows
nothing of the renderer, the mixer or the scene.

- **The file is read by symphonia's Matroska reader** (`Reading`, the `mkv` feature): pure Rust, with a depth guard of
  its own. What it lacks is done beside it: it seeks to the frame covering a time and not to a key picture, so a
  `Rolling` looks back 0, 1, 2, 4 … 64 seconds for a key picture before the place (`is_a_key_picture` reads the first
  frame header of a packet) and drops what decodes before the place. It says how long the whole lasts and nothing of
  each track, and takes the codec's delay off the times itself.
- **The sequence header is ours** (`Sequence`, `sequence.rs`): size, depth, subsampling and the colour description,
  from `av1C` or from the first packets. Every count read is bounded (an `leb128` of eight bytes at most, a `uvlc` of
  32 zeros), and a side over `MOST_A_SIDE` or a depth other than 8, 10 or 12 is refused before a decoder is made.
- **AV1 is decoded by the card where it can** (*On the card*, below), **and by rav1d where not**, the pure-Rust port of
  dav1d, on threads of its own (`MOST_THREADS`), one frame in flight, grain applied, the size capped by `MOST_PIXELS`
  (`dependencies.md` for why a git revision). A packet the decoder will not take after
  `MOST_TRIES_TO_HAND_OVER_A_PACKET` is an error, never a spin.
- **A frame becomes light in the working space on the card, whoever decoded it** (*Into light*, below). `Converter::halves`
  does the same on the processor for `Film::rolls`, which needs no card: what the tests hold the card's pass to.
- **A `Film` rolls on a thread of its own** (`laurus-film`), two stills ahead (`STILLS_AHEAD`) through a bounded
  channel, so a long video streams and is never held whole. `Rolling::at` shows the latest still that is due, counts
  those passed over as dropped, holds one that is early, and always shows the first. A failure ends the rolling and
  is taken once (`Rolling::take_failure`).

## On the card

- **The card is reached through a seam, `Screen`**, which whoever rolls a film fills (`Film::rolls_on`): it says whether
  it decodes at all, takes a `Sequence`, decodes a `Frame` into something of its own, develops that (or the `Planes`
  rav1d made) into what a still shows, and is told once when and why the card hands over. `Film::rolls` fills it with the
  processor alone. So the crate knows nothing of Vulkan, and what a `Rolling` promises is the same either way.
- **The bitstream is parsed here** (`bits.rs`, `header.rs`, `pictures.rs`), as Vulkan leaves it to the application: OBUs,
  the whole uncompressed header with all it takes over from what it refers to, and the tile groups. `Pictures::steps`
  turns a packet into `Step`s: a sequence begins, a picture is decoded, one kept is shown again. Everything is held to the
  specification before it is told, every number bounded by the bits it is read from, and what does not hold is `Unfit`.
  The parser is ours since rav1d keeps its own to itself.
- **The sequence that counts is the stream's**, not the container's: FFmpeg writes one for SVT-AV1 whose tools are not
  those the pictures use. What the film said of its size, depth and colour has to hold (`Unfit::OtherwiseThanSaid`); the
  tools may differ, and a sequence that changes begins the decoder anew.
- **What the card does not take goes to rav1d, wherever it stands.** Whatever fails (a device without it, a stream that
  is `Unfit`, a call the driver refuses) ends the card's part: the roller goes back to the key picture before
  the last still it gave and goes on with rav1d, passing over those already given, so none is lost or shown twice
  (`a_card_that_gives_up_hands_the_rest_to_the_processor_and_no_still_is_lost_or_shown_twice`). A film with damaged
  headers so ends exactly as it does on the processor
  (`a_film_whose_headers_are_damaged_ends_as_it_does_on_the_processor`).
- **Damage inside a tile is where the two differ.** rav1d finds it and ends the film; the card gives a wrong picture and
  tells no one, so the film plays on and is right again at its next key picture
  (`a_film_whose_tiles_are_damaged_comes_to_its_end_on_the_card_and_nothing_is_told_wrongly`).
- **Both ways give the very same samples**, grain, scaled references and all
  (`the_card_decodes_every_picture_to_the_very_samples_the_processor_does`).

- **In a game a `Developer` fills the seam** (`films/developing.rs`), over the `Projector` of `laurus-render`, which holds
  the `FilmDecoder` (`render.md`, *Films*). Everything it does, making its pipeline and its session too, happens on the
  thread of the film, so no frame waits: a still comes to the game as a texture that has landed. Why a film is left to
  the processor is logged once a file, and that file is not offered to the card again (`LeftToTheProcessor`).
- **Whoever lets films go waits for their threads** (`Developing`), so none is still telling the card something as the
  program ends (`a_film_the_card_gave_up_is_not_offered_to_it_again_and_is_waited_for_when_all_is_let_go`). A test with a screen of its own
  owes the same: one that did not crashed in the driver as its process ended.
- **What stays with rav1d**: 12 bits, 4:2:2, 4:4:4 and no colour at all, pictures under 16 pixels a side, lists of tiles,
  layers of several sizes, and any film on a device that decodes AV1 only into the pictures it refers to.

## Into light

- **The arithmetic is `Coded::tabled`** (`laurus-color`): the codes of a texel to R'G'B' by one matrix and an offset, each
  through a table of the curve (`Tabled::STEPS` entries, read between two), HLG raised by its luminance, and a matrix to
  the working space. `what_is_converted_quickly_is_what_the_colour_arithmetic_says_within_a_bound` holds it to `Coded`.
- **`projected.slang` does it on the card**: the table as a texture of floats (its bounds generated into the shader), luma and
  chroma read texel by texel as the codes they are, never through a sampler, chroma spread bilinearly (co-sited across,
  centred down), four halves out. It reads the card's own two planes where they lie, or rav1d's three put up as they
  came, 16 bits a sample, so three bytes a texel go over the bus where a finished still is eight.
- Held by `the_card_makes_of_any_samples_the_light_the_colour_arithmetic_says` for every curve, matrix and subsampling, and
  `what_the_card_decodes_becomes_the_light_the_processor_makes_of_it` for whole films.

## What it keeps up with

Measured on a Radeon RX 9070 XT and a Ryzen 7 7700 with other work beside it (a load of 13 to 33 on sixteen threads), the
medians of five interleaved runs over a second of a grained view of Sponza that moves, sixty frames encoded by SVT-AV1 at
3 to 110 Mbit/s. *Before* is rav1d and `Converter::halves`, the still then put up as a texture.

| Film | On the card: stills a second, processor ms a still | rav1d, light on the card | Before |
|---|---|---|---|
| 960×540, 8-bit | 721, under 0.5 | 86, 12 | 62, 35 |
| 1280×720, 8-bit | 577, under 0.5 | 48, 22 | 37, 62 |
| 1920×1080, 8-bit | 359, under 0.5 | 21, 49 | 18, 134 |
| 1920×1080, 10-bit | 403, under 0.5 | 27, 38 | 23, 130 |
| 2560×1440, 8-bit | 289, under 0.5 | 14, 72 | 11, 235 |
| 3840×2160, 8-bit | 127, 0.7 | 5, 199 | 4, 563 |
| 3840×2160, 10-bit | 159, 0.5 | 6, 174 | 5, 531 |

So the card keeps up with 3840×2160 at 60 frames a second, twice over, and with anything `MOST_A_SIDE` lets in; rav1d
keeps up with 1280×720 at 24 and 960×540 at 60, on four threads.

## Colour

- **A video's colour is what its stream says** (`colour.rs`, codes of H.273): primaries 1, 5, 6, 7, 9 and 12, the
  curves of BT.709 and its kin, sRGB, PQ, HLG and linear, and the matrices of BT.709, BT.601, BT.2020 and identity.
  What is left unspecified is taken as BT.709; a code we do not know is refused, never guessed as sRGB.
- **`Coded` (`laurus-color`) is the arithmetic**: YCbCr to R'G'B' by luma weights derived from the primaries (BT.601
  by its published constants), limited or full range, and a curve to light. SDR is shown by the power BT.1886 gives
  its display; PQ is put relative to `REFERENCE_WHITE_NITS`, and HLG through its 1000-nit system gamma, so that both
  land their reference white on working white, as BT.2408 says. Then the primaries are adapted to the working space.
  `colour_is_read_from_what_the_stream_says_of_it` and the tests of `coded` hold it.

## In the game

- **`video` is a part** (`Video`, `films.rs`): its file, whether it plays, is paused or loops, whether it fills the
  screen or stands as a sheet `wide` metres across that glows at `nits` for working white, its decibels and its group
  (`CUTSCENES` by default, a volume of its own). `Playhead` beside it says where it stands and takes a place sought.
- **A film is heard in the language of the voices** (`sound.md`, *In the language that is spoken*): `intro.de.opus` beside `intro.webm` is heard in place of the film's own sound (`Dubbed`), any file a
  sound can be, so a film may hold no sound at all and speak several languages (`a_film_without_a_sound_of_its_own_is_heard_in_the_languages_that_lie_beside_it`). The picture stays the film's and is as
  long. Changed in the middle, the other is read off the frame and heard from the same moment
  (`a_film_is_heard_in_the_language_of_the_voices_and_goes_over_to_another_where_it_is`).
- **`Films` runs them all**: a file is opened on rayon with its sound (`Piece::read_through` over the same bytes), then
  rolled. Its clock starts at its first still, runs on the frame's own time when it fills the screen and on the world's
  when it stands in it (held while the world is paused), and stands still while it is paused. When its sound is heard,
  **the picture follows the sound**: the mixer tells where each voice is (`Desk::heard_at`, `Whereabouts`, written
  once a block without a lock), and that becomes the clock, so the picture never drifts from what is heard
  (`the_picture_follows_where_its_sound_is_heard_and_not_the_clock_of_the_world`).
- **A video that ends, is stopped or is taken away calls `ends(video)`** of every script that has it, once, and its
  `Playhead` goes back to the start; one that loops begins again instead. It is told where a cutscene's is (`scripts_hear_what_is_over`), among
  the scripts, so a script can stand still in it.
  `a_cutscene_is_shown_whole_as_it_was_made_and_a_script_hears_it_end_and_lights_a_screen` plays it all through.
- **A save keeps where each video stands** (`films`, seconds by entity), so one saved as it plays goes on from there, one that is
  paused shows the still it was held at, and the sound begins at the same place. A place sought and not come to yet is the one kept.
  A video a cutscene cues is sent to where its cue is instead (`cutscenes.md`). A save without it begins them at their start
  (`a_game_saved_while_videos_play_comes_back_with_each_where_it_stood`).
- **Waiting for what is coming moves no video on** (`follow_until_all_is_here`), on a sheet either, so a capture's is where the
  world's clock says.
- **Verbs**: `play_video`, `pause_video`, `stop_video`, `seek_video(video, seconds)` and `video_at(video)`. A video
  that a press skips is a script that asks for the press and calls `stop_video` on it, or the cue of a cutscene
  (`cutscenes.md`).
- **Over the whole screen** the frame shows `Showing::Footage` instead of the world: the last still, the texture its film
  thread made, held by a `Footage` and drawn by `screened.slang` into the working picture with bars where its shape leaves room, and then
  through the same display mapping as the world. The interface is still laid over it, subtitles with it.
  `laurus capture` takes the same path through `Studio::screens_under`, the interface and the subtitles laid over the
  footage as a window lays them, and footage under nothing comes out as it does through `Studio::screens`.
- **On a sheet in the world** the still is a texture of a parcel of its own, painted again in place
  (`World::repaint`) and read by an emissive material in working colours, so the screen lights what is near it. Its sound stands
  five centimetres before its front, or a wall it hangs on would muffle it, and meets walls, a room and echoes as any other does
  (`Films::on_sheets`, `hears_what_plays`, `sound.md`); while the world is paused it is silent
  (`a_film_on_a_sheet_is_muffled_by_the_wall_before_it_and_silent_while_the_world_is_still`).
- **Packing**: a video's file is gathered and exported as a sound's is, and `webm` and `mkv` are among the files a
  script may name.

## Subtitles

- **WebVTT, read by a reader of our own** (`Subtitles`, `laurus-video/src/subtitles.rs`): the `WEBVTT` header, cues of
  `hh:mm:ss.ttt --> mm:ss.ttt` with what follows the times passed over, an id before them, their words over several lines,
  and `NOTE`, `STYLE` and `REGION` blocks passed over. Crates were looked at first: vtt is built around serde,
  webvtt-parser is a release still to come and webvtt is bare, where the reader has to bound what it takes and be broken
  by our fuzzer as every decoder is, and the format is a page of code. A timing that makes no sense, or ends before it
  begins, loses its cue and not the file; a line with an arrow ends the words before it and begins the next cue, as the
  specification says. What is not WebVTT is `NotSubtitles`.
- **What is read is bounded**: `MOST_BYTES_OF_SUBTITLES` of text, checked before the file is read, `MOST_CUES` cues
  (`TooManyCues`), `MOST_LETTERS_OF_A_CUE` letters a cue, cut there, and hours of six digits at most, so every time is
  a whole number of milliseconds and finite. Control letters go, and a line that says nothing leaves no empty line.
- **Words are kept as `Span`s of a `Style`**: `<i>`, `<b>` and `<u>` are read, `<v>`, `<c>`, `<lang>`, `<ruby>` and
  times inside a cue are read through for their words, and `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;`,
  `&lrm;` and `&rlm;` are the letters they stand for. Words between `<i>`, `<b>` and `<u>` are shown leaning, heavy and
  underlined (`Emphasised`, `interface.md`), and cues that say the same are said once however they are written
  (`words_of_a_cue_that_lean_are_heavy_or_underlined_are_written_so_and_those_said_alike_once`).
- **`Subtitles::at` says every cue whose start is passed and whose end is not**, in the order they begin, by a search
  bounded by the longest cue, so overlapping cues are said together.
- **Subtitles lie beside what speaks**: for `intro.webm`, `intro.vtt` as made and `intro.<language>.vtt` in each language
  of the Settings (`languages`, codes of ISO 639-1), found as any file a scene names is (`Roots`), so in a pack too.
  `Subtitled::found_beside` reads them all on rayon the first time the file speaks, and a file that is missing,
  too large or no WebVTT is said once and left out. The same goes for a sound's file, so a voice line has its own.
- **They are read again as they are written again** (`Watcher`), while they are said too: those found are watched, and each time
  a file begins to speak it is looked at once more what lies beside it, so a language added since is found with no watch kept
  on every name it could have. What was read before is said until then. A packed game looks once, as nothing in it changes
  (`subtitles_written_again_or_beside_what_speaks_again_are_read_again`).
- **Which language**: the one everything a game shows is in (`interface.md`, *Words in every language*), chosen in
  Settings (`LANGUAGE`, kept as its code in `language`), or with `Automatic` the
  system's (`language_of_the_system`: `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` and `LANG`, the first said, cut at `_`, `.`,
  `@` or `-`, and taken only if it is one of the languages), else what is made without a language, else the first
  found in the order of the Settings. A language that only the subtitles have is offered too. They are set right to left
  as their letters run, in the fonts the project names for their scripts.
- **Timed by the clock of what speaks**: a video's cue is the one of where it is played (`Films::speaking`, the
  seconds its `Playhead` is given, which follow the sound once it is heard), and a sound's the one of where its own
  count stands (`Sounds::speaking`), so a sound that is paused, slowed or looped is said as it is heard. A film is said
  once its first still is shown.
- **What is near enough is said**: a video over the whole screen, and a sound that is `everywhere`, always; a sheet in
  the world or a sound standing somewhere while it would be heard no quieter than `QUIETEST_WELL_HEARD` decibels where
  the ears are, by distance alone (its decibels less twenty times the logarithm of its metres), whatever the volumes and
  the walls say, so who has turned the voices off still reads them. The loudest come first, the same words are said
  once, and no more than three at a time.
- **Shown over everything** (`Captions`, `subtitles.rs`): a world and an `Interface` of their own, laid out anew only
  as what is said or its size changes, drawn by `Screen::shows_captions` after the game's interface and the keyboard on a
  sheet of their own, at the bottom in the middle, white on a rounded black at two
  thirds, within four fifths of the screen's width and broken into lines there.
- **In the font the project names for them**, `subtitle_font = "fonts/film.ttf"` in `project.toml`, or the interface's own
  letters. It is found, exported and written again as the font of any words is, chosen in the project's settings
  (`editor.md`), and what is said in a cutscene's lines is written in it too
  (`the_subtitles_of_a_project_are_written_in_the_font_it_names_for_them`).
- **Lifted above the keyboard on the screen while it is up** (`TypedWith`), and above the field typed into where they would
  lie over it, so nobody types blindly (`subtitles_stand_above_the_keyboard_and_above_the_words_typed_with_it`).
- **The person says** (`interface.md`, the Graphics page beside how large words are): whether they are shown
  (`SUBTITLES`, on until said), how large (`SUBTITLE_SIZE`, up to twice, through `Interface::writes_larger`, so only the
  words and what holds them grow) and, for all words, in which language. All three are kept in `preferences.toml` and followed as they
  change. While a scene is edited nothing is said but
  what a cutscene's timeline cues at the moment it stands at (`cutscenes.md`).
- **Subtitles are those of the words and keep pace with the voice**: `line.fr.vtt` is timed by the French voice of the line (`sound.md`, *In the language that is spoken*), and while another is heard its
  times are stretched to that one's length (`TimedBy`). `line.de.fr.vtt`, French words laid out for the German voice, goes before it and is shown as it is written
  (`subtitles_are_those_of_the_words_and_keep_pace_with_the_voice_that_is_heard`).
- **Packing**: an export packs the subtitles beside every sound or video it gathers from outside the project
  (`names_beside`), as everything inside the project goes anyway
  (`the_subtitles_beside_a_sound_or_a_video_are_packed_with_it_wherever_it_is_found`).
- Held by `a_cutscene_says_the_cue_of_its_playhead_none_after_its_end_none_when_switched_off_and_larger_when_asked`,
  `a_sound_s_subtitles_follow_the_sound_and_none_are_said_once_it_is_over` and the reader's tests beside it.

## Tests and fixtures

`crates/laurus-video/tests/` holds fixtures made for these tests, a few kilobytes each: `opus.webm` and `flac.mkv`
(64×32, twelve frames at 24 a second, lossless, a key picture every fourth, BT.709 limited, a tone of 480 Hz) and
`pq.webm` (10-bit BT.2020 PQ, full range); and for the card `hidden.webm` (8-bit, pictures hidden and shown again, two
tiles), `grained.webm` (10-bit, odd sizes that change, references of another size, film grain) and `whole_colour.webm`
(4:4:4, which it does not take). rav1d's own checks abort a debug build on a film that uses super-resolution, so no fixture
does; made by hand and played with those checks off, such films come out the same both ways.

The pictures of `opus.webm` and `flac.mkv` are a pattern `made_from` in `tests/films.rs` writes again, so
`a_film_made_without_loss_is_decoded_to_the_very_samples_it_was_made_from` compares sample by sample. The fuzz targets
are `a_film_of_any_bytes_is_shown_or_refused`, `a_sequence_of_any_bytes_is_read_or_refused`,
`the_pictures_of_any_bytes_are_told_to_a_card_soundly_or_not_at_all` and
`subtitles_of_any_text_are_read_and_written_as_the_same_or_refused`, which writes what it read as WebVTT again and reads
it back as the same.
