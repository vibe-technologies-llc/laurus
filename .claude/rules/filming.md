---
paths:
  - "crates/laurus-runtime/src/shooting.rs"
  - "crates/laurus-runtime/src/shooting/**"
  - "crates/laurus-runtime/tests/shooting.rs"
  - "crates/laurus-render/src/strip.rs"
  - "crates/laurus-audio/src/taping.rs"
  - "crates/laurus-video/src/writing.rs"
  - "crates/laurus-video/src/writing/**"
  - "crates/laurus-video/src/coding.rs"
  - "crates/laurus/src/shot.rs"
  - "crates/laurus-editor/src/filming.rs"
---

# A film made out of a game

`laurus film` and the Timeline draw a cutscene or a tape (`game-tests.md`) picture by picture, each as clean as a still, into
a WebM or a folder of pictures with their sound. Both go through `shoots_a_film`, which knows no window and no person.

## Time

- **The clock is the film's**: the world goes on by exactly one picture, then stands still until that picture is clean. No
  clock of the machine is read, so a film shot twice is the same to the byte
  (`a_film_shot_twice_is_the_same_to_the_byte_and_one_begun_later_goes_on_from_there`).
- **A picture shows the moment it is told at.** What is drawn lags a step behind the world (`scene.md`), so the world is
  `ahead` by that step for a cutscene; a tape is kept a hair past its steps, as in tests.
- Time is worked out from the picture's number, never summed, and a tape cuts it at its moments (`Winding`), the sound with it.
- Everything is waited for: loads, regions, what may sound, sounds and films read as they go.
- **The film ends** with its cutscene, its tape, or a wish to go elsewhere. The cutscene is that of the name or id, else the
  one that plays by itself, else the first; no other plays.
- Saves and settings go to a `Scratch`, so nothing of the person's is read or written.

## A picture

- **Drawn twice** (`Studio::filmed_onto`): once as played, by the `Strip`'s own eye, for how bright it is and how things move;
  then settled by the reference as a capture is (`scene.md`), through the lens, exposed as the played one.
- **The shutter smears the settled light once** by what the played one saw move (`smeared_as_was_played`), a tap a pixel and
  unshaken, where a played frame shakes few. The world is never moved within a picture, so shadows and mirrors do not smear.
- **A cut takes the eye's movement alone** (`Strip::cuts`); what moves by itself is smeared through it. The first picture of a
  film has nothing before it and is sharp; with `--after` the one before is drawn and dropped.

## Sound

- **The game's own mixer, asked for exactly the film's frames** (`Taping`), in stereo, without a sink. `fill_without_haste`
  waits for what is read as it goes, which the callback never does. What the limiter holds back is passed over.
- **In step**: a sound begins within two blocks (128 frames, 2.7 ms) after the picture that shows it, and as many frames are
  written as the pictures last. Opus moves it by at most one; WebM tells pictures to the millisecond. Played back by our own
  `video`, every picture of `arrival` came at its own number and its sound half a millisecond late, as a WebM's delay is read in
  whole ones; the test allows three blocks (`tests/shooting.rs`).

## Written down

- **`Reel` writes on a thread**, two pictures ahead through a bounded channel, so a long film takes no more memory than a short
  one: 10 800 pictures of 320x180 held 185 MB at most and 300 on the card, neither growing.
- **A file goes through `write_through`, a folder through `write_a_folder_through`**: whole or not there. Stopped, failed or
  panicked, nothing is left. A folder with something in it is refused.
- **A film is AV1 in ten bits and Opus** (`Writing`), encoders in `dependencies.md`. The muxer is ours: the one crate that is
  pure Rust cannot say colours. Sides are even; a key picture every two seconds; quality is fixed, not a rate of bits.
- **SDR is BT.709 under BT.1886**, sRGB turned into it so that `Coded` reads the same light back; **HDR is HDR10** with what it
  was mastered on. The stream and the container say the same. `Coder` is held to `Converter`, its way back.
- At 1920x1080 a picture of `arrival` settled and written took about 2 s, and 6 beside its fire (RX 9070 XT, shared with other
  work); writing AV1 alone is half a second to a second of that.
- A folder has `000000.png` and on, PQ in sixteen bits where HDR, and `sound.wav` in floats.

## Who asks

- `laurus film`: the first Ctrl+C stops and leaves nothing, the second quits at once.
- **The Timeline's *Film it*** (`Ask::Film`, `Dialog::Film`) asks about unsaved changes first, since the file is what is filmed,
  and films on a thread with a device of its own (`Filming`); the status bar says how far, the same button stops it, and closing
  the editor stops and waits. The editor knows no game plugin, so a game with one is filmed by its own program's
  `shoots_a_film`.

Look at one: `laurus film arrival --size 480x270 --for 2 --out <folder>`.
