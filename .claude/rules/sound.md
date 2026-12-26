---
paths:
  - "crates/laurus-audio/**"
  - "crates/laurus-pipewire/**"
  - "crates/laurus-runtime/**"
  - "scenes/**"
---

# Sound

Three parts that never wait on each other: the world says what sounds (`Sounds`, `laurus-runtime`), the `Desk` passes it on,
and the `Mixer` makes samples wherever a backend asks (`Sink`, `laurus-pipewire`).

## The mixer

- **The sound callback is real-time**: it takes no lock it could wait for and allocates, frees and logs nothing. `Desk` and
  `Mixer` (`desk_and_mixer`) share two fixed rings, one returning what a voice read so it is dropped outside.
  `assert_no_alloc` (tests only) holds it.
- **Blocks of 64 frames at `RATE`, 48 kHz**, in the sink's speakers: windowed sinc, two poles, panning by `Speakers`
  bearings, a 12 ms fade on any change so nothing clicks. The limiter alone bends loudness.
- **At most `MOST_VOICES`, the loudest**; all 64 cost about 10% of a core. `laurus-audio` is never built at `opt-level = 0`,
  `dev` included, as the callback would miss its time.
- **`Ears::hear` turns a place into what is heard** (half as loud twice as far, duller, higher nearing, `Bands`, `Bent`), as
  plain arithmetic. `everywhere` sound skips it and keeps its channels, on the front pair. `Falls` is the other ways of
  getting quieter (*How far a sound carries*).
- **A `Piece` is a `Clip` read whole or a `Reel` streamed** (half a minute or more). A `Clip` is capped in bytes and a
  quarter hour. Both read WAV, FLAC, Vorbis, Opus, MP3 and WebM or Matroska audio (`Decoding`), one or two channels, the
  same samples from any place and round the end.
- **What opens a sound is given to it** (`Piece::read_through`, `Opens`), since it may be in a pack and the mixer knows no
  assets. A file written again goes on from where it was.
- **Each `Reel` voice has its own thread** keeping two seconds in a ring (`Flow`), silent until a tenth is there and while
  the disk is late; it never waits. A seek starts a tenth of a second early (MP3 leans on earlier frames) and Opus a whole
  second (`SECONDS_OPUS_SETTLES_IN`): the spec's 80 ms is not enough, speech takes up to a second.
- **Opus encoder padding is trimmed in `Decoding`** (`LeftToTrim`), since neither Ogg reader nor decoder does: header
  pre-skip and what is past the last page's count, in container ticks (ms in Matroska, samples in Ogg). Places count from the
  first sample heard, so loops close exactly. The header gain is the decoder's.
- **A Matroska packet may not say how long it lasts**, and is taken as the longest Opus has (`most_a_packet_of_opus_lasts`), or a
  film would lose its first.
- **A film's sound is the same mixer without a sink** (`Taping`, `filming.md`).
- **An Opus seek never lands on the last page**: the Ogg reader counts its padding and places the page early.
- **A damaged Opus file is an error or what can be heard**, held by sweeps of cuts and junk under repaired checksums
  (`Recording`, `ogg.rs`).
- **Vorbis setup is checked before the decoder** (`Guarded`): symphonia 0.6.1 asserts and divides by it, and a panic ends the
  game (`Error::DamagedHeaders`). An unchecked chained stream ends the sound. `Guarded` goes once symphonia refuses these.
- **A voice that ended by itself is not begun again**, so a broken file is silent and said once.

## What is asked of a sound as it is brought in

`brought.toml` (`asset.md`) may ask that a sound be `mono`, that the quiet at its ends be cut (`silence_under`) and that its end be
faded into its beginning (`loops_over`), done in that order by `tailored` (`laurus-audio`, `tailoring.rs`).

- **Read twice, never held whole**: the first reading finds how long it is and where it is loud, the second writes. Only the beginning
  a loop is faded over is held, at most `LONGEST_LOOP` seconds.
- Mono is the mean of the channels. A few milliseconds of the quiet are left and fade (`SECONDS_LEFT_OF_THE_QUIET`); one all quiet is
  kept as a hundredth of a second of silence and told.
- **A loop closes to the sample**: what follows the last frame kept is the first one, faded by square roots, which are the same bits on
  every machine. A fade is never longer than half the sound, which is shorter by it.
- **Kept as a wave of 32 bit floats** (`Library::sound`): nothing in the tree writes a smaller form without loss, whole numbers would
  clip what a decoder and a fade bring over one, and it is sought to the frame. It is as large as sound unpacked, 384 kB a second of
  stereo at 48 kHz, in an export too.
- What lies before the wave says what was cut (`SoundCut`). `recorded_at` opens every sound and steps over it (`SoundKept`), so one
  kept is read and streamed as any other, from the library or a pack.
- `Voices` is where it is asked for (`Tailor`), on the thread that reads: until it is cooked the sound waits as a slow file does.
  Lengths are of what was cooked. Subtitles move by what was cut before the sound they are timed by (`begins_after_in`).
- A voice beside a film is left as it is, or it would leave the picture; so is a film's own sound.

## Two ears

- **Headphones put each voice through a `Head`** (`head.rs`); speakers get the same panned samples as ever. `Room` knows
  which, and switching fades over 12 ms.
- **The head is worked out, not measured**: a sphere of 8.75 cm (Woodworth), Brown and Duda's shadow filter, and notches,
  crest, shelf and shoulder echo for ear and body. A measured HRTF was refused: one person's ears, licensed data, known only
  at measured directions.
- **It is held to a hard sphere** (`at_a_sphere`): delay within 15%, near ear within 2.5 dB to 4 kHz, far ear darker above 1
  kHz since no head has the bright spot.
- **All is relative to straight ahead**, where headphones sound right; within `across` it fades to nothing.
- **A turning head cross-fades over 8 blocks, never glides a delay**, or it adds tones.
- **Each voice has a line of echoes** (`echo.rs`), two thirds of a second, one tap per `Reflection`. A tap moving under a
  hundredth of a second glides; farther is another wall, faded out and in. No echo costs nothing; an ended voice rings on.
- A voice that ended rings out for `BLOCKS_TO_RING_OUT`. `KEEPS_NUMBERS_NORMAL` keeps filters out of slow subnormals.

## Where it is heard from

- **The view, unless an entity has `ears`** (`HasEars`, `sound/ears.rs`): its place, turned as the view (`view`) or as it
  is (`itself`). Every user of the ears asks `ears_of`, or the host passing voices on `place_of_the_ears`.
- **Of several, those at or under the entity of this screen's player** (player one with no net), else the first by id;
  hidden or at rest do not count. With none, or while a cutscene's camera leads, the view hears, to the bit.
- Water, walls, echoes, the room and the ring go by the place of the ears. An edited world is heard from the editor's view.

## How far a sound carries

- **`carries` is metres past which a sound is not mixed** and takes no voice, its time going on as of any unheard one.
  Without it `falls` says nothing and samples are as ever.
- **`Falls` (`laurus-audio`, `falls.rs`) is one gain of the way**: `naturally`, the inverse law eased to nothing by a
  smooth step over the last fifth; `evenly`, whole as far as `across` (never past four fifths of `carries`) and straight
  from there to nothing. It takes the way round an edge and an echo's way, and scales what is sent to the room.
- Minds and captions go by it, by the straight way. Storms and films carry without end.
- **`passes_by` off keeps the pitch**: nothing nearing bends it.

## The ring of a place, said

- **`ring` changes the traced room where the ears are** (`sound/ring.rs`): `rings` times as long, `loud` on what is sent,
  0 of `rings` sends nothing. It multiplies, so where the solids give no ring there is none, and the mixer's longest
  ring still bounds it.
- **It comes on over `eases` metres within its edge**, each holding ring taking over from the larger ones by its share, so
  the smallest has the last word and no edge jumps.

## In a world

- Which sounds play, how loud each comes to the ears and why one is not heard is seen while a game is made
  (`making.md`, *What is heard*).
- **A `sound` file is found beside the scene or among sources, never outside** (`Roots`). `file` may name several, one a
  line (`AnyOf`, `Kind::Files`, `MOST_FILES`), still one text so nothing migrates (*One of several files*).
- **An `engine` beside a sound plays the car or boat it hangs from** (`sound/engine.rs`): pitch by `rpm`, quieter `let_off`
  throttle (braking counts). Both glide (`SECONDS_AN_ENGINE_GLIDES_OVER`) as rpm jumps; the glide is not saved.
- **With no `file` an engine is a hum made in code** (`hum`), so no recording is in the tree; its trace passes the whole
  vehicle, minds do not hear it and it has no subtitles. A `storm` beside a sound is rain or thunder (`sound/storm.rs`,
  `weather.md`).
- **The world, not the mixer, knows where a sound has got to**: `Sounds` counts while inaudible or with no sink, so `plays`
  ends alike without sound (`a_sound_ends_though_nothing_can_be_heard`).
- **The world's clock is the sound's**: paused is silent, half speed an octave lower. `everywhere` keeps real time, pauses
  too, but goes on through a script's momentary stop, or every blow would cut the music.
- **At rest (`scene.md`) a sound gives its voice up at once and keeps its place**, and is not over meanwhile; music stops where it was
  too, a film and a story's voice likewise.
- **A film on a sheet is a sound standing there** (`OnASheet`, `video.md`): same walls, room, echoes and ranking, no pitch
  bend. `Films` keeps voice and clock.
- What a scene names is read before it opens; what a script names later, on a thread. A missing one is said once and is over.
- The mixer tells where each voice is once a block through atomics (`Desk::heard_at`, `Whereabouts`), which video follows.
- **Music in layers is not a voice** (`music.md`); an `everywhere` `sound` serves for one unfollowed file.
- **Volumes are per group of the five** (`GROUPS`; *Groups of a project's own*) and a master (`Volumes`), by the square of
  the slider and before the loudest are chosen, so a muted sound takes no voice.
- **Preferences are `preferences.toml` among settings** (`Preferences`, with header and steps), written a second after the
  last change by a session alone, never by a capture or test; a broken one is logged and left. Play mode volume is a separate
  mixer gain kept by the editor.
- **The sink says what sound is heard through and a person may overrule** (`HEARD_THROUGH`: Automatic, Headphones,
  Speakers).
- A sound's subtitles are WebVTT beside it, shown near enough to be heard well, whatever the volumes.
- `SentTo` sends a sound to a moment of its file, for a cutscene taken up halfway. `play` makes a `GoesWhenHeard` entity.
- **An edited world is silent but for timeline cues and the voice of a story** (`hears_what_is_cued`, `cutscenes.md`, `story.md`), told where each sound must be.
- **Only windows ask for sound** (`Session::with_sound`); a sink that does not open is a warning and silence.

### What lies between, echoes and rooms

- **`Hearing` answers what a sound meets** (`physics.md`): solids, and models with none, by their own triangles, off by a
  fiftieth of size and at most 0.1 m (`barrier_of`, `models/heard.rs`). Cut pictures, light-through leaves and skinned or
  jointed models are left out as foliage, nets and people. Triangles, not a box or hull, so a house's doorway stays open.
  Over `MOST_TRIANGLES` it is taken coarser; built where the model is read, never on a frame.
- **A script's ray says the same stuff the ear takes a shape for** (`made_of`, `stuff_at`): a `solid`'s `sounds_like`, a
  terrain's cover's where it says one, a limb as cloth, a walker as nothing said, which the ear takes for stone. A ray never meets a model that has no `solid`.
- **A model's stuff is guessed per triangle from its materials** (`Material::made_of`, `asset.md`): glass, wood, cloth or
  metal where the file says, else stone. Each stuff of one model is crossed once, up to `MOST_FACES_MET`.
- **What a clip moves stops a sound where it now is**, per joint (`Rig::what_each_swings_with`, `Leaf`, at most
  `Barrier::MOST_LEAVES`, the widest), and only by the model's own clips. A gate with skinned leaves reads as a figure and
  needs a `solid`; what hangs from a figure that moves is no wall.
- **A solid has the last word** (`Barred`, `sound/barred.rs`): a model with one on, above or below it is heard by it alone,
  as are walked models, pieces and cloth; give one to fix a wrong guess (`sounds_like`). A model within half a metre of a
  solid on the same way counts once. What is under `NARROWEST_HEARD` is no wall, and a sound passes over the model it hangs
  from if under three metres.
- **What lies between keeps some of the sound** (`acoustics/openings.rs`), up to four things, stopping short of the listener
  (`SHORT_OF_THE_EARS`). Where the way is shut, edges are sought in eight ways to ten metres, the sound heard from there with
  Maekawa's loss (24 dB at most). The edge is sought in the face's plane and traced a millimetre past it, or a single-sheet
  wall is missed.
- **An opening lets in as much as it is wide** against the first Fresnel zone per band, the same measure open or round an
  edge, so a door opening lets sound in gradually at any frame rate. What runs alongside the way narrows nothing. It glides
  over 0.15 s, traced on rayon.
- **An echo comes from where the sound is** (`acoustics/echoes.rs`): image sources in the six walls about sound and listener,
  kept if the way meets the wall and the wall is seen from the sound. One under 0.7 m longer than the direct way is left out
  until 1.7 m, or floors would comb. Only the `MOST_ECHOING` loudest, within 300 m.
- **The room is traced from the ears each frame** (64 rays, three bounces, escapes absorbed), rung by Eyring's formula and
  critical distance, gliding half a second, sent on change (`Desk::rings_for`).
- **It rings in the mixer** (`reverb.rs`): sixteen prime lines, a Householder mix, three bands, pre-delay; each voice sends
  `sent` of it.
- 64 sounds cost about 1.5 ms of a core a frame among solid houses (`what_many_sounds_in_a_town_cost_a_frame`). Sounds not
  among the loudest are retraced every fourth frame.

## A sound that faces a way

- **`narrows_to` and `behind`** (`Faces`): heard whole in a cone ahead, -Z as walkers and cameras look, then quieter by a
  smooth step to `behind` decibels right behind. 360 degrees or nothing lost is no facing at all, to the sample.
- **The loss falls most on the highs** (`OF_THE_LOSS`: all of it, 0.6 of it in the mids, 0.15 in the lows), in decibels, so
  what is behind is duller as well as quieter. `Losses::by_facing` tells it.
- **The way the sound left counts**: to the ears, to the edge it bends round, to the wall an echo comes off. The room is
  sent the mean of the whole ball (`kept_all_round`), so one facing away is still heard by its room.
- Within `across` the loss fades out, or passing through a sound would jump. The mixer's own slews glide a turn.
- Everywhere sounds, storms and films face no way, and minds hear alike all round.

## A sound along something

- **`along` is where it is heard from** (`Stretched`, `sound/along.rs`): `point`, where it stands; `box`, the nearest place
  of a box turned and grown with it (`size` about it, else its `block`'s, standing on its place; without either a point);
  `curve`, of the line through its own `point`s or those of what it is right below.
- **The line is the one that thing draws**: a river's `Course` stations where it has one, else the `Rail` through the points.
  It is laid again only when the river is or the points move (`LaidLines`), in chunks with bounds; a frame allocates nothing.
  A hundred rivers of 6 km take about 4 ms a frame unoptimized.
- **What is nearly as near counts too**: everything within a quarter of the least distance (1 to 8 m), by its length and by
  the square of how far within. The mean of the ways to it is where it is heard from, at the least distance, and the shorter
  the mean the wider it is spread (`Nearest`), so it goes over from one bend to another with no jump and is all around in a
  loop's middle. Inside a box or on the line it is all around.
- **Its pitch bends by the thing's own way** (`closes_in`), never by the place sliding along it, nor by the ears nearing.
- Walls, echoes, the water's face, ranking, subtitles, minds and what is told all take the place it is heard from; facing
  goes by the entity. Storms and everywhere sounds have no along.

## Ears under water

Ears and source are each in air or water; both in air is the samples unchanged.

- **The ears are under where the eye is**: `Depths` (`depths.rs`) answers both the murk and the ears, so seen and heard never
  part (sheet, sea wave, river, `basin`, not where `keeps_out`). Minds and captions ask it too. In three dimensions a
  `fluid` without a sheet covers neither.
- **A flat scene seen from the side has ponds**: a `fluid` that `is_water` (`LIGHTEST_THAT_IS_WATER`, the line between water
  and wind) counts to ears, minds and captions, shape, sprite, box or tiles, its face the level top as physics has it
  (`face_of_a_pond_over`), asked at the point in the plane. Nothing is coloured. Seen from above (`falls = false`) a pond
  does not mean under: a swimmer's head is above it.
- **They go under and up over 0.12 s** (`EARS_ARE_FLOODED_OVER`), so washing waves neither click nor differ by frame rate.
- **A wet ear is a diver's, not a microphone**: nothing is lost with distance, but all is dulled by two poles at
  `HIGHEST_HEARD_BY_WET_EARS`, 900 Hz (Brandt and Hollien, 1967).
- **The face takes 29.5 dB** (`LOST_ACROSS_THE_FACE`), either way.
- **What stands at the face is on both sides** (`Sided`, `sound/sides.rs`), within half a metre or half its `across`, or a
  bobbing source is cut to pieces; physics agrees.
- **A carried sound is heard in air while the top of its bearer is** (a wader speaking). An `engine` shakes the hull and is
  heard both sides.
- **Water carries sound at 1480 m/s** (`SOUND_GOES_IN_WATER`) for its share of the way: less pitch bend, sooner echoes,
  longer waves for occlusion. Ears are a quarter as far apart in time with no head between; speakers keep a quarter of the
  side.
- **The room is traced from the ears under water too**, walls taking at least half.
- **Refused physics**: refraction at the face (air sound would come from overhead or not at all), sound through walls under
  water (a wreck would have no inside), echoes off the face.
- **`everywhere` has no side unless `everywhere_in` says** `air` or `water`; no file can tell a wind from a score.
- Rain is dulled but as loud from below; thunder is of the air. Volumes, `gives_way`, `treats` and lips ignore water.
- **Captions count the face** by the loss the ears take, by the sides they are heard by, so what a hearing player can still
  make out stays written: a line near enough to be heard well after `LOST_ACROSS_THE_FACE`, which is nearly none on the far
  side. A side the ears have left still counts for `SECONDS_A_SIDE_LEFT_IS_STILL_CAPTIONED` (a second), so washing waves and
  bobbing do not blink words, coming up shows them at once and a dive takes them a second later. Lines `everywhere`, of
  stories and of cutscenes stay; with no output device nothing is taken.
- With no water, samples are unchanged (`water_that_neither_is_in_leaves_every_sample_as_it_was`).

## Led by a script

- **`sound_at`, `sound_lasts`, `seek_sound`, `fade_sound`, `fade_out_sound`** (`sound/led.rs`) act on any entity with a
  `sound`, what `play` gave included. The world answers: `Sounds` writes each place into `SoundHead` and lengths into
  `Lengths`, so numbers are the same with no sink. `sound_lasts` is `()` until the file is read.
- **Going to a place is a new voice.** The old one leaves over 12 ms as the new comes in from nothing; a `Reel` reads on
  its own thread and comes in once it has enough. A place past the end ends it, a loop goes round, under 0 is 0.
- **A fade is the mixer's line, per sample, linear in amplitude** (`Fade`, `Fading`), 12 ms at the least, from where the
  last one stands. `Heard` carries where it goes and how long is left, in real seconds, so the world (`Level`) keeps it
  by the sound's own clock, pace and pause, and a voice begun midway begins as loud as it is then.
- **It is told in the part**: `faded_by` (decibels on top of `decibels`, silent at -100 in all), `fades_over` and
  `stops_faded`. `decibels` is left as it is. A fade stays until another; a sound that stops itself faded forgets it, so
  it plays again as loud as ever.
- **A save keeps those fields and no place**: the sound begins again as any does, already at the end of its fade, and one
  fading out is over at once. **Who joined is told the fields** and fades over the same time from where they are; a seek is
  this machine's alone, as the place in a file is.
- **`at_once`** bounds how many sounds of one `file` text get voices, counting the one that says it: the loudest, as the
  mixer's own limit does. The rest are silent and counted, and may come in when one ends.
- **`apart`** refuses a beginning sooner than so many seconds after that `file` last began, the refused one being over at
  once (`Rang`, by the sound's own clock, `LONGEST_APART`). A seek or a cue is no beginning. Of those of one step, the
  first met begins.
- Both are 0 by default, fields of `sound` and keys of the table `play` takes as its fourth argument.

## One of several files

- **Which file plays is worked out, never drawn** (`sound/turns.rs`, `which_of`), from the sound's id and `turn`: every file
  once a round, none twice running, no clock and no script dice. `pitch_strays` (a ratio) and `volume_strays` likewise, off
  by default.
- **`turn` is a part field** counted when a sound is over, not begun, so saves, tapes, prefabs and joiners agree. One file
  that strays by nothing never writes it. Setting it begins anew.
- **Coming round is a beginning** for several files: the next is begun by a frame, so not sample-tight (one looping file is,
  in the mixer). Thunder takes another for each flash.
- **A missing file is said once and never taken**; the sound waits until all are known, since the choice depends on it.
- **`play` with several files counts by their text** (`Played`, saved), where the script runs, so players may hear different
  ones for a step; what all must hear alike is a `sound` of its own.
- Lips, subtitles and screen reader follow the file taken; a mind hears `decibels` however far it strays.
- A served game counts turns unheard (`Sounds::counts`, `Unheard`), so joiners hear the host's files.

## In the language that is spoken

- **A language's file lies beside the voice** (`voices.rs`): `line.de.ogg` beside `line.ogg`, any format, the same preferred.
  Everything names the file as made (`Sounds`, `Spoken`). Any `sound` may have them by its files alone; one with none is
  heard to the sample as before.
- **`HeardIn`: the language asked, else the game's own if beside, else the file named**, which must exist. A missing one is
  logged once per line and language.
- **The language is the person's** (*Voice language*, `VOICE_LANGUAGE`, like the words by default), offered only if several
  exist (`VoicesOfTheGame` scans off the frame). Scripts have `voices_in`, `voice_languages`, `set_voices_in`; the tape
  keeps it. Elsewhere it follows the words shown unless `VoicedIn` (`--voices`, *Voices* under Display) says.
- The turn is the same in every language.
- **A sound is over when it is over for all who hear it** (longest language here and among those playing together, `net.md`),
  so scripts need no line lengths.
- **One stopped where the named file would end rings on to its own end** (`those_that_ring_on`, so a cue does not cut the
  German); stopped earlier it is cut. A skip marks `IsCutShort`.
- **A language changed mid-voice goes on at the same share**, not second; the old is heard until the new is read.
- **A save holds no language**, only the named file, turn and play state.
- A voice written beside a line or a film while running is heard from then on (folders watched; a film is dubbed again,
  `Redubbing`, once it is not being dubbed already).
- Sample `scenes/speaks.toml`; lips, subtitles, films, music and export say their part in their own rules. About 1 to 3 µs a
  line to look (`what_looking_for_the_voices_of_thousands_of_lines_costs`); only the heard voice is held.

## Groups of a project's own

- **`[sound]` of `project.toml` names them** (`groups = { radio = "voices" }`): a name of its own and which of the five it is
  of. The name is of small letters, digits and `_`, 32 at most (`is_a_group_name`), and none of the five nor `all`.
- At most `MOST_OWN_GROUPS`. One too many, a bad name or a parent that is none of the five leaves out that group alone, said
  once (`GroupLeftOut`) and by `laurus check`.
- **`SoundGroups` says which group of the mixer a name is.** A scene without a project has the five alone, and who joined
  reads the project's files as the host does.
- **A name no group has**, as in a scene moved to another project, never refuses the scene, and is said once and by
  `laurus check` with what comes of it (`WhatComesOfIt`):
  - **What is said of it is said of nothing**: a `treats` of it treats nothing and a `gives_way` naming it in either field
    gives no way, so what the scene did not name is never treated or turned down in its place.
  - **What is heard in it is heard in its part's usual group** (`HeardInAGroup`): a `sound` as effects, a `video` as
    cutscenes, a story's speaker as voices (`A_SPEAKERS_GROUP`).
- **What is said of one of the five holds for those of it**: its volume (a person's sliders stay five and none is stored for
  another), what is a voice (`is_a_voice`, so minds, lips and the voices an export owes), `gives_way`, `treats` and being well
  heard (`Ways::is_of`; no group sinks for its own sound). What is said of a project's own holds for it alone.
- **A `treats` of one of them counts in place of its parent's**, not on top, even with no `share`. Without one it takes after
  the parent's (`takes_after`) but for the ringing tone, which would be doubled. Ways count by the deepest as ever.
- **A field that takes a group is `Kind::Group`**: its first choices, or any name a group could have. The inspector offers
  the project's after the five.
- With none of its own a project sounds the same to the sample, and so does a sound moved into one that nothing is said of
  alone.
- They are read as a scene opens, so a `project.toml` changed meanwhile counts from the next.

## One group makes way for another

- **`gives_way`** (`GivesWay`, `sound/ways.rs`): a `group` sinks `by` decibels while group `to` is well heard, `over` and
  back. A part on any entity, not a project setting, so scripts, lanes, saves and joiners have it.
- **Well heard is the subtitles' rule**: within 20 dB of recorded at the ears (`QUIETEST_WELL_HEARD`) and not muted; videos
  and music count and sink too.
- **The deepest way counts, never their sum**, a way never deepens another's, and the person's volume multiplies beneath.
- **It is worked out in the mixer** (`giving_way.rs`) from the previous block, a line in decibels ramped per sample, so no
  step at any block or frame rate; sends to room and echoes sink too. Zero length takes 12 ms. Unused, samples are unchanged.

## A group that is treated

- **`treats`** (`Treats`, `sound/treatments.rs`) changes what a `group` or `all` sounds like while present: `keeps_from` to
  `keeps_to`, `driven`, `louder`, `share`, `rings` at `rings_at`. A part like `gives_way`.
- **The engine names no telephone**: a few numbers a game sets (`scenes/dive.toml`); a list of names would miss the one
  asked for.
- **It eases `over` its time** (pitch by octave, loudness by decibel), never quicker than 12 ms; a scene's opening or a
  save's is there from the first sample.
- **On one group the greatest `share` counts, then the first id**, never chained, since order could not be told. A group's own
  is heard before `all`'s.
- **Worked in the mixer by block** (`treating.rs`), per voice before pan, echo and room, music as a piece, `all` before the
  limiter. Band slopes are 24 dB an octave; the drive sits between the upper halves and keeps ordinary loudness.
- **A ringing tone is never above -30 dB** (`LOUDEST_RINGING`), all together; it follows volumes and rests when paused.
- A treatment of nothing changes no sample; a scene left goes silent still treated, so a voice is not let out of its
  telephone.
- A treated voice costs 0.15% of a core (`what_ears_under_water_and_treated_groups_cost`).

## PipeWire

- **A native client on the C library** (`dependencies.md`); `Sink` owns a thread with the loop and nothing leaks out.
- **Where the game is heard is where its stream links** (`Ways`), from registry links, not `default.audio.sink`: PipeWire
  1.6.12 tells metadata changes only to whoever asks for all at that moment (70 of 80 heard), while a link is told to all,
  and moves of this stream alone show. The default counts until a first link; with no link the last sink still counts, or
  the stream is remade forever.
- **A sink with no device and no self-description is followed onward** (an equaliser) to one that can say.
- **The stream takes the sink's shape** (`audio.position`) and is remade only when speakers differ; the server remembers
  where a person moved it.
- **Headphones are known by any one word** (`worn.rs`): form factor or icon of sink or device, or the route's `port.type`
  (the only one that changes on plugging in). A route never says a headset is none. Sink and route match by `device.id` and
  `card.profile.device`. A `Head` is used only on two channels; a self-made sink takes the person's word.
- **What is worn reaches the callback by an atomic**, not the mixer lock, which would fail and silence it.
- **An `info` event carries only changes**: missing properties are not a sink with no position.
- A server that goes away is waited for and the stream remade.

### Testing sound

**No test plays on the runner's speakers.** `crates/laurus-pipewire/tests/served.rs` hosts its own PipeWire and WirePlumber
(`Server`, `SINKS`), devices off, no session bus, recording monitors. The socket is in the runtime folder (108-byte path
limit) and everything dies with a killed test (`platform.md`, *Testing a window*). Tests fail where none can be hosted unless
`LAURUS_HOSTED_SOUND=skip`. Above the sink, tests fill from the `Mixer` by hand; routes cannot be hosted, so `Route` is read
from pods written as the server writes them.
