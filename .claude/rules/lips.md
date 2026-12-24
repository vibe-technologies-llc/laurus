---
paths:
  - "crates/laurus-audio/src/mouth.rs"
  - "crates/laurus-audio/src/mouth/**"
  - "crates/laurus-runtime/src/lips.rs"
  - "crates/laurus-runtime/src/lips/**"
  - "crates/laurus-runtime/src/sound.rs"
  - "crates/laurus-runtime/src/motion/shaped.rs"
  - "scenes/speaks.toml"
---

# Lips that go with a voice

A face that speaks moves its mouth by the sound of its voice, in any language and with nothing said, in play and in a cutscene
alike. Three steps that know nothing of one another: `Mouthing` (`laurus-audio`) tells what shape a mouth has at a moment of a
sound, `Faces` (`lips.rs`) whose mouth it is, and `Speaks` (`lips/families.rs`) what that is in the shapes or the jaw of that model.

## What a mouth does, told from a sound

- **It is signal processing and no learnt weights**: a hundred moments a second, a window of 25 ms, twenty bands of the mel scale and
  what they are spread like (`Spread`), held against the sounds of speech and shared out among those it is nearest to. What it is held
  against is made in code (`speech_sounds.rs`): ten vowels by the resonances Peterson and Barney published for men, women and children,
  two nasals and four hisses. So nothing is recorded, licensed or sent anywhere, and no text is needed.
- **A `Mouth` is seven shapes and whether anyone speaks**: lips closed, open, drawn wide, made round, on the teeth, the tongue at the
  teeth and teeth that hiss, each from 0 to 1. A shape was taken over a phoneme because it is what every language shares and what
  the sound tells; words and phonemes would need a model of each language.
- **How far it opens goes by how loud the word is beside the voice around it**, a second and a half to either side, so a line recorded
  softly still opens and a soft word in it opens less (`a_softer_word_opens_the_mouth_less_and_so_does_a_whole_line_that_is_whispered`).
  A vowel that is softer by itself, as ee is beside ah, is not taken for a soft word.
- **A room's noise is no voice** (`silence_and_the_noise_of_a_room_leave_the_mouth_at_rest`), and a stop of the lips between two vowels
  closes the mouth without ending the word (`a_stop_between_two_vowels_closes_the_mouth_and_goes_on_speaking`).
- **Shapes glide and lead the sound by a fiftieth of a second**, as lips do, so nothing flickers
  (`a_mouth_goes_from_shape_to_shape_without_a_jump_and_holds_still_through_a_vowel`).
- **What it cannot tell**: m from n for certain, as both hum through the nose; the front round vowels of French, German and Turkish,
  told as a wide mouth or a round one; and a dull recording has its ah told as oh. Music under a voice in one file moves the mouth
  as if it were sung.
- **It is worked out as it is heard and kept nowhere.** A minute of a voice at 48 kHz takes about 22 ms of one core
  (`what_a_minute_of_a_voice_costs`) and 48 KB, less than it would to have it cooked, stored and migrated. It is worked out in stretches of
  20 s on rayon's threads, each asked for five seconds before it is come to and read again from the file where the sound is a `Reel`, so an
  hour of talk costs what is listened to
  (`a_stretch_is_asked_for_once_as_it_is_come_to_and_the_next_a_while_before`,
  `a_long_talk_read_as_it_is_heard_moves_the_mouth_as_one_read_whole_does`,
  `no_seam_shows_between_the_stretches_a_voice_is_worked_out_in`). A capture waits for it.

## Whose mouth it is

- **A `sound` of the group `voices` is said by the figure it is on or hangs from**: the first entity above it, itself among them, that has a
  mouth or has one below it. All of them speak where that entity has a mouth itself or is a walker, as the skin, the teeth and the beard of
  one figure are often models of their own. Where it has several below it and is neither, none does, since a folder of people is not a
  person (`a_voice_moves_the_nearest_face_above_it_and_none_where_it_could_be_either_of_two`,
  `every_part_of_one_walker_that_has_a_mouth_speaks`, `what_a_face_that_speaks_wears_speaks_with_it`). One a script plays is said by who
  played it (`a_line_a_script_plays_is_said_by_who_played_it`).
- **`said_by` on a `sound` names who says it** from wherever it is heard, in any group
  (`a_sound_that_says_whose_it_is_moves_their_lips_from_anywhere_and_others_none`): a voice heard `everywhere`, on a radio, or in a
  cutscene's folder of lines.
- **A mouth follows what is heard and not the frame** (`Playing::follows_what_is_heard`): the place `Desk::heard_at` tells where the sound has a
  voice, and its own count where nobody could hear it. A frame reads it where the sound will be when it is shown, by how fast it goes, so it
  is alike at any frame rate, pace and pitch (`a_mouth_is_shaped_the_same_at_any_frame_rate`,
  `a_paused_world_holds_the_mouth_and_one_at_half_its_pace_moves_it_half_as_fast`, `a_mouth_follows_a_voice_heard_quicker`).
- **Lips say the file that is heard**, so they go by the voice of the language it is heard in and go over to another with it
  (`lips_say_what_is_heard_and_go_over_to_another_language_in_the_middle_of_a_line`).
- **Nothing of it is saved**: it is worked out from where the sound is, which a cutscene taken up halfway says
  (`a_line_of_a_cutscene_is_spoken_kept_halfway_and_skipped_with_the_mouth_shut`). A voice cut short lets the mouth go over
  `SECONDS_A_MOUTH_IS_LET_GO_OVER` (`a_mouth_is_let_go_smoothly_when_its_voice_is_cut_short`).
- **In the Timeline pane a face has the mouth of the moment stood at**, silent or not
  (`a_face_has_the_mouth_of_the_moment_a_timeline_stands_at_and_lets_go_of_it_past_the_line`).
- **A sound none can speak is never worked out** (`a_voice_none_can_speak_costs_no_working_out`). Ten faces with the shapes of a tracked one
  speaking at once cost a frame about 0.03 ms of one core more than the same ten sounds heard with their mouths shut
  (`what_ten_faces_speaking_cost_a_frame`).

## What moves

- **The shapes of a face are known by names in common use**, whatever stands before the last dot or colon, in any case and with any
  dashes: the visemes of Oculus and Ready Player Me, the five of VRM, those of VRoid, the fifty-two of a tracked face (`jawOpen` and the
  mouth's), the five vowels by their letter, the letters of Rhubarb, and a lone open mouth. The first whose names are all there is taken,
  so two are never laid over one another (`a_face_of_every_family_of_names_takes_the_shape_that_is_said`,
  `a_face_with_the_shapes_of_a_tracked_one_puts_a_mouth_together_of_several`). Smiles and brows are left to the clips.
- **A model with no such shape and a joint named as a jaw opens that** (`Rig::opens`), about the width of the head as it stands, by
  up to `opens` degrees (`a_jaw_alone_opens_with_what_is_said_and_shuts`,
  `a_jaw_falls_open_as_the_head_that_holds_it_stands`).
- **What no name says, a `lips` part beside the model does**: a shape or several for each of the seven, each with how much of it
  after a colon, a jaw's joint, how far it opens, and `share`, how much of the way the voice moves the mouth
  (`a_face_says_by_a_part_which_shapes_are_its_own`). What is said takes the place of what was guessed, shape by shape.
- **A voice is laid over the clips and under what is set by hand**: as much as anyone speaks the mouth's shapes go from what the clips say
  to what the voice does, all else of the face stays the clips', and a `morph` on a child, which a lane and a script move, is over
  both (`a_voice_speaks_over_a_clip_and_a_shape_set_by_hand_is_over_both`).

`scenes/speaks.toml` is a plain face that says a line made in code, over and over, in two languages (`sound.md`). Every test and the sample speak by a voice made of
resonances, since no recording is kept in the tree.
