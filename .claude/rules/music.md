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

One piece plays at a time, in layers that go in step, and goes over into another on a beat of its own. The world says which and how loud
(`Playing`, in `laurus-runtime`), and the mixer (`sound.md`) alone decides on which sample, so nothing of it waits for a frame.

## In a scene

- **`music` is a part and each `layer` an entity that hangs from it**, as an `intent` hangs from a `mind`: the piece says `plays`, `loops`,
  its `tempo` and how many `beats` a bar has, how it `comes` in and `over` how long, and its `stinger`; a layer names one `file`. So the
  inspector, prefabs, scripts, saves and lanes of a cutscene reach both as any other part, and a layer is hung or taken away while the piece
  goes on (`a_layer_hung_while_the_piece_plays_is_heard_with_the_rest_and_the_piece_goes_on`).
- **How much of a layer is heard is its `share`, times what a `follows` beside it shows, and nothing while the `mind` it names is in another
  `state`.** A `follows` is the one a bar has (`interface.md`, *What a part follows*): a variable of the script on the music or above it, by
  its `least` and `most` (`a_layer_comes_in_by_what_a_script_keeps_as_a_bar_is_filled_by_it`,
  `a_layer_is_heard_while_a_mind_is_in_the_state_it_names`). There is no store of values for music alone. It goes to what it is to be over
  the layer's `over` seconds, in a straight line from where it stands
  (`a_layer_comes_and_goes_over_the_time_said_and_never_clicks`).
- **Music is of the group `music`** (`MUSIC`) and is heard everywhere: no wall, no room, no ears, and it is no voice among `MOST_VOICES`.
- **Music makes way for voices where a game says so** (`gives_way`, `sound.md`): a part on any entity sinks one group of sounds while another is well heard. A piece
  counts as heard while it sounds and is not on its way out, so what plays can make others sink too.
- **What is sung may have a language**, as any voice (`sound.md`, *In the language that is spoken*): `sung.de.ogg` beside the `sung.ogg` a layer names. It is read in step with the rest, so it has to be as
  long as the file named to within 20 ms, and one that is not is said in the log and left out (`what_is_sung_lasts_as_long_as_the_piece_it_is_a_layer_of_or_is_left_out`). Changed as it plays, it goes on
  from the very sample (`what_is_sung_in_another_language_goes_on_from_the_same_sample_as_the_piece`).
- **An edited world is silent**, and another scene begins with its own music, unless the piece that leads as one goes there `carries`.

## Into the next scene

- **A piece that `carries` plays on into the scene gone to, and into its own started over** (`Carried`). It is there from the start as the entity it was, with its
  layers, each as loud as what it followed or whose mind it heeded had it, since neither is there any more; under the names they had, or others where the scene has those
  for something else (`a_name_the_next_scene_has_for_something_else_stays_its_own`). So scripts, saves and who joined find it as any other
  (`a_save_of_a_scene_keeps_the_music_carried_into_it`), and nothing of it is kept beside the world.
- **Where the next scene has a piece under the same name, that is the one that goes on**, by its own layers and followed as the scene says
  (`the_same_piece_in_the_next_scene_is_the_one_that_goes_on`), as where both place one prefab.
- **What the next scene plays of its own goes over from it** as its `comes` and `over` say, as from any piece that leads
  (`a_piece_of_the_next_scene_takes_over_on_the_bar_of_the_one_carried_into_it`).
- **The mixer plays it all the while a scene opens**, and the piece there is put in its place at the very sample
  (`music_that_carries_plays_on_into_the_next_scene_and_misses_no_sample_however_long_it_opens`). The beats of that while are told to nobody. The session holds which score
  that is and stops it where the opening is given up, and all else that was heard stops as the scene is left.
- **A save says itself what played**, so nothing is carried into one that is loaded
  (`music_that_carries_goes_on_as_another_scene_is_opened_and_started_over_and_not_as_one_is_loaded`).

## In step

- **All layers of a `Score` are read at one place** (`Place`, a whole frame of the files and a part of one in 48 000), added up in whole
  numbers, so they cannot drift apart: two that are each other's opposite cancel after minutes and over the loop, at 44.1 and at 48 kHz, one
  read whole and the other as it is heard
  (`layers_are_in_step_to_the_sample_after_minutes_and_over_the_loop_whichever_way_each_is_read`).
- **A piece is as long as its longest layer**, and a shorter one is silent to the end. A layer at another rate than the first is
  `Error::OutOfStep`, one past `MOST_LAYERS` is `Error::TooManyLayers`; the runtime says it once in the log and plays the others.
- **A layer whose file is late is silent, and never holds the others.** It fades out over 12 ms once less than 20 ms of it is read ahead, what it
  missed is dropped, and it fades in at the place the others have come to once a tenth of a second is there
  (`a_layer_whose_file_is_late_is_silent_without_a_click_and_comes_back_in_step`). One whose file breaks off stays silent.
- **A layer nobody hears goes on being read**, so it comes in at once and in step
  (`a_layer_silent_for_a_minute_comes_in_in_step_with_the_rest`). The sound thread only passes over its samples; the thread that reads it decodes
  as before.
- **Nothing is allocated, freed or waited for on the sound thread**
  (`nothing_is_allocated_or_freed_where_music_is_mixed_whatever_is_asked_of_it`, which ends the process where it is).

## Going over

- **The mixer finds the boundary from its own place in the piece** (`Meter::next`), and the change falls on that sample however long a frame
  took (`a_piece_goes_over_at_the_very_sample_its_tempo_puts_the_bar_at`, and through a real server
  `music_goes_over_on_the_bar_to_the_sample_and_its_layers_keep_step_as_a_server_hears_them`). `comes` is `now`, `beat`, `bar` or `end` (`When`) and
  counts on the piece that goes; the first beat falls where its files begin.
- **The new piece begins where its own `seconds` say**, which is its beginning unless a scene, a save or a script said otherwise, and its bars are
  counted from there (`bars_are_counted_anew_from_each_piece_so_a_third_comes_in_on_the_bar_of_the_second`). To come in at the same bar
  as the one before, a script sets `seconds` first.
- **`over` is a cross-fade of equal power** (`a_cross_fade_is_as_long_as_said_and_as_loud_all_through_for_pieces_that_have_nothing_in_common`).
  At 0 the new one is heard as it was recorded from its first sample, and the old fades out in the 12 ms nothing clicks in.
- **A `stinger` is laid over the change from that very sample**, is not faded with either piece and rings out by itself
  (`a_stinger_is_laid_over_the_change_from_its_very_sample_and_is_not_faded_with_it`).
- **A piece not yet read far enough waits for the next boundary** rather than come in with a hole; only its silent layers are not waited for.
- **`plays` is all that is asked for**, by a script, a lane or a cue of a cutscene (`cutscenes.md`): a piece that is turned on goes over from the one that leads, which has its `plays` turned off as it is left and is
  told by `ends` (`one_piece_goes_over_into_another_on_the_bar_and_what_it_left_is_told_to_be_over`). Of several that play as a scene begins the
  one furthest in leads and then the first by its id. One that waits gives way to a later one
  (`a_script_sends_the_music_over_and_a_piece_that_waited_gives_way`), and one stopped while another waits plays on until that one comes.
- **Files written again, or layers hung anew, take the place of the ones that play** at the same sample
  (`a_piece_that_takes_the_place_of_another_goes_on_from_the_very_sample`).

## Its clock

- **The beat is counted by what the mixer has mixed**, so a slowed world does not slow it, and music plays on while the game is paused unless it `rests`
  (`music_goes_on_at_its_own_pace_while_the_game_is_slowed_and_while_it_is_paused`,
  `music_that_rests_in_a_pause_goes_on_from_where_it_was_once_the_game_does`). A game held still at a mark of a script holds it.
- **`Playing` counts on by the time that passed and is drawn to what `Desk::leads` tells**, over a tenth of a second, since a callback mixes many
  frames at once. Where no sink is open, or one has told nothing for a quarter of a second, it counts alone and goes over on the same bar
  (`a_piece_changes_on_the_same_bar_though_nothing_can_be_heard`).
- **A served game counts its music as one that is heard** (`Unheard`): with no window it asks for the same files and goes by the same `Playing`, only with nothing to mix it, so a
  piece goes over on the bar, comes round and ends as who joined hears it do
  (`a_served_game_goes_over_on_the_bar_and_comes_round_as_one_that_is_heard`,
  `the_music_of_a_game_served_without_a_window_ends_as_long_as_its_files_are`). A server may be given no sounds. While it has no file of a piece that plays, that piece is not over, as it
  is for who can hear that nothing comes, but counted by `music_goes_on_unheard`
  (`a_served_game_without_the_files_of_its_music_goes_on_counting_it`).
- **So is a game nobody hears at all, as one under test**: no length is known there, so a piece goes over at once and never comes round
  (`a_game_nobody_hears_counts_its_music_and_goes_over_at_once`).
- **Where it is, is written into `seconds` each frame.** A script that writes another moves the piece there
  (`a_piece_sent_to_a_moment_goes_on_from_there`).

## The beat a script hears

- **The hook `beats` is called with the music, the bar and the beat, both from 1**, once for each, at most sixteen in one frame, and never while the
  game is paused nor afterwards for the time it was (`every_beat_is_told_once_with_its_bar_and_begins_again_with_the_piece`,
  `no_beat_is_told_while_the_game_is_paused_nor_afterwards_for_the_time_it_was`). `beat_of` gives the bar, the beat and how far into it the music is, from 0 to 1.
- **How late it is told**: in the first frame after its sample was mixed, so up to one frame after that. What is mixed is
  heard later than that, by the limiter's 1.3 ms, by the sink's buffer (21 ms at PipeWire's usual 1024 frames) and by what the device takes, which over
  Bluetooth is more than all the rest and is told by nobody. So at sixty frames a second on a wire the picture and the beat are
  within a frame or so of one another, either way. A game that must strike early asks `beat_of` how much of the beat is left.
- **`go_over(music, when, seconds)`** says `comes` and `over` and turns `plays` on, and turns off whatever waited.
- **What was heard is on the tape** (`HeardOfMusic`), as the clock of a sound card is not the game's: a replay hears the same beats in the same frames
  (`a_tape_replayed_with_nothing_to_hear_it_by_tells_the_same_beats_and_changes`).

## Kept and joined

- **A save keeps the parts, and so the piece, the layers and where in it it was** (`a_save_comes_back_to_the_piece_and_the_layers_and_where_in_it_it_was`), and a piece that
  waited for the bar waits again (`a_save_made_while_a_piece_waits_for_the_bar_comes_back_and_goes_over_on_it`). A cross-fade under way is not kept: the new piece is
  heard alone.
- **Who joined hears the host's music from where it is** and counts it by their own card (`net.md`): less than a quarter of a second apart is
  left alone, since to put it right would be heard and the difference is not. It goes over on their own next bar as the host's `plays` comes
  (`who_joins_hears_the_piece_that_plays_from_where_it_is_and_goes_over_with_the_host`). `seconds` goes over the wire as any field that changed.

## What it costs

`what_a_piece_of_eight_layers_costs` in release, eight stereo layers, of one core on the sound thread: 0.25 % read whole and 0.40 % read as they are heard at 48 kHz,
1.0 to 1.7 % at 44.1 kHz, where each is read between its samples; 0.06 % where all are silent, of which 0.03 % is the empty mixer's.
Each layer read as it is heard has a thread of its own that takes another 0.05 % for Ogg Vorbis, silent or not.

## The sample

`scenes/tunes.toml`: the bass, the plucked strings and the bells come in as one walks up to their posts, and past them a storm goes over on the
bar with a strike laid over it; the lamps beat with the music
(`the_sample_brings_its_layers_in_by_where_one_walks_and_goes_over_to_the_storm`). `scenes/sounds/tunes/` was composed for it note by note in a program that
adds up sines and noise, eight bars at 100 beats a minute and four at 150, whose tails are laid round the loop, and written as Ogg Vorbis: nobody's.
