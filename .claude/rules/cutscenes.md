---
paths:
  - "crates/laurus-runtime/src/cutscenes.rs"
  - "crates/laurus-runtime/src/cutscenes/**"
  - "crates/laurus-runtime/src/stage/scrubbed.rs"
  - "crates/laurus-runtime/src/motion/acted.rs"
  - "crates/laurus-runtime/tests/cutscenes.rs"
  - "crates/laurus-scene/src/keys.rs"
  - "crates/laurus-scene/src/curve.rs"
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
| `cue` | a sound or a video played, by the entity that has it |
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

## Saves

- **A save made while one plays comes back into it**: `plays` and `seconds` are fields of the part and so is all it moved.
  What is held besides (`Rolling`) is worked out again from the timeline (`taken_up_at`): acts already played are left
  alone, a cue that is on is sent to where it would be, a prompt before that moment is not told twice
  (`a_cutscene_kept_halfway_goes_on_from_there_to_the_same_end`,
  `a_cutscene_saved_as_it_plays_comes_back_to_the_same_moment_and_the_same_end`).
- **`seconds` set by a script while it plays is taken up the same way**, which is all `seek_cutscene` does.

## Shots

- A shot is seen from the `view` that `from` names, or its own entity's, as that stands at the moment, so a camera that hangs
  from a car rides in it. It cuts, or `eases_over` from what was seen before in place, turn, field and exposure
  (`blended`); the first eases from whoever plays. Within `comes_back_over` of the end the view eases back to them, still
  inside the cutscene's own time, so nothing of it is left once it is over.
- **`along` leads it along a `dolly`**, from `leaves_at` to `comes_to` over the shot by its curve. The curve goes through the
  `point`s right below the dolly by their `rank`: a centripetal Catmull-Rom, which has no loops or cusps where points
  are unevenly apart, walked by its length (`Rail`), so a share of it is a share of its metres. `MOST_POINTS` are read.
  It is called a dolly since `rail` is a joint of the physics.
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
- A `line` is shown by `Captions` beside the subtitles of what is heard (`video.md`), by the settings for those: hidden where a
  person turned subtitles off unless it is there `always`. Its `key` is looked up in the language played (`interface.md`).

## Lanes

- `sets` is a part and a field with a dot between; `of` nothing means the parts of the scene as a whole.
- **`keys` are text, a key a line** (`Keys`, `Kind::Keys`): `seconds value way`, the value a number, three numbers or `true` and
  `false`, the way one of the curves or `hold` and left out where it is linear. Text that cannot be read refuses the scene
  with the line that is wrong (`Unkeyed`), and `keys_of_any_text_are_read_and_written_as_the_same_or_refused` breaks it.
  They are one field and not entities, since a lane is drawn, moved and read as one.
- A lane or a cue that names nothing there is left out with one warning and the rest plays
  (`a_lane_that_names_nothing_there_is_left_out_and_the_rest_plays`).

## Verbs

`play_cutscene`, `stop_cutscene`, `skip_cutscene`, `seek_cutscene`, `cutscene_at` and `cutscene_plays`, and the hook `ends`,
which a video calls too.

## Looking at one

`laurus -- capture scenes/arrival.toml --after 6.5` shows it at a moment: a capture that names no view is seen as the cutscene
films it.
