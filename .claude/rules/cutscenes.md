---
paths:
  - "crates/laurus-runtime/src/cutscenes.rs"
  - "crates/laurus-runtime/src/cutscenes/**"
  - "crates/laurus-runtime/src/net/rolls.rs"
  - "crates/laurus-runtime/src/net/tests/together.rs"
  - "crates/laurus-runtime/src/stage/scrubbed.rs"
  - "crates/laurus-runtime/src/stage/recordings.rs"
  - "crates/laurus-runtime/src/stage/listening.rs"
  - "crates/laurus-runtime/src/stage/listening/**"
  - "crates/laurus-runtime/src/motion/acted.rs"
  - "crates/laurus-runtime/tests/cutscenes.rs"
  - "crates/laurus-scene/src/keys.rs"
  - "crates/laurus-scene/src/curve.rs"
  - "crates/laurus-editor/src/timing.rs"
  - "crates/laurus-editor/src/timing/**"
  - "crates/laurus-editor/src/panels/timeline.rs"
  - "crates/laurus-editor/src/panels/timeline/**"
  - "crates/laurus-editor/src/panels/dollies.rs"
  - "crates/laurus-editor/src/editor/tests/timeline.rs"
  - "scenes/arrival.toml"
  - "scenes/scripts/arrival.rhai"
---

# Cutscenes

A `cutscene` is a stretch of time on an entity, and what lies along it are the entities right below it, each with one
part that says when it `begins`. Nothing is a format of its own: a timeline is written, renamed, merged, undone, placed
as a prefab and set by a script or an agent as everything else in a scene is, and two people who move two shots change
two entities.

```toml
[entities.arrival]
cutscene = { plays = true, lasts = 15.0, comes_back_over = 1.5 }

[entities.wide]
parent = "arrival"
view = { field = 42.0 }
shot = { along = "sweep", sees = "face" }

[entities.fire-flares]
parent = "arrival"
lane = { of = "light", sets = "lamp.lumens", keys = "0 300\n8.5 300 in-out\n10 1300 out\n13 900" }
```

| Part | What it lays there |
|---|---|
| `shot` | what it is seen from, until the next shot begins |
| `act` | a clip a figure plays, or the graph it is given back to |
| `cue` | a sound, a video or a piece of music played, by the entity that has it |
| `line` | words shown as subtitles |
| `prompt` | a word told to scripts |
| `lane` | one field of one part, by keys |

## Time

- **It goes on by the fixed step**, first in `Fixed::Decide` (`cutscenes_go_on`), so what it does to the world hangs on
  neither the frames nor the machine: one scene ends as one snapshot at 30, 60 and 144 frames a second and from its tape
  (`a_cutscene_plays_to_the_same_snapshot_at_any_frame_rate_and_again_from_its_tape`, and the sample scene in
  `the_arrival_ends_as_one_snapshot_at_every_frame_rate_and_wherever_it_is_skipped`). It pauses and slows with the world.
- **What happens at a moment happens once, in the order of the moments** (`Laid::happens`): those after the last step's and
  up to this one's, so what begins at 0 is in the first step. Of one moment a cue ends first, then an act begins, a cue
  begins and a prompt is told, each kind in the order of the ids.
- **A lane is a function of the time**, set each step only where it differs. Before its first key it says nothing, so what
  the scene had stands until then; after its last key the value stays. One that sets a `place` gives what it moves a
  `Between` for as long, so it is shown between two steps as a body is.
- **The view is worked out for the moment a frame shows** (`shown_at`), between the last two steps, and is never written
  into the world.

## The end, and skipping

- **`lands` is the one end.** Playing gets there by steps and skipping by one large one: `skips` runs the very `goes` that
  `steps` runs, up to the end, so all that is left happens in its order and the last keys are set. Hence a cutscene
  skipped at any moment leaves the world its end would have
  (`a_cutscene_skipped_at_any_moment_lands_where_its_end_would_have`,
  `a_figure_goes_as_far_as_its_acts_carry_it_at_any_frame_rate_and_skipped_at_any_moment`). What it told is told as well,
  in the frame that follows and in order. A cue the skip passes over is not played unless it `goes_on`, and then from
  as far in as it would be.
- What a skip cannot know is what the world does by itself meanwhile: a body that would have fallen for those seconds falls
  afterwards, and a script that acts on a prompt acts after the last keys rather than before them.
- **At the end** `plays` is false and `seconds` 0 again, so it can play once more, cues that do not `goes_on` stop, and
  `ends(cutscene)` is called after what its prompts told (`scripts_hear_what_is_over`).
- **Stopped is not skipped**: `plays` set false by anyone leaves what moved where it is, stops what was cued and calls
  `ends`. A cutscene taken out of the world lets go of all it held and calls nothing.
- **`skip-cutscene` is an action of the context `cutscene`**, Enter and East of a pad until a person binds it otherwise,
  entered while one that `skips` plays. While one that `holds` plays, who plays is in no context of walking, driving or
  flying, so their wish is nothing; a script that must hold more asks `cutscene_plays`.

## Played by several

Everyone in a session sees the same one, a quarter of a second later where they joined over a slow way
(`both_see_the_same_cutscene_evenly_a_little_later_there_and_it_ends_the_same`).

- **The host decides that one begins, goes elsewhere, stops and is over.** It tells where a cutscene is at a moment of its own
  clock and at what pace it goes (`Rolls`, `Roll`), and nothing more while that holds within 0.05 s, so one that merely plays
  is told once. Each playing has a number of its own (`roll`), so one played again is never taken for the one before.
- **Who joined plays it by themselves along what was told** (`follows`), on the clock their world is shown by, 100 ms behind what
  they hear (`net.md`): so the beginning is heard of before it is due, and the moment is the same for all as everything else in
  the world is. A small drift goes into the pace, up to a second is played through at once, more is taken up as a save is
  (`one_the_host_sends_elsewhere_holds_still_or_stops_does_so_for_all`).
  - **One heard of late begins where it already is**, the whole of the drift at its first step: led there by its pace, it would be behind the places of the same moment for a
    second. An act that is over a step late as it begins leaves whoever acts where the host has them, as they have gone that far already.
  - **One that holds still goes back to where it does**, as a halt is always heard of once it was gone past, and nothing in a cutscene that stands would ever make up for it. One who joins in the middle sees it from where it is
  (`one_who_joins_in_the_middle_sees_it_from_where_it_is_and_their_own_copy_waits_for_the_hosts`).
- **What it moves there is moved by it alone** (`Covers`): the motion of who acts, the sounds, videos and music cued and the parts its lanes
  set are told ahead of when they are due, so they wait until it is over and are taken up as the host has them then. Without it a
  lamp flickers between two moments and a clip begins twice.
- **Who joined begins none.** What a script there does to a cutscene is undone, since the host's script did the same or had a
  reason not to. Prompts are told and `ends` is called there as every other hook is, so what must happen once is done where
  `joined()` does not hold. When the host is lost it plays on alone
  (`a_guest_begins_none_by_itself_and_goes_on_alone_with_one_when_the_host_is_gone`).
- **Who may skip is the part's `skipped_by`**: `everyone` unless said, `host` or `anyone`. Each for themselves is not offered: the
  world is one, and whoever skipped would stand in a world where the cutscene has yet to happen. Between the others, everyone is
  the rule since nobody then loses a scene to another's haste and none waits once all are done with it; a session of strangers
  says `anyone`, a told story `host`. `Askers` holds it:
  - an asking is kept until the cutscene is over, and carries the number of its playing, so one that comes late skips nothing after
    it (`it_is_skipped_once_all_who_play_asked_and_both_land_where_its_end_would_have`);
  - all at the host's own screen are one voice, and a served game has nobody there (`AtTheScreen`), so `host` is skipped by a
    script alone (`where_nobody_sits_at_the_host_those_who_joined_skip_among_themselves`);
  - who watches without a player has no voice, and who leaves takes theirs along
    (`a_scene_may_let_the_host_alone_skip_or_anyone_for_all_and_one_who_left_has_no_voice`).
  Alone one is everyone, and skips at once.
- **Who waits is shown** (`WaitNoted`), since one who pressed and sees nothing presses again, and one who is waited for does not know:
  from the first asking until the last, a line at the top right of every screen says how many of how many want to skip, and to who
  has not asked yet with what key (`who_asked_to_skip_is_shown_at_both_ends_while_the_others_are_waited_for`). `Captions` draws it,
  as large as subtitles are asked to be and whether or not they are on, and it is told aloud
  (`a_wait_to_skip_stands_at_the_top_right_and_is_told_aloud_naming_its_key`). Its words are the engine's
  (`engine.cutscenes`), so a game says them otherwise in its own table, and one that says them empty shows the wait itself by
  `asked_to_skip`, which tells how many asked and how many must
  (`a_game_that_says_the_wait_for_the_others_empty_shows_it_itself`).
- **It ends the same for all**, skipped or not: the host says how it was over (`How`) and each lands by the very `lands` it would have
  alone, at the host's moment. A save made meanwhile, on either side, comes back alone to the same end
  (`a_save_made_while_it_plays_comes_back_to_the_same_end_on_either_side`); the askings are not saved. They are on the tape
  (`a_host_replayed_from_its_tape_skips_when_it_did`).
- The host does not hold still who joined: their own machine does, as late as it shows the cutscene, since stopping them on the host
  would throw them back by the steps they took meanwhile.

## Saves

- **A save made while one plays comes back into it**: `plays` and `seconds` are fields of the part and so is all it moved.
  What is held besides (`Rolling`) is worked out again from the timeline (`taken_up_at`): acts already played are left
  alone, a cue that is on is sent to where it would be, a prompt before that moment is not told twice
  (`a_cutscene_kept_halfway_goes_on_from_there_to_the_same_end`,
  `a_cutscene_saved_as_it_plays_comes_back_to_the_same_moment_and_the_same_end`).
- **`seconds` set by a script while it plays is taken up the same way**, which is all `seek_cutscene` does.

## Shots

- A shot is seen from the `view` that `from` names, or its own entity's, as that stands at the moment, so a camera that hangs
  from a car rides in it. It cuts, or `eases_over` from what was seen before in place, turn, field, exposure, grade, lens and shutter
  (`blended`, `a_shot_eases_a_grade_by_its_numbers_and_two_tables_by_how_much_each_shows`,
  `a_shot_eases_a_lens_and_a_shutter_and_heeds_how_its_camera_turns`); the first eases from whoever plays. Within `comes_back_over` of the end the view eases back to them, still
  inside the cutscene's own time, so nothing of it is left once it is over.
- **A shot that cuts is a jump to the renderer, however near it stands to the last and though both look through one entity**
  (`Take`): it is the shot last cut to that is compared with a frame before, so one that eases or is led along a dolly is none, and
  neither is the way in or back where it eases
  (`a_shot_that_cuts_is_a_jump_however_near_it_stands_and_one_that_eases_or_is_led_is_none`).
- **A lane may lead a value every material reads**, `sets.number` of an entity whose `sets` names it, so rain falls and all of a street turns wet with it
  (`a_lane_leads_a_value_to_the_same_at_every_frame_rate`, `materials.md`).
- **A lane may lead the grade of the view a shot is seen from**, as any field
  (`a_lane_leads_the_grade_of_the_view_a_shot_is_seen_from`), and so pulls its focus
  (`a_lane_pulls_the_focus_of_the_view_a_shot_is_seen_from`, `lens.md`); `scenes/arrival.toml` grades each of its shots and does both.
- **`along` leads it along a `dolly`**, from `leaves_at` to `comes_to` over the shot by its curve. The curve goes through the
  `point`s right below the dolly by their `rank`: a centripetal Catmull-Rom, which has no loops or cusps where points
  are unevenly apart, walked by its length (`Rail`), so a share of it is a share of its metres. `MOST_POINTS` are read.
  It is called a dolly since `rail` is a joint of the physics. `Rail` lies in `laurus-core` and `point` in `laurus-scene`, since a
  river runs through points as well (`water.md`), and fences and walls do (`along.md`).
- `faces_along` turns it the way it is led, `sees` keeps its face to an entity, level.
- **Regions, feet and the detail of a terrain follow the camera and not who plays** (`from_where_one_looks`, `films_from`).
  Of two that play at once, the first by its id films.

## Acts

- An act sets the figure's `motion` and gives it one if it has none. One that names no clip of the model but a graph gives
  the figure back to it.
- **A figure its clip `carries` is led by the act and not by its frames** (`LedByAnAct`, `has_acted`): each step puts it
  where the clip has carried it since the act began, from the joint's way (`Gone`) and the place it left. Summed frame by
  frame it would end a few centimetres elsewhere at another rate and could not be skipped to. A `walker` is still carried
  through the physics, and moved by the same sum when skipped.
- **A clip begun within a frame goes on by the rest of that frame alone** (`Latecomers`), so where a clip is hangs on when
  its act began and not on the frame that heard of it.

## Sounds, videos and lines

- A cue sets `plays` of the `sound` and the `video` of the entity it names. One taken up late is sent to its moment
  (`SentTo`, the `sought` of a `Playhead`). A video fills the screen or not as its own part says.
- **A sound of several files is heard in the one its cue is the turn of** (`Laid::turn_of`, `sound.md`): the first cue of it in a cutscene has turn 0, the next 1. So a cutscene sounds the same each
  time it is played, taken up halfway, scrubbed or watched by who joined, and skipped it leaves the `turn` it would have
  (`a_cutscene_skipped_at_any_moment_leaves_a_sound_of_several_files_at_the_turn_it_would_have`,
  `a_cutscene_taken_up_halfway_is_heard_in_the_files_it_would_have_been`).
- **A cue brings a piece of music in as a script would** (`music.md`): it turns the `plays` of the one it names on, so that goes over from what plays by its own `comes`
  and `over`, and off as the cue is over, so it goes over its `over`
  (`a_cue_brings_a_piece_in_on_the_bar_and_it_goes_as_the_cue_is_over`). What played before does not come back by itself: another cue, or a piece that
  `goes_on`, is what is heard after. One taken up late or skipped to stands as far in as the cue would be, and one that plays already, as after a save, is left where it is
  (`a_piece_that_goes_on_past_a_cutscene_skipped_is_as_far_in_as_it_would_be`, `a_cutscene_sent_elsewhere_sends_the_piece_it_cued_there_too`,
  `a_save_made_while_a_cued_piece_plays_comes_back_to_where_in_it_it_was`). Who joined brings it in by their own cutscene
  (`a_piece_a_cutscene_cues_comes_in_and_goes_for_who_joined_as_for_the_host`). An edited world is silent, so none is heard as the timeline is scrubbed.
  The menu of the Timeline that adds a cue offers a piece as it does a sound or a video
  (`a_piece_of_music_is_offered_among_what_can_be_cued_and_laid_as_a_cue`).
- **A cutscene is as long in every language.** Its cues lie where they were laid for the voice as it was made, so it leaves the same world whatever its lines are said in
  (`a_cutscene_leaves_all_as_it_would_whatever_its_lines_are_said_in`). A line that is longer in the language heard rings on past its cue to its own end, lips and subtitles with it, and one that is shorter is
  silent until the cue after it; a cue is given room for the longest by whoever lays it. A skip cuts what rings on
  (`a_line_longer_in_a_language_is_spoken_past_its_cue_and_a_skip_shuts_the_mouth`). Moving the cues by the language heard was passed over: two who play together would watch two cutscenes.
- A `line` is shown by `Captions` beside the subtitles of what is heard (`video.md`), by the settings for those: hidden where a
  person turned subtitles off unless it is there `always`. Its `key` is looked up in the language played (`interface.md`).

## Lanes

- `sets` is a part and a field with a dot between; `of` nothing means the parts of the scene as a whole.
- **`keys` are text, a key a line** (`Keys`, `Kind::Keys`): `seconds value way`, the value a number, three numbers, `true` and
  `false` or a text in quotes, as the name of a file, which holds until the next key
  (`keys_of_text_are_quoted_and_each_holds_until_the_next`), the way one of the curves or `hold` and left out where it is linear. Text that cannot be read refuses the scene
  with the line that is wrong (`Unkeyed`), and `keys_of_any_text_are_read_and_written_as_the_same_or_refused` breaks it.
  They are one field and not entities, since a lane is drawn, moved and read as one.
- A lane or a cue that names nothing there is left out with one warning and the rest plays
  (`a_lane_that_names_nothing_there_is_left_out_and_the_rest_plays`).

## Verbs

`play_cutscene`, `stop_cutscene`, `skip_cutscene`, `seek_cutscene`, `cutscene_at`, `cutscene_plays` and `asked_to_skip`, and the hook `ends`,
which a video calls too.

## Looking at one

`laurus -- capture scenes/arrival.toml --after 6.5` shows it at a moment: a capture that names no view is seen as the cutscene
films it.

## The Timeline pane

`panels/timeline.rs`, below the viewport in the workspace that animates. It shows the cutscene the chosen entity is or hangs from, else the one
it last showed, else the first of the scene.

- **What it shows is read from the document** (`Timeline::of`, `timing.rs`, which names no egui), a row each for shots, lines,
  prompts, each figure's acts, each thing cued and each lane, and read again when the `revision` moves. A shot or an act has no
  end of its own, so its bar ends where the next begins and trimming that end moves the next (`Ends`).
- **A cue is as long as it sounds**: to the end it says, else to that of its sound (of several, the one whose turn it is) or video at its `pitch`, else, where that loops, goes on past the
  cutscene without `goes_on` or is not known, as of music, to the end of the cutscene
  (`a_cue_is_as_long_as_what_it_plays_unless_it_says_when_it_ends`). Behind its name stands how loud it is along the way (`Envelope`, a hundred
  levels a second, of the first two hours), told against the loudest of it, since what is looked for is where it begins and ends and not how loud
  it is beside another. Lengths and levels are read off the frame and followed as files are written again (`Recording`,
  `Stage::follows_the_recordings`), the length first, since a long sound takes a while to be gone through
  (`what_is_cued_is_measured_and_its_subtitles_are_shown_at_the_moment`).
- **Every edit is one deed** through the free functions of `timing.rs`, each worked out from what stood as the press began and
  carrying its `Hand`, so a drag is one deed and Escape takes it back
  (`every_deed_of_a_timeline_is_undone_and_done_again`,
  `what_lies_on_the_timeline_is_dragged_trimmed_and_undone_a_gesture_at_a_time`,
  `a_drag_on_the_timeline_given_up_leaves_the_scene_as_it_was`). Bars chosen together move together.
- **Snapping** draws to edges, keys, the playhead and the ends of the cutscene, never to what is moved itself (`edge_near`), and
  to tenths of a second away from those. The toggle turns it off and Shift turns it round.
- **Choosing a bar chooses its entity**, so the Inspector edits the rest of it and no field is drawn twice. A key is no entity:
  the bench holds which is chosen (`KeyOfALane`, by its moment), the Inspector shows its moment, its value and its way in the row of `keys`, each typed there
  (`the_moment_of_a_key_is_typed_beside_its_value_and_never_put_on_another_key`),
  and Delete takes the key and leaves the lane. Choosing anything else lets go of it.
- **Scrubbing shows a moment and changes nothing of the document.** `Stage::stands_at_a_moment` puts the edited world where the
  cutscene would have it, worked out from the start each time, and puts back what is written once it is let go of
  (`scrubbing_shows_the_scene_at_the_moment_through_its_camera_and_letting_go_puts_all_back`). It lasts while the pane is seen and no game plays; while one does the playhead is the game's, in `SUCCESS`
  (`Stage::rolls_at`).
- **What is cued is heard and shown there too** (`cued_at`), a sound and a video's sound by one way (`Listening`, `stage/listening.rs`),
  worked out from the moment and never from what the edited world says plays, so nothing of it is written and no script hears an end.
  While the timeline goes a sound is heard along with it from where it would be. Scrubbed, the place come to is heard for a fifth of a second and at most
  every 80 ms anew, by one voice for each thing, so a drag back and forth starts and stops and never piles up
  (`a_place_scrubbed_to_is_heard_for_a_moment_and_what_was_heard_never_piles_up`,
  `a_cue_is_heard_while_the_timeline_goes_from_where_it_is_and_only_as_long_as_it_lasts`,
  `what_is_cued_is_heard_while_the_timeline_is_scrubbed_and_played_and_stops_with_it`). Its sounds are read as one comes to stand in the cutscene
  (`cued_ever`, `a_sound_is_read_before_its_cue_is_come_to_so_the_first_scrub_over_it_is_heard`). A video stands at the moment (`Shows::AtAMoment`), over the whole view only while one looks
  through the shots, and is sought again only once the last seek has shown its still
  (`a_video_stands_at_the_moment_it_is_cued_at_and_the_world_hears_nothing_of_it`). The subtitles of what is cued are shown beside
  the lines of the cutscene, those of where in it the moment is, worked out from the moment too, so they stand while a place scrubbed to is
  silent again (`a_cue_is_drawn_as_long_as_its_sound_and_what_it_says_is_shown_at_the_moment`).
- **A voice that is cued moves the lips of who says it**, by the same rules as in play (`lips.md`), and a face has the mouth of the
  moment the timeline stands at. A line is lipped by hand with lanes on a `morph`, which are over the voice.
- **What is moved in the view while the timeline stands at a moment is keyed there** (`Keying`, `timing/keying.rs`): what a lane of the
  cutscene sets of the `place` that is dragged, turned or scaled gets a key at that moment, and the entity goes on saying what it said
  (`what_a_lane_drives_is_keyed_by_a_drag_in_the_view_and_the_scene_keeps_where_it_stood`). The moment is that of the press, and holding a handle stops the
  timeline, so a drag is one deed and leaves one key; one that ends where it began leaves none. What no lane drives is moved in the scene by as much as it was dragged and is not put
  where the cutscene has it (`what_no_lane_drives_is_moved_in_the_scene_by_as_much_as_it_was_dragged`), so a figure an act has carried away
  stays where it sets out from. A turn is keyed the short way round from what the lane says
  (`a_turn_is_keyed_the_short_way_from_what_the_lane_said_and_put_back_leaves_no_key`).
- **The Inspector shows what a lane sets as the lane has it at the moment**, a place as any other field, with a button at the row's end that goes to
  the lane, and what is typed or dragged there is a key of it at that moment (`AtTheMoment`, `timing/typing.rs`), while the scene keeps what it says
  (`a_place_typed_in_the_inspector_at_a_moment_is_a_key_and_the_scene_keeps_what_it_says`). Every field a lane may set goes by it, since otherwise
  what is typed would change nothing one sees. Of several chosen those a lane sets are keyed and the others say it, in one deed
  (`of_several_typed_into_those_a_lane_moves_are_keyed_and_the_others_say_it`). It stops the timeline, and one gesture keys the one moment it began at.
- **The viewport follows the shots** (`looks_through`): where the person stood is kept and given back. Who flies, turns or
  scrolls the view meanwhile leaves the camera and goes on from there with the lens they had
  (`who_flies_while_looking_through_the_shots_goes_on_from_there_with_their_own_lens`).
- **What is added is added at the playhead**, a shot and a dolly where the view stands, a point after the one chosen
  (`adds_a_point`), a lane with one key of what the scene says.
- **A dolly is drawn in the viewport** (`Dollies`), with all else that goes along a curve (`along.md`), as the runtime works it out (`Stage::led_by`), and its points are entities with a
  mark each, chosen and dragged as everything else that has a place
  (`a_dolly_is_drawn_in_the_view_and_its_points_are_dragged_there`).
