---
paths:
  - "crates/laurus-audio/**"
  - "crates/laurus-pipewire/**"
  - "crates/laurus-runtime/**"
  - "scenes/**"
---

# Sound

Three parts that never wait on each other: the world says what sounds (`Sounds`, in
`laurus-runtime`), the `Desk` passes it on, and the `Mixer` makes samples wherever a backend asks
for them (`Sink`, in `laurus-pipewire`).

## The mixer

- **The sound callback is a real-time thread**: it takes no lock it could wait for, allocates
  nothing, frees nothing and logs nothing. The `Desk` and the `Mixer` (`desk_and_mixer`) share two
  rings of a fixed size; what a voice was reading from goes back through one of them when it is done,
  so the last hold on it is let go outside.
- **The mixer works in blocks of 64 frames at `RATE`**, 48 kHz, in as many speakers as the sink
  has. A voice is read between its samples by a windowed sinc, dulled by two poles, panned over the
  `Speakers` by their bearings and faded over 12 ms whenever what is heard of it changes, so nothing
  clicks. The limiter after it is the only place loudness is bent.
- **At most `MOST_VOICES`, the loudest.** All 64 cost about 9% of one core in a release build.
  `laurus-audio` is built at `opt-level = 3` even for `dev`, as the callback is not in time at 0.
- **`Ears::hear` is where a place becomes what is heard**: half as loud twice as far away, duller
  with distance, higher as it nears, muffled behind a wall. It is arithmetic over plain numbers
  and is tested as such. Sound that is `everywhere` skips all of it and keeps its own channels.
- **A sound is a `Piece`: a `Clip` read whole, or a `Reel` read as it is heard.** What says it lasts
  half a minute or more is a `Reel`; what is shorter, or does not say, is a `Clip`, capped in bytes
  and at a quarter of an hour. Both read WAV, FLAC, Ogg Vorbis, Ogg Opus and MP3 (`Decoding`), in one or
  two channels, and are heard as the same samples from anywhere in them and round their end
  (`music_is_heard_as_the_same_sound_read_whole_is_from_anywhere_in_it_and_round_its_end`).
- **What opens a sound is given to it** (`Piece::read_through`, `Opens`), since a file may be in a pack
  (`asset.md`) and the mixer knows nothing of assets. A `Reel` keeps it and opens the file again for each
  voice.
- **A sound written again goes on from where it was** in the file there is now
  (`a_sound_written_again_goes_on_from_where_it_was_and_a_broken_one_as_it_was`).
- **Each voice of a `Reel` has a thread of its own** that opens the file and keeps two seconds ahead in
  a ring of the voice's own (`Flow`). The voice is silent until a tenth of a second is there, and where
  the disk is late it is silent and goes on; it never waits. The thread ends when the voice is let go.
  A place is found by starting a tenth of a second early and dropping what comes before it, since MP3
  leans on the frames before the first one read. Opus is started a whole second early
  (`SECONDS_OPUS_SETTLES_IN`): after the 80 ms its specification asks for, music is still a tenth of full
  scale from what it is read whole, it is the same after 0.4 s, and speech takes up to a second.
- **What an encoder put around an Opus sound is cut off in `Decoding`** (`LeftToTrim`), as neither the Ogg
  reader nor the decoder does it: the samples its header says to skip, and those past the count its last
  page gives. Places are counted from the first sample heard, wherever the file's own count begins, so a
  loop closes exactly (`what_opus_puts_around_a_sound_is_never_heard_wherever_its_count_begins`). The gain in
  the header is the decoder's doing.
- **A seek in Opus never lands on the last page.** The Ogg reader takes the padding there for sound and
  places all of the page too early, so the search stops the most a page can last before the end and packets
  are passed over undecoded from there.
- **A damaged Opus file is an error or what can be heard of it**, held by sweeps of cuts, flipped bytes and
  packets of nonsense under a checksum made right again, as a checksum that is wrong only loses the page.
  `Recording` (`ogg.rs`) writes such files for the tests out of one second of a tone.
- **A voice that ended by itself is not begun again** while its sound goes on, so a file that breaks off
  is silent and said once, rather than opened again every frame.

## In a world

- **`sound` is a part**: `file`, `plays`, `loops`, `decibels` (as it is heard a metre away), `pitch`,
  `across` (within it a sound is all around) and `everywhere`. A file is found as a model is,
  beside the scene or among the sources and never outside them (`Roots`).
- **Where a sound has come to is the world's to know, not the mixer's.** `Sounds` counts on
  while nothing is audible or no sink is open, so `plays` turns false at the same time on a machine
  with no sound (`a_sound_ends_though_nothing_can_be_heard`), and one that comes into earshot is
  heard from where it has got to. Setting `plays` again begins it again.
- **The world's clock is the sound's**: paused is silent, half as fast is an octave lower. What is
  `everywhere` keeps real time and pauses with the rest.
- **A wall is a ray from the sound to the ears**, passing over what makes the sound and stopping
  short of the listener's own body.
- **What a scene names is read before it opens**; what a script names later is read on a thread of
  its own and is heard when it is there. One that is missing or makes no sense is said once and is
  over at once.
- **A sound is of a `group`** (`GROUPS`: effects, music, voices, ambience), and a person sets how loud
  each is and all of them together (`Volumes`, a resource of the world). What is heard goes by the
  square of it, so half way along a slider sounds about half as loud, and it counts before the loudest
  are chosen, so what is turned off takes no voice.
- **What a person prefers is `preferences.toml` among their settings** (`Preferences`), text with a
  header and steps, written a second after the last change by a session alone: a capture or a test
  writes none. One that makes no sense is said in the log and left as it is. `volume` and `set_volume` are the
  verbs for a game's own menu; the editor has them under *Sound* and under the game's Audio settings.
  Play mode volume is a separate gain at the mixer, remembered in the editor alone.
- **`play(file, at, decibels)`** is the verb for a sound that happens once: it makes an entity
  that goes when it has been heard (`GoesWhenHeard`).
- **The game and editor windows ask for sound** (`Session::with_sound`). A session, a capture or a
  test makes none by itself, and a sink that does not open is a warning and a silent game.

## PipeWire

- **A native client**, not PulseAudio or ALSA compatibility, on the C library
  (`dependencies.md` says why). `Sink` owns a thread with PipeWire's loop on it; nothing of the
  library leaves the crate.
- **The stream is made in the shape of the sink it is heard from.** The default sink's
  `audio.position` is read through the registry and the metadata, and the stream is made again when
  the default or its speakers change, so six speakers get six channels mixed for where they stand
  and not a stereo picture spread by the server
  (`a_tone_is_heard_from_its_side_and_from_the_speakers_one_changes_to`).
- **An `info` event carries only what changed**: one whose change mask lacks the properties comes
  with none, which is not the same as a sink with no position.
- **A server that goes away is waited for** and the stream made again; the game goes on.

### Testing sound

**No test plays on the speakers of whoever runs it.** `crates/laurus-pipewire/tests/served.rs`
hosts a PipeWire and a WirePlumber of its own (`Server`), with its devices turned off, no session
bus, and sinks that only pretend, and records from their monitors. Its socket is named in the runtime
folder, since a path of more than 108 bytes is no socket, and goes with it
(`a_hosted_server_leaves_nothing_in_the_runtime_folder`). The tests fail where none can be
hosted; `LAURUS_HOSTED_SOUND=skip` passes over them. Everything above the sink is tested by filling
from the `Mixer` by hand.
