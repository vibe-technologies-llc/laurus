---
paths:
  - "crates/laurus-video/**"
  - "crates/laurus-color/src/coded*"
  - "crates/laurus-runtime/src/films*"
  - "crates/laurus-runtime/tests/films.rs"
  - "crates/laurus-render/src/footage.rs"
  - "crates/laurus-render/shaders/screened.slang"
  - "crates/laurus-render/tests/footage.rs"
  - "crates/laurus-audio/src/whereabouts.rs"
---

# Video

A video is a WebM or Matroska file holding an AV1 picture and an Opus or FLAC sound. It is shown over the whole
screen as a cutscene or on a sheet in the world, its sound heard through the mixer, the picture following the sound.

## The crate

`laurus-video` reads, decodes and converts; it reaches `laurus-color` alone (`ALLOWED`), and knows nothing of the
renderer, the mixer or the scene.

- **The file is read by symphonia's Matroska reader** (`Reading`, the `mkv` feature): pure Rust, with a depth guard of
  its own. What it lacks is done beside it: it seeks to the frame covering a time and not to a key picture, so a
  `Rolling` looks back 0, 1, 2, 4 … 64 seconds for a key picture before the place (`is_a_key_picture` reads the first
  frame header of a packet) and drops what decodes before the place. It says how long the whole lasts and nothing of
  each track, and takes the codec's delay off the times itself.
- **The sequence header is ours** (`Sequence`, `sequence.rs`): size, depth, subsampling and the colour description,
  from `av1C` or from the first packets. Every count read is bounded (an `leb128` of eight bytes at most, a `uvlc` of
  32 zeros), and a side over `MOST_A_SIDE` or a depth other than 8, 10 or 12 is refused before a decoder is made.
- **AV1 is decoded by rav1d**, the pure-Rust port of dav1d, on threads of its own (`MOST_THREADS`), one frame in
  flight, grain applied, the size capped by `MOST_PIXELS` (`dependencies.md` for why a git revision). A packet the
  decoder will not take after `MOST_TRIES_TO_HAND_OVER_A_PACKET` is an error, never a spin.
- **A frame becomes light in the working space on the thread that decoded it** (`Converter::halves`, rows over
  rayon): four halves a texel (`half_of`), chroma spread bilinearly (co-sited across, centred down), each code put
  through `Coded` once into a table of the curve. `what_is_converted_quickly_is_what_the_colour_arithmetic_says_within_a_bound`
  holds the fast path to the arithmetic.
- **A `Film` rolls on a thread of its own** (`laurus-film`), two stills ahead (`STILLS_AHEAD`) through a bounded
  channel, so a long video streams and is never held whole. `Rolling::at` shows the latest still that is due, counts
  those passed over as dropped, holds one that is early, and always shows the first. A failure ends the rolling and
  is taken once (`Rolling::take_failure`).
- **What is not yet built**: Vulkan Video's AV1 on the GPU where a device has it (the hardware path is an open item of
  `docs/FEATURES.md`), and the conversion of planes on the GPU rather than the processor.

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
- **`Films` runs them all**: a file is opened on rayon with its sound (`Piece::read_through` over the same bytes), then
  rolled. Its clock starts at its first still, runs on the frame's own time when it fills the screen and on the world's
  when it stands in it (held while the world is paused), and stands still while it is paused. When its sound is heard,
  **the picture follows the sound**: the mixer tells where each voice is (`Desk::heard_at`, `Whereabouts`, written
  once a block without a lock), and that becomes the clock, so the picture never drifts from what is heard
  (`the_picture_follows_where_its_sound_is_heard_and_not_the_clock_of_the_world`).
- **A video that ends, is stopped or is taken away calls `ends(video)`** of every script that has it, once, and its
  `Playhead` goes back to the start; one that loops begins again instead.
  `a_cutscene_is_shown_whole_as_it_was_made_and_a_script_hears_it_end_and_lights_a_screen` plays it all through.
- **Verbs**: `play_video`, `pause_video`, `stop_video`, `seek_video(video, seconds)` and `video_at(video)`. A skippable
  cutscene is a script that asks for a press and calls `stop_video` on it; which press is the game's to say.
- **Over the whole screen** the frame shows `Showing::Footage` instead of the world: the last still in a `Footage` of
  four halves, drawn by `screened.slang` into the working picture with bars where its shape leaves room, and then
  through the same display mapping as the world. The interface is still laid over it, which is where subtitles go.
  `laurus capture` takes the same path through `Studio::screens`.
- **On a sheet in the world** the still is a texture of a parcel of its own, painted again in place
  (`World::repaint`) and read by an emissive material in working colours, so the screen lights what is near it.
- **Subtitles are to be timed by the same clock**: what a `Playhead` says is where the picture and the sound are, and
  words laid over a video come through the interface, which lies over the footage already.
- **Packing**: a video's file is gathered and exported as a sound's is, and `webm` and `mkv` are among the files a
  script may name.

## Tests and fixtures

`crates/laurus-video/tests/` holds three fixtures made for these tests, a few kilobytes each: `opus.webm` and `flac.mkv`
(64×32, twelve frames at 24 a second, lossless, a key picture every fourth, BT.709 limited, a tone of 480 Hz) and
`pq.webm` (10-bit BT.2020 PQ, full range). Their pictures are a pattern `made_from` in `tests/films.rs` writes again, so
`a_film_made_without_loss_is_decoded_to_the_very_samples_it_was_made_from` compares sample by sample. The fuzz targets
are `a_film_of_any_bytes_is_shown_or_refused` and `a_sequence_of_any_bytes_is_read_or_refused`.
