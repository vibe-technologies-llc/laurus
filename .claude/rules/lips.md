---
paths:
  - "crates/laurus-audio/src/mouth.rs"
  - "crates/laurus-audio/src/mouth/**"
  - "crates/laurus-runtime/src/lips.rs"
  - "crates/laurus-runtime/src/lips/**"
  - "crates/laurus-runtime/src/sound.rs"
  - "crates/laurus-runtime/src/films.rs"
  - "crates/laurus-runtime/src/motion/shaped.rs"
  - "scenes/speaks.toml"
---

# Lips that go with a voice

A speaking face moves its mouth by the sound of its voice, in any language with no text. `Mouthing` (`laurus-audio`)
tells the shape at a moment, `Faces` whose mouth, `Speaks` (`lips/families.rs`) what that is on the model.

## What a mouth does, told from a sound

- **Signal processing, no learnt weights**: mel bands matched (`Spread`) against speech sounds made in code from
  Peterson and Barney's vowels, nasals and hisses. Nothing recorded, licensed or sent.
- A `Mouth` is seven shapes and whether anyone speaks: shapes are what every language shares, phonemes would need a
  model each.
- Opening goes by loudness relative to the voice 1.5 s around, so soft recordings still open; a naturally soft vowel
  is not a soft word.
- Room noise is no voice; a lip stop closes without ending the word. Shapes glide and lead by 20 ms.
- Cannot tell: m from n, French, German and Turkish front round vowels, ah in dull recordings; music in the file moves
  the mouth.
- **Worked out as heard and kept nowhere** (cheaper than cooking), in 20 s stretches on rayon, ahead. A capture waits.

## Whose mouth it is

- **A `voices` sound is said by the first entity at or above it with a mouth at or below**. All its mouths speak if it
  has one itself or is a walker; several below otherwise: none. A script's is who played it.
- `said_by` names the speaker from anywhere, any group.
- **A mouth follows what is heard, not the frame** (`Playing::follows_what_is_heard`, `Desk::heard_at`), read where
  the sound will be when shown.
- Lips say the file of the language heard.
- Nothing is saved. A cut voice lets go over `SECONDS_A_MOUTH_IS_LET_GO_OVER`. The Timeline shows the moment's mouth.
- A sound none can speak is never worked out.

## A film's voice

- **A `video` says whose voice it carries as a `sound` does**: `said_by`, else the rule of who stands above, where its
  group is `voices` or of it (`sound.md`, *Groups of a project's own*). A film that names nobody is never worked
  out.
- **The mouth follows the sound the film is heard with** (`Films::says`): where the desk hears it, so a seek, a loop and
  another voice beside the film take it along, and a paused film holds it. It is worked out in the same stretches
  ahead as any voice, kept per film until the voice heard changes.

## A voice that is live

Who speaks over the network moves the mouths of the figure they play, their own too (`faces_say`, `voices.md`).

## What moves

- **Shapes are known by common names** (Oculus, VRM, VRoid, the 52 tracked, vowels, Rhubarb), prefix, case and dashes
  ignored; the first complete family only. Smiles and brows stay the clips'.
- No shape but a jaw joint: that opens (`Rig::opens`, `opens` degrees).
- **A `lips` part says what names do not**, shape by shape, with jaw, degrees and `share`.
- The voice lies over clips on mouth shapes only, and under a hand-set `morph`.

`scenes/speaks.toml`: tests and sample speak by synthesised voices, as no recording is kept in the tree.
