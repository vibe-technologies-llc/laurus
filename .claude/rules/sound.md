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
  so the last hold on it is let go outside. `assert_no_alloc` holds a test of it to that, as a dependency for tests alone.
- **The mixer works in blocks of 64 frames at `RATE`**, 48 kHz, in as many speakers as the sink
  has. A voice is read between its samples by a windowed sinc, dulled by two poles, panned over the
  `Speakers` by their bearings and faded over 12 ms whenever what is heard of it changes, so nothing
  clicks. The limiter after it is the only place loudness is bent.
- **At most `MOST_VOICES`, the loudest.** All 64 cost about 8 to 10% of one core in a release build before speakers, and about 12%
  through headphones as the head turns; with the echoes of 16 of them, the most there are, about 2% more either way
  (`what_all_voices_cost_as_a_head_turns`).
  `laurus-audio` is never built at `opt-level = 0`, `dev` included, as the callback is not in time there.
- **`Ears::hear` is where a place becomes what is heard**: half as loud twice as far away, duller
  with distance, higher as it nears, kept by what it passes through in three `Bands`, and heard from round
  an edge where it is `Bent`. It is arithmetic over plain numbers and is tested as such. Sound that is `everywhere` skips all of it and keeps its own channels, through headphones too, and is
  heard from the front pair where there is one, however many stand behind.
- **A sound is a `Piece`: a `Clip` read whole, or a `Reel` read as it is heard.** What says it lasts
  half a minute or more is a `Reel`; what is shorter, or does not say, is a `Clip`, capped in bytes
  and at a quarter of an hour. Both read WAV, FLAC, Ogg Vorbis, Ogg Opus, MP3 and the Opus or FLAC of a WebM or
  Matroska video (`Decoding`), in one or two channels, and are heard as the same samples from anywhere in them and round their end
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
  page gives, each counted in the container's own ticks (milliseconds in Matroska, samples in Ogg) and turned into
  frames (`the_sound_of_a_film_is_heard_whichever_codec_it_is_kept_in`). A container that says how long the whole
  lasts and nothing of its track is taken at its word, so a long video's sound is a `Reel`. Places are counted from the first sample heard, wherever the file's own count begins, so a
  loop closes exactly (`what_opus_puts_around_a_sound_is_never_heard_wherever_its_count_begins`). The gain in
  the header is the decoder's doing.
- **A seek in Opus never lands on the last page.** The Ogg reader takes the padding there for sound and
  places all of the page too early, so the search stops the most a page can last before the end and packets
  are passed over undecoded from there.
- **A damaged Opus file is an error or what can be heard of it**, held by sweeps of cuts, flipped bytes and
  packets of nonsense under a checksum made right again, as a checksum that is wrong only loses the page.
  `Recording` (`ogg.rs`) writes such files for the tests out of one second of a tone.
- **What a Vorbis file sets its decoder up with is looked through before the decoder sees it** (`Guarded`,
  between the file and `symphonia`): 0.6.1 asserts and divides by what the setup says, and a panic ends the game. A
  codebook with no dimension, no word or values that do not fill its lattice, a floor with two points in one place
  or with sixteen books, is `Error::DamagedHeaders`. What nobody looked through, as a stream chained after the
  first, is where the sound ends. Once symphonia refuses these itself, `Guarded` goes.
- **A voice that ended by itself is not begun again** while its sound goes on, so a file that breaks off
  is silent and said once, rather than opened again every frame.

## Two ears

- **Through headphones a voice goes through a `Head` of its own** (`head.rs`) and reaches both ears; before speakers it is panned
  by the same samples as ever (`speakers_are_panned_to_the_same_samples_whatever_the_sink_says_it_is`). `Room` knows which,
  and going from one to the other fades over the 12 ms anything does.
- **The head is worked out, not measured.** The way to each ear is that round a sphere of 8.75 cm (Woodworth's), which
  gives the delay and, close by, the difference in level. Its shadow is the one-pole one-zero filter of Brown and Duda. A
  notch that rises from 5 to 10 kHz with height, a crest at 8 kHz from above, a shelf that takes the highs from behind
  and from below, and one echo off the shoulder for what is above stand for the outer ear and the body. A measured set
  was passed over: it is the ears of one person, data with a licence to keep in the tree, and known only in the directions
  it was taken in, so the delay has to be cut out of it and put back to move between them. What this one knows less well
  is height, which depends on whose ears they are.
- **It is held to the exact answer for a hard sphere** (Duda and Martens, `at_a_sphere`): the delay to within 15%,
  0.66 ms at the side for the highs and a third more for the lows, the near ear to within 2.5 dB up to 4 kHz and the far one
  up to 1 kHz. Above that the far ear is darker than a sphere's by up to 11 dB, since the bright spot right behind a
  sphere is in no head
  (`each_ear_hears_the_highs_a_sphere_would_let_it`).
- **Everything is told against what is straight ahead**, as headphones are made to sound right there: the shadow is
  none in front, and what is left is a notch of 6 dB at 7.5 kHz, half as deep as ears have
  (`what_is_straight_ahead_keeps_its_colour_and_what_is_all_around_has_none`). Within `across` it fades to nothing.
- **A head turns by crossing over, never by a delay that glides**: each ear is heard as it was and as it is to be, four
  lanes side by side, over 8 blocks, and the next turn begins from where that ended. A whole turn a second, told 60 times,
  leaves what it adds to a tone 38 dB below it
  (`a_head_that_turns_quickly_hears_neither_a_step_nor_a_second_tone`).
- **Each voice has a line of its echoes** (`echo.rs`): what it plays, kept for two thirds of a second and tapped once for each
  `Reflection`, later, duller and from its own side, by the speakers' panning or by the two ears of a sphere. A tap whose delay
  moves by less than a hundredth of a second glides there, as an echo's pitch bends when one walks to a wall; a farther one is
  another wall, and is faded out before the new one is faded in. A voice with no echo keeps no line filled and costs
  nothing, and one that ended goes on for as long as its echoes are still under way
  (`a_sound_nobody_hears_straight_is_heard_by_its_echo_and_its_echo_outlasts_it`).
- **A voice that ended rings out** for as long as a `Head` remembers (`BLOCKS_TO_RING_OUT`), so the far ear hears its end.
  `KEEPS_NUMBERS_NORMAL` is added to what goes in, as filters that run out into silence are slow in subnormal numbers.

## In a world

- **`sound` is a part**: `file`, `plays`, `loops`, `decibels` (as it is heard a metre away), `pitch`,
  `across` (within it a sound is all around), `everywhere` and `everywhere_in` (*Ears under water*). A file is found as a model is,
  beside the scene or among the sources and never outside them (`Roots`).
- **`file` may name several, one a line** (`AnyOf`, `Kind::Files`, at most `MOST_FILES`), and each time the sound begins another is taken
  (*One of several files* below). It stays one text, so what is said of one file reads as it ever did and nothing is migrated.
- **An `engine` beside a sound makes it the engine of the car or boat it hangs from** (`sound/engine.rs`): its `pitch`
  goes from `at_idle` to `at_most` times the sound's own as the `rpm` of `Driving` goes from a car's `idle` to its
  `redline`, or from nothing to a boat's `rpm`, and it is `let_off` decibels quieter with the throttle let go, braking
  counting as let go (`an_engine_is_heard_at_the_pitch_of_its_rpm_and_louder_with_its_throttle`). Both glide over
  `SECONDS_AN_ENGINE_GLIDES_OVER`, since the rpm jumps as a gear is changed or the clutch bites
  (`an_engine_that_jumps_in_rpm_glides_to_its_pitch_without_a_click`). The glide is not saved: an engine newly heard
  starts at what its rpm is, which a save keeps (`an_engine_comes_back_from_a_save_at_the_pitch_its_rpm_was`).
- **An engine's sound with no `file` is a hum made in code** (`hum`), a second of partials of 30 Hz that closes on itself,
  so no recording is kept in the tree. What is between it and the ears is traced past the whole car or boat, or its own
  body would muffle it from behind. With no file a mind does not hear it and it has no subtitles.
- **A `storm` beside a sound makes it the rain or the thunder of the scene** (`sound/storm.rs`, `weather.md`).
- **Where a sound has come to is the world's to know, not the mixer's.** `Sounds` counts on
  while nothing is audible or no sink is open, so `plays` turns false at the same time on a machine
  with no sound (`a_sound_ends_though_nothing_can_be_heard`), and one that comes into earshot is
  heard from where it has got to. Setting `plays` again begins it again.
- **The world's clock is the sound's**: paused is silent, half as fast is an octave lower. What is
  `everywhere` keeps real time and pauses with the rest, but goes on through a world a script stopped for a moment, or
  every blow would cut the music
  (`a_world_that_is_stopped_for_a_moment_is_silent_but_for_what_is_heard_everywhere`).
- **What a sound meets on its way is asked of `Hearing`** (`physics.md`): the solids, and the models that have none.
  A model without a `solid` is a wall by its own triangles, off by a fiftieth of its size and at most a tenth of a metre
  (`barrier_of`, `models/heard.rs`). What is cut by its picture, a leaf light falls through and what is skinned or hangs from a
  skeleton's joints is left out, as foliage, nets and people are no walls
  (`leaves_and_what_is_cut_are_no_wall_nor_is_a_figure`). The model itself was chosen over a box or a hull around it, since a house is one model
  and its doorway must stay open (`a_house_is_heard_as_it_stands_with_its_doorway_open`). A whole street of four million triangles is kept
  by 80 000, off by 0.4 m, in 14 MB: `MOST_TRIANGLES` is the most, and what has more is taken twice as coarse until it has not.
  It is worked out where the model is read and never on a frame.
- **What such a model is made of is guessed from its materials, triangle by triangle** (`Material::made_of`, `asset.md`): glass where
  light passes, wood or cloth where a plain word of the material's name says so, metal where it is mostly metal, and stone for all
  the rest, so a guess is only made where the file says something
  (`a_model_sounds_of_what_its_materials_are_and_of_stone_where_they_say_nothing`). A wall of brick with a pane in it
  is stone and glass where each is, and each stuff of one model is crossed once however many of its faces are met, up to
  `MOST_FACES_MET` (`each_stuff_of_one_model_on_the_way_is_crossed_once_and_told_by_the_triangle_met`).
- **What a clip moves of a model stops a sound where it is now**, as the leaf of a large gate: its triangles are kept apart by the joint they
  swing with (`Rig::what_each_swings_with`, a `Leaf` each), and each frame a leaf goes where the `Posture` has its joint
  (`what_a_clip_moves_of_a_model_is_heard_where_its_joint_has_it_and_the_rest_where_it_stands`). So a sound comes in as the gate opens, alike
  at any frame rate (`a_gate_a_clip_opens_stops_a_sound_while_it_is_shut_and_lets_it_in_alike_at_any_frame_rate`), and
  nothing clicks, as what a wall lets by glides and the mixer fades (`nothing_clicks_as_a_gate_opens`). Only the model's own clips say what
  swings: what a clip of another model alone would move is heard where the model's own leave it. Of more than
  `Barrier::MOST_LEAVES` the widest are kept
  (`of_more_leaves_than_are_kept_the_widest_are`). What hangs from a moving model that is no wall itself is worn by a figure and is none
  either (`what_hangs_from_a_figure_that_moves_is_no_wall_and_what_hangs_from_a_gate_is_one`). A gate whose leaves are skinned is taken
  for a figure and stops nothing; it is given a `solid`.
- **A solid has the last word**: a model with one on it, above it or below it is heard by that alone, and so is one that is
  walked, a piece or a cloth (`Barred`, `sound/barred.rs`,
  `a_model_with_a_solid_is_heard_as_its_solid_says_and_one_worn_by_a_walker_is_no_wall`). So a model that should let sound by, or whose
  stuff is guessed wrong, is given a `solid`, and its `sounds_like` is what is heard
  (`a_model_lets_by_as_much_as_what_it_is_made_of_and_a_solid_has_the_last_word`). A model within half a metre of a solid on the same way is that same wall and
  counts once (`a_wall_drawn_by_one_entity_and_solid_by_another_is_one_wall`). What is narrower than `NARROWEST_HEARD` is no wall, and a
  sound passes over the model it hangs from while that is a thing and no room, under three metres
  (`a_sound_in_the_model_that_makes_it_is_not_muffled_by_it`).
- **What lies between keeps some of a sound** (`acoustics/openings.rs`), passing over what makes it and
  stopping short of the listener's own body (`SHORT_OF_THE_EARS`). Each thing crossed, up to four, keeps
  what its `sounds_like` lets through, so a curtain and a wall are not the same
  (`a_curtain_lets_more_through_than_a_wall_and_two_walls_less_than_one`). Where the way is not open, the edge of what stops it is
  sought in eight ways up to ten metres off, going on past what stands beside it, and the sound is heard from that edge,
  later and duller by Maekawa's loss over how much farther it is, at most 24 dB
  (`a_sound_round_a_corner_is_heard_from_its_edge_farther_away_and_duller`). The edge is sought in the plane of the face met, so
  the way to it is traced a millimetre past that plane, or both halves of the way would miss a wall that is a single sheet of
  triangles (`a_wall_of_a_single_sheet_stops_a_sound_as_a_thick_one_does`).
- **An opening lets in as much as it is wide** beside the waves that go through it: half the width of the first Fresnel zone
  to either side lets a band by whole, half as much lets half by, so a gap keeps its highs and
  loses its lows (`a_narrow_opening_lets_less_in_than_a_wide_one_and_least_of_its_lows`). The same measure is taken where the way
  is open and where it goes round an edge, and both say the same where one becomes the other. So a sound comes in little by little
  as a door is opened and never at once as the leaf leaves the line
  (`a_sound_is_let_in_little_by_little_as_a_door_is_opened`,
  `a_door_that_is_opened_lets_a_sound_in_alike_at_any_frame_rate`). What runs alongside the way, a floor or the walls of a corridor,
  narrows nothing. All of it glides over 0.15 s. Sounds are traced on rayon's threads.
- **An echo comes from where the sound is** (`acoustics/echoes.rs`): the walls to the six sides of the sound and to the six
  sides of the listener each mirror the sound behind them, and the image is heard if the way to it meets that wall and the wall is seen
  from the sound (`an_echo_comes_from_the_wall_beside_a_sound_that_the_listener_does_not_stand_by`). So two sounds in one place are echoed
  apart. An echo keeps what the wall reflects, less what it scatters. One that is under 0.7 m
  longer than the straight way colours a sound and is not heard apart from it, and is left out until 1.7 m
  (`an_echo_too_close_behind_the_sound_to_be_told_apart_is_left_out`), or every floor would comb what stands on it.
  Only the `MOST_ECHOING` loudest are echoed, within 300 m, so the echoes of many cost no more than those of sixteen
  (`only_the_loudest_of_many_sounds_are_echoed`). An echo that goes to another wall fades out before the next is heard.
- **The room is traced from the ears once a frame**: 64 rays over a sphere turned each frame, three bounces each, give
  the mean free path and what is absorbed in each band, a ray that leaves counting as absorbed whole. Eyring's
  formula gives how long each band rings, within a fifth of it for a closed box
  (`a_closed_room_rings_as_long_as_eyring_says_and_by_what_its_walls_absorb`), and the critical distance how much a
  sound sends to the room, times what reaches the room of it. It glides over half a second and reaches the mixer
  through `Desk::rings_for`, sent only as it changes.
- **What all of it costs a frame** (`what_many_sounds_in_a_town_cost_a_frame`, 144 houses of five walls): of one core,
  0.06 ms with one sound, 0.4 to 0.5 with 16, 1.5 with 64 and 2.5 with 300 where the walls are solids, and about 0.08, 0.7, 2.4 and 4.5
  where they are models without one; with threads to spare, 0.5 to 0.7 ms with 64. It stops growing at `MOST_VOICES`: what is not among so many loudest
  before any wall is looked at again every fourth frame, which the glide hides
  (`a_sound_among_too_many_to_be_heard_at_once_still_learns_of_a_wall_put_before_it`).
- **The room rings in the mixer** (`reverb.rs`): sixteen lines of prime lengths mixed by a Householder matrix, each
  keeping its three bands by how long they ring, after a pre-delay. Each voice sends to it as much as `sent` says, faded with the
  rest and turned down with the volume it is under, so a voice that ends rings on and one sent nothing does not
  (`a_sound_sent_to_a_room_rings_on_after_it_ends_and_one_sent_nowhere_does_not`). It rings for as long as it is told in
  each band (`a_room_rings_for_as_long_as_it_is_told_in_each_band`) and gives back about what it is sent however long
  that is. Silent, it does nothing.
- **A film on a sheet is heard as a sound that stands there** (`OnASheet`, `video.md`): `Sounds::hear` is told of every one and gives back
  what reaches the ears of each, through the same walls, room and echoes and ranked among the same loudest, with no pitch bent as one nears it
  (`a_film_on_a_sheet_meets_walls_is_echoed_and_rings_in_a_room_as_a_sound_there_does`,
  `a_wall_that_comes_before_a_film_shuts_it_out_alike_at_any_frame_rate`). `Films` keeps its voice and its clock.
- **What a scene names is read before it opens**; what a script names later is read on a thread of
  its own and is heard when it is there. One that is missing or makes no sense is said once and is
  over at once.
- **The mixer tells where each voice is** (`Desk::heard_at`): once a block, in seconds of its source, through atomics a
  slot each (`Whereabouts`), which is what a video's picture follows (`video.md`,
  `where_a_voice_is_heard_is_told_as_it_is_mixed_and_not_once_it_is_gone`).
- **Music in layers is not a voice**: a piece of them is mixed after the voices and beside them (`music.md`). A `sound` that is
  `everywhere` serves for music of one file that nothing follows.
- **A sound is of a `group`** (`GROUPS`: effects, music, voices, ambience, cutscenes), and a person sets how loud
  each is and all of them together (`Volumes`, a resource of the world). What is heard goes by the
  square of it, so half way along a slider sounds about half as loud, and it counts before the loudest
  are chosen, so what is turned off takes no voice.
- **What a person prefers is `preferences.toml` among their settings** (`Preferences`), text with a
  header and steps, written a second after the last change by a session alone: a capture or a test
  writes none. One that makes no sense is said in the log and left as it is. `volume` and `set_volume` are the
  verbs for a game's own menu; the editor has them under *Sound* and under the game's Audio settings.
  Play mode volume is a separate gain at the mixer, remembered in the editor alone.
- **What sound is heard through is the sink's to say and a person's to overrule** (`HEARD_THROUGH`, beside the volumes on the
  Audio page): Automatic, Headphones or Speakers. The stage tells the `Desk` each frame and the mixer changes as it plays
  (`what_a_person_hears_through_is_told_to_the_mixer_and_remembered`).
- **A sound says its subtitles** (`video.md`): WebVTT beside its file, timed by where its own count stands, shown while it
  is near enough to be heard well, whatever the volumes say.
- **`SentTo` beside a sound sends it to a moment of its file**, whether it already plays or is about to, and is gone once
  heard (`a_sound_sent_to_a_moment_goes_on_from_there_and_is_over_the_sooner`); a cutscene taken up halfway uses it.
- **An edited world is silent but for what the timeline cues** (`hears_what_is_cued`, `cutscenes.md`): the same voices, walls and room as
  a game's, told where each sound has to be instead of counting on, and begun anew where it has strayed from there.
- **A voice moves the lips of who says it** (`lips.md`): the group `voices`, or `said_by`, says that it is one.
- **`play(file, at, decibels)`** is the verb for a sound that happens once: it makes an entity
  that goes when it has been heard (`GoesWhenHeard`).
- **The game and editor windows ask for sound** (`Session::with_sound`). A session, a capture or a
  test makes none by itself, and a sink that does not open is a warning and a silent game.

## Ears under water

Four cases, by which side of a face of water the ears and a sound are on: both in the air, which is every sample as it was; both in the
water; and either way across the face
(`each_of_the_four_ways_over_the_face_of_water_keeps_what_it_should_of_each_band`,
`each_of_the_four_ways_over_the_face_of_a_sea_is_told_by_where_the_sound_and_the_ears_are`).

- **The ears are under where the eye is.** `Depths` (`depths.rs`) is the one answer to what water is over a place, and both the murk an eye is in and the ears
  ask it, so what is seen and what is heard never part: a sheet, a sea by the height of its wave there, a river as deep as it goes, what a `basin` holds, and
  no room that `keeps_out` the rest (`ears_are_under_every_water_an_eye_is_under_and_nowhere_else`,
  `waves_pass_over_the_ears_as_high_as_what_floats_in_them_feels_them`). A `fluid` without a sheet covers no eye and so no ears, and a flat scene, whose eye
  stands far before the picture, is heard from the air.
- **They go under and come up over 0.12 s** (`EARS_ARE_FLOODED_OVER`), not at once: a wave that washes over them is heard to wash over them, without a click
  and alike at any frame rate (`a_wave_that_washes_over_the_ears_is_heard_to_wash_over_them`,
  `ears_go_under_and_come_up_without_a_click_and_alike_at_any_frame_rate`). A scene begins with them where they are.
- **What wet ears hear is a diver's account and not a microphone's.** Water carries highs far better than air, and nothing is taken from them with distance
  (`water_takes_nothing_of_the_highs_with_distance_and_air_does`), but an ear whose drum is wet hears them badly: the threshold measured under water rises by about 6 dB an
  octave above that in air (Brandt and Hollien, 1967). So all that reaches ears under water is dulled by two poles at `HIGHEST_HEARD_BY_WET_EARS`, 900 Hz: about 1, 7 and 26 dB
  less at 250 Hz, 1 and 4 kHz.
- **The face takes 29.5 dB** (`LOST_ACROSS_THE_FACE`), the share of a sound's strength that goes from one to the other by how much heavier water is and how much faster sound goes in it,
  either way alike. What is lost is heard: a voice from the bank is a murmur and a loud one can still be told.
- **What stands at the face is on both sides** (`Sided`, `sound/sides.rs`): within half a metre, or half its `across` where that is more, it comes through more the nearer it is
  (`a_sound_at_the_face_is_heard_on_both_sides_and_comes_through_as_it_nears_it`). Physics agrees, as a source nearer to the face than its waves are long is not kept in by it, and a sound that
  bobs in the waves would else be cut to pieces by them.
- **A sound that is carried is where what carries it is**: one whose place is under water is heard in the air while the top of who bears it, or of the body it hangs from, still
  is, so who wades and speaks is not drowned at the chest (`who_wades_and_speaks_is_heard_in_the_air_until_all_of_them_is_under`). An `engine` shakes the whole hull and is heard
  above and below (`the_engine_of_a_hull_that_floats_is_heard_above_and_below_and_another_sound_on_it_above`).
- **In water sound goes at 1480 m/s** (`SOUND_GOES_IN_WATER`) for the share of the way that is in it: pitch bends less by as much as one nears it, an echo comes the sooner
  (`what_nears_and_what_a_wall_gives_back_go_by_how_fast_sound_goes_in_water`), and what the walls tell apart is told apart by waves 4.3 times as long
  (`an_edge_shades_less_of_a_sound_in_water_whose_waves_are_longer`).
- **Hardly anything says where a sound under water is.** The head is no obstacle to it, so of the two ears one hears it a quarter as much later as in air and as loud
  (`ears_under_water_are_a_quarter_as_far_apart_in_time_and_have_no_head_between_them`), and before speakers a quarter of its side is left
  (`a_side_is_hardly_told_under_water_by_speakers_and_by_headphones`).
- **The room is a room under water too**: traced from where the ears are, ringing by how fast sound goes there and with walls that take at least half
  (`a_room_under_water_rings_a_fraction_as_long_and_its_walls_give_an_echo_later_told_apart`), so a flooded cellar does not ring as the hall it was.
- **Where physics is not followed, and why.** The way over the face is a straight one: bent as it truly is, a sound in the air would be heard from right overhead wherever it is and be silent a few
  metres to the side, and a diver could tell nothing by it. A wall stops a sound in water as it does in air: strictly most would let it by, and a wreck would have no inside. The face
  itself gives no echo.
- **What is `everywhere` has no side** and is left as it was: music, a film over the whole screen, a narrator, a button
  (`what_is_heard_everywhere_is_as_before_unless_it_says_which_side_it_is_on`). `everywhere_in` gives it one: `air`, as wind and birds, is lost over the face as anything in the air, and `water`, as the
  hum of the deep, is heard only by ears that are under. No sound changes that does not ask, as nobody can tell a wind from a score by its file.
- **Rain is dulled and as loud from below**, since it is the face it strikes, and thunder is of the air (`rain_is_dull_from_below_and_thunder_a_murmur`).
- **A person's volumes, `gives_way`, `treats`, subtitles and lips take no notice of water**, and minds hear as if there were none.
- **What it costs** (`what_ears_under_water_and_treated_groups_cost`, `what_waves_among_many_sounds_cost_a_frame`): in a release build, beside other work and at best of many turns, 64 voices with the echoes of 16 cost 9.8% of a core before speakers and 13% through headphones,
  under water as in the air. With 300 sounds strewn among the waves of a sea the side of each is worked out in
  about 2 µs of a build for development, only for those the waves can reach, and with no water in the scene nothing is asked and
  nothing is changed (`water_that_neither_is_in_leaves_every_sample_as_it_was`).

## One of several files

- **Which is taken is worked out, never drawn** (`sound/turns.rs`, `which_of`): from whose sound it is, its id, and from its `turn`, how many times it
  has been over. Each round of as many turns as there are files goes through all of them in an order of its own, and no round begins with what
  the one before ended with, so none comes twice running and each comes as often as the rest
  (`none_is_taken_twice_running_and_each_comes_up_once_a_round`). With two files that is one and the other in turn. No clock and no dice of scripts
  come into it, so a sound changes nothing a script draws. Two entities with the same files go through them in orders of their own.
- **`pitch_strays` and `volume_strays` are how far it strays either way each time**, worked out the same way, and nothing unless said. Pitch strays by a ratio, so
  as far up as down to the ear.
- **`turn` is a field of the part**, so a save, a tape, a prefab and who joined have it as they have the rest. It is counted as a sound is over and
  not as it begins: by itself, stopped by anyone or come round. So a save made in the middle of one goes on with the same file, and who joins in the middle
  of one hears that one. A sound of one file that strays by nothing never writes it, and is the same to the sample and to the byte of its
  save as before there were turns (`a_sound_of_one_file_that_strays_by_nothing_never_counts_its_turns`).
- **A `turn` set to another begins the sound anew with that one**
  (`a_sound_cut_off_has_had_its_turn_and_one_set_to_another_turn_begins_anew_with_that_one`), as a script may.
- **Coming round is a beginning**: of several files with `loops` another follows, and strays anew, from the moment the one before it was over, by the world's
  clock and alike at any frame rate, while the voice before rings out by itself
  (`several_files_that_go_round_follow_one_another_without_a_gap_and_alike_at_any_frame_rate`). The next is begun by a frame, so two of
  them do not close on one another to the sample. One file that loops does, in the mixer, and strays once for as long as it goes on.
- **A file that is missing among several is said once and never taken**, and the rest play. The sound waits until each is read or known not to
  be there, since what is taken depends on which there are (`a_sound_waits_until_all_of_its_files_are_known_before_one_is_taken`). With none there it is over
  (`a_file_that_is_missing_among_several_is_never_taken_and_with_none_there_the_sound_is_over`).
- **`play` with several files counts by their text** (`Played`), kept in a save, since what it makes has no id: a step at each mark of a clip goes through them
  whoever takes it (`a_script_that_plays_several_files_hears_another_each_time_and_a_save_goes_on_from_there`). It counts where the script runs, so two who play together
  may hear two of the files for one step; what all are to hear alike is a `sound` of its own.
- **What goes by a file goes by the one taken**: its lips, its subtitles and what a screen reader is told of them. A mind hears it as loud as `decibels` says,
  however far it strays, so what guards do does not hang on it.
- **Thunder takes another for each flash**, as each is a beginning.
- **A served game counts its turns with nothing to hear them** (`Sounds::counts`, by `Unheard`), so who joined hears the host's files
  (`who_joined_hears_the_same_file_each_time_as_the_host_and_as_a_host_that_nobody_hears`,
  `a_world_that_nobody_hears_counts_the_same_turns_as_one_that_is_heard`). A sound ends there too for that, and one whose file it was not given goes on.

## In the language that is spoken

- **The file of a language lies beside a voice as its subtitles do** (`voices.rs`): `line.de.ogg` beside `line.ogg`, in a code of the Settings and in whichever form a sound has
  (`voices_are_found_beside_the_file_a_scene_names_in_whichever_form_they_are`); the same form is taken before another. A scene, a prefab, a script and a plugin go on naming one file, and the
  file named is the voice as it was made. Everything about a sound is held by that name (`Sounds`), and `Spoken` says which language it is heard in and how long each lasts.
- **Any `sound` may have them, by its files alone.** No group and no part says so, since what a game names a group is its own. A sound with none pays for one look at the names of its
  folder, which is kept, and is the same to the sample (`a_game_with_no_voices_of_a_language_is_heard_to_the_sample_as_it_is_whatever_is_asked_for`).
- **Which is heard** (`HeardIn`): the language asked for, else the one the game is made in where it lies beside too, else the file named
  (`a_voice_is_the_one_asked_for_then_the_one_the_game_is_made_in_then_the_one_named`). The first time one asked for is not there is said in the log, once for each line and language. The file
  named has to be there as well (`a_voice_that_is_beside_nothing_is_no_voice_of_what_is_missing`), as whoever has no voice of a language hears it.
- **The language asked for is the person's**: *Voice language* in the Settings (`VOICE_LANGUAGE`), *Like the words* unless they say, offered only in a game that has voices in several and only in those it has
  (`the_voices_have_a_language_of_their_own_only_in_a_game_that_has_them_in_several`). `VoicesOfTheGame` looks for them on a thread as a project opens, so nothing waits for it, and what is beside a sound
  that is read counts too where there is no project. Scripts ask and set it (`voices_in`, `voice_languages`, `set_voices_in`, `script.md`); it is on the tape
  (`a_script_is_told_what_the_voices_are_in_and_a_tape_tells_it_the_same`). While a scene is edited, in a capture and in a served game nobody chose, so it is that of the words shown unless `VoicedIn` says one:
  `--voices` of `laurus` and the editor, and *Voices* under Display.
- **Of several files each is heard in the language**, and which of them is taken goes by the files named, so the turn is the same in every language
  (`whose_turn_it_is_of_several_files_is_the_same_in_every_language`).
- **A sound is over when it is over for all who hear it.** `plays` ends, and with it what a script waits for and the turn, with the longest of the languages it is heard in at this screen and at those
  who play together (`a_voice_lasts_as_long_as_for_whoever_hears_it_longest`, `net.md`). Alone that is the language heard
  (`a_voice_is_heard_in_the_language_asked_for_and_lasts_as_long_as_it_does_there`). So a script that waits for `ends` waits the right time in each, and nothing says how long a line should be.
- **What is stopped as the file named would have been over rings on to its own end** in a language that is longer (`those_that_ring_on`): a cue laid along the line as it was made does not cut off the German one
  (`a_voice_that_is_stopped_where_the_one_named_is_over_rings_on_to_its_own_end`), and all it leaves in the world is as it was (`cutscenes.md`). Stopped before that it is cut, as anything stopped is
  (`a_voice_that_is_stopped_before_the_one_named_is_over_is_cut_as_it_is`). What skips says so by the mark `IsCutShort`
  (`a_voice_that_rings_on_is_cut_by_what_skips_it_and_begins_anew_when_it_is_played_again`).
- **A language changed in the middle of a voice goes on at the same share of it** (`a_language_changed_in_the_middle_goes_on_at_the_same_share_of_the_voice`), as the same second would be another word. A file
  is read off the frame and the one before is heard until it has come. A voice that stays in its language is not touched
  (`a_language_that_is_there_for_none_of_the_voices_changes_nothing_that_is_heard`).
- **A save holds no language**: it has the file named, its turn and whether it plays, so one made in German is loaded in English and comes to the same end
  (`a_save_made_in_the_middle_of_a_line_comes_back_to_the_same_end_in_another_language`).
- **A voice written beside a line as the game goes is heard from then on** (`a_voice_written_beside_the_one_that_is_played_is_heard_from_then_on`): the folders looked in are watched.
- Lips (`lips.md`), subtitles (`video.md`), films, music (`music.md`) and an export (`scene.md`) each say what they do with it. `scenes/speaks.toml` speaks two languages by voices made in code, `voice.ogg`
  and `voice.de.ogg`.
- **What it costs** (`what_looking_for_the_voices_of_thousands_of_lines_costs`): in a release build, beside other work, about 1 µs a line to see that 5000 lines in 50 folders or in a pack have none, and 2 to 3 µs
  where each is there in three more languages. The whole game is looked through in 4 ms, or 13 ms with them, off the frame. Reading all of them, as short as they are, takes about 50 ms, and 90 ms where
  the lengths of the other three are read too. Only the voice that is heard is held.

## One group makes way for another

- **The part `gives_way`** (`GivesWay`, `sound/ways.rs`) says that a `group` sinks `by` so many decibels while one of the group `to` is well heard, `over` how
  many seconds and how many it takes to come back. It stands on any entity, the whole scene's or one that comes and goes, so a script, a lane of a cutscene, a save and who joined
  have it as any part. With none in the world nothing makes way
  (`nothing_gives_way_unless_a_game_says_so_and_then_only_the_group_it_names`). It is no setting of the project, as a script could not change that.
- **Well heard is as subtitles have it**: no more than 20 dB below what was recorded, where the ears are (`QUIETEST_WELL_HEARD`), and not turned off by the
  person. One that is over, held still or too far off makes nothing sink
  (`a_voice_that_nobody_hears_makes_nothing_give_way`, `a_voice_turned_down_by_the_person_or_held_still_makes_nothing_give_way`). The sound of a
  video counts by the same rule, a piece of music while it sounds and is not on its way out, and both sink as a sound does.
- **Of several ways at once the deepest counts and never their sum**
  (`of_several_ways_at_once_the_deepest_counts_and_never_their_sum`), and one group's way never makes another's deeper: what sinks is judged as
  loud as it was. What a person turned down stays so beneath it, as the two multiply.
- **It is worked out in the mixer** (`giving_way.rs`), not by the frame: the desk tells it the ways as they change, a voice
  says its group with the rest of what is heard of it, and each block judges by the one before. A way goes in a straight line of decibels and within a block in a straight line of samples, so there is no step
  between two of them at any size a backend asks for and it is the same at any frame rate
  (`a_group_gives_way_without_a_step_between_two_samples_and_alike_at_any_frame_rate`). What goes out to the room and to the echoes sinks with it, and what rings already
  rings on. A way of no length takes the 12 ms anything does.
- **A way that nobody takes leaves every sample as it was** (`a_way_that_nothing_is_heard_to_take_leaves_every_sample_as_it_was`).
- **What it costs** (`what_making_way_costs`, release, measured beside other work): about 0.015% of one core with every one of the 64 ways a mixer has room for, and nothing where no
  game says one. Turning 64 voices down as they are read is lost in the noise of what they cost themselves, 7.4 to 8.2% either way. Nothing is allocated,
  locked or waited for.

## A group that is treated

- **The part `treats`** (`Treats`, `sound/treatments.rs`) changes what a `group` sounds like, or `all` that is heard, for as long as it is there: the pitches it keeps, `keeps_from` to `keeps_to`, how
  hard it is `driven` in decibels, how much `louder` it comes out, its `share` beside what is untreated, and a tone that `rings` over it at `rings_at`. It stands on any entity as `gives_way` does, so a
  script, a lane, a save and who joined have it as any part
  (`a_script_brings_a_treatment_on_and_takes_it_off`, `a_lane_of_a_cutscene_leads_a_treatment_alike_at_any_frame_rate`,
  `a_treatment_saved_midway_is_heard_from_the_first_moment_of_the_save`, `who_joined_hears_a_group_treated_as_the_host_does_and_as_it_changes`).
- **The engine names no telephone.** What makes one is a few numbers a game sets, which `scenes/dive.toml` shows for a telephone, a bad radio, a door and ears that ring. A list of names would be asked for
  the one that is missing, and a game's own radio is part of its feel.
- **It is eased, `over` so many seconds** for all of the way and a share of them for less (`it_comes_over_the_time_said_and_goes_over_it_and_takes_a_share_of_it_for_less`), pitches by the octave and
  loudness by the decibel, so half way is heard half way. No change is quicker than the 12 ms anything takes, whatever is asked
  (`nothing_clicks_as_a_treatment_comes_at_once_turns_into_another_and_goes`). What a scene begins with, and a save comes back to, is there from the first sample.
- **Of several on one group the one with the greatest `share` counts**, and of equals the first by id
  (`of_several_on_one_group_the_one_there_is_most_of_counts_and_then_the_first`), and what changes from one to the other goes there from where it is. Two on one group are never chained: which came first
  would be heard and could not be told. A group's own and that of `all` are both heard, the group's first.
- **It is worked out in the mixer, by the block** (`treating.rs`). A group is treated voice by voice where each comes from, before it is panned, echoed and sent to the room, so a radio in a hall still
  rings in the hall and stands where it stands; music is treated as a piece. `all` is treated at the end, before the limiter, as ears are. Speakers and headphones are treated alike.
- **The band has slopes of 24 dB an octave below and above** (`a_band_is_kept_from_here_to_there_and_what_is_outside_it_falls_away`), and the drive bends between the two halves of the upper one, which takes
  the harshest of what it adds. What is driven is as loud as it was at an ordinary level and what is quiet comes up beside it
  (`what_is_driven_is_rough_and_as_loud_as_before_and_what_is_quiet_comes_up`).
- **A tone that rings is never louder than -30 dB of the most there is** (`LOUDEST_RINGING`), nor are all of them together, whatever a scene or a script asks, follows the person's volumes and rests while the
  world is paused (`a_ringing_is_as_loud_as_it_says_follows_the_person_and_is_still_while_the_world_is`).
- **A treatment of nothing leaves every sample as it was** (`what_nobody_treats_and_what_is_treated_no_more_is_as_it_was_to_the_sample`,
  `a_treatment_of_nothing_leaves_every_sample_as_it_was`), and a scene that is left goes silent still treated, or a voice would be let out of its telephone as it goes
  (`a_scene_that_is_left_goes_silent_at_once_and_what_was_treated_is_not_let_out_as_it_goes`).
- **What it costs** (`what_ears_under_water_and_treated_groups_cost`): in the same measure 0.15% of a core a voice that is treated, so 19.4% of one instead of 9.8% where every
  group is and all 64 voices sound, `all` two or three tenths of a percent, no more on its way from one setting to another, and nothing that can be told from noise where no game treats any. Nothing is allocated, locked or waited for.

## PipeWire

- **A native client**, not PulseAudio or ALSA compatibility, on the C library
  (`dependencies.md` says why). `Sink` owns a thread with PipeWire's loop on it; nothing of the
  library leaves the crate.
- **Where the game is heard is where its stream is linked to** (`Ways`), read from the links the registry tells of, and not
  what `default.audio.sink` says: PipeWire's server (1.6.12) tells a change of its metadata to nobody but whoever is asking for
  all of it at that moment, so a program that starts, or a panel that opens, as a person changes their output keeps the change
  from everyone else. A listener of PipeWire's own was told of 70 changes out of 80 with two programs asking, and what
  believed it stayed mixed for the sink before until the next change. A link is told of to all. It also tells of a
  game that was moved to a sink by itself while the default stayed
  (`a_game_moved_by_itself_is_mixed_for_the_sink_it_was_moved_to`). The default counts only until the first link is seen, and
  while the stream has no link the sink it was last linked to still counts, or a stream made again would be made
  again without end.
- **A sink that has no device and says nothing of itself is known by where it goes on to**: an equaliser is a sink made by a
  program and linked on to the headphones, so the links are followed as far as a sink that can say
  (`a_sink_that_goes_on_to_headphones_is_heard_as_they_are`).
- **The stream is made in the shape of the sink it is linked to**, by its `audio.position`, and made again when it is led to one
  with other speakers, so six speakers get six channels mixed for where they stand
  and not a stereo picture spread by the server
  (`a_tone_is_heard_from_its_side_and_from_the_speakers_one_changes_to`). The server remembers by itself where a person moved a
  game, so the stream made again comes back to the same sink.
- **Headphones are known by what the server says of them** (`worn.rs`), and any one word is enough: the form factor or the icon
  of the sink or of its device, or the `port.type` of the route the device takes, which is the only one that changes
  as headphones are put into a socket. A route never says that a headset is none, since many name their
  port a speaker. A sink is matched to its route by `device.id` and `card.profile.device`.
- **A sink that says it is worn is heard through a `Head` only if it has two channels**: a headset with six spreads them
  itself. A sink made by a program says nothing, and takes the person's word.
- **What is worn is told to the callback by an atomic**, not through the lock on the mixer, which the callback
  would fail to get and fall silent for. The stream is made again only where the speakers differ
  (`headphones_bring_both_ears_what_is_at_the_side_while_it_goes_on_playing`).
- **An `info` event carries only what changed**: one whose change mask lacks the properties comes
  with none, which is not the same as a sink with no position.
- **A server that goes away is waited for** and the stream made again; the game goes on.

### Testing sound

**No test plays on the speakers of whoever runs it.** `crates/laurus-pipewire/tests/served.rs`
hosts a PipeWire and a WirePlumber of its own (`Server`), with its devices turned off, no session
bus, and sinks that only pretend (`SINKS`), some to be headphones, and records from their monitors. Its socket is named in the runtime
folder, since a path of more than 108 bytes is no socket, and goes with it
(`a_hosted_server_leaves_nothing_in_the_runtime_folder`), as server, session manager and recorder
go with a test that is killed (`a_hosted_server_is_gone_with_a_test_that_is_killed`; `platform.md`,
*Testing a window*). The tests fail where none can be
hosted; `LAURUS_HOSTED_SOUND=skip` passes over them. Everything above the sink is tested by filling
from the `Mixer` by hand. No device with routes can be hosted, so `Route` is read from pods written as the server writes them.
