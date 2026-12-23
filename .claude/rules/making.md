---
paths:
  - "crates/laurus-runtime/src/sketches.rs"
  - "crates/laurus-runtime/src/sketches/**"
  - "crates/laurus-runtime/src/sliced.rs"
  - "crates/laurus-runtime/src/on_show.rs"
  - "crates/laurus-runtime/src/stage.rs"
  - "crates/laurus-runtime/tests/sketching.rs"
  - "crates/laurus-scene/src/project.rs"
  - "crates/laurus/src/looking.rs"
  - "scenes/sketches.toml"
  - "scenes/scripts/sketches.rhai"
---

# While a game is made

What whoever makes a game sees over it as it plays, and nobody who only plays it does.

## Who has it

- **A game is being made while its scene is not in a pack** (`is_being_made`): in the editor, in `laurus <scene>`, and nowhere in an
  export. `making_aids = true` in `project.toml` says an export has it all too, for a build that is tried by others.
- **Its keys are a context of their own** (`MAKING`, `while_it_is_made`), which is entered only where a game is being made, bound anew in the
  settings and by a project as every other, and listed in the settings of no game that is not
  (`an_exported_game_draws_nothing_whatever_is_asked_unless_its_project_says_so`). As every key of the game they type while a field is typed in,
  and are not heard while the settings are open. F7 shows and hides what scripts draw; F2 to F4 are taken by `laurus`, F5, F6 and F9 to F12 by the editor.

## What scripts draw and watch

- **`draw_line`, `draw_box`, `draw_ball`, `draw_words` and `watch`** put lines, words and values over the picture (`Sketches`). A script leaves
  them in: where sketches are off, as in every export, a verb gives nothing back at once, keeps nothing and cannot go wrong but by being given what it does not take. What it is
  given is still worked out by the script, for a value may be worked out by a function that changes something, and a game that goes one way as it is made and
  another as it is played cannot be put right. Such a call costs about a third of a microsecond, which is what making a vector costs.
- **Nothing of it is of the world**: it is told to no mind, saved in nothing, sent to nobody and given back by no verb, so a game goes the same with it and without, and
  from its tape.
- **It lasts a frame or some seconds.** What is drawn in a frame is gone as the next one begins; what is drawn in a fixed step is there until the
  next step, or it would flicker wherever more frames are shown than steps are taken
  (`what_is_drawn_for_a_frame_is_drawn_once_each_frame_wherever_it_is_asked_for`). Seconds are the game's own, so a pause keeps what is drawn and a
  slowed game shows it longer (`what_is_drawn_for_some_seconds_is_there_as_long_at_any_frame_rate_and_gone_after`).
- **With an entity, for a frame, it stands where that entity is shown** and not where the last step left it, so it does not run ahead of a
  moving thing between steps (`Anchor`); for some seconds it stays where it was drawn, as a trace of what happened there.
- **At most `MOST_LINES` live at once, `MOST_WORDS` words and `MOST_WATCHED` values**, a box being twelve lines and a ball 72 of them. What is past that is left out, the
  corner says so for as long as it is so, and the log once. It is no refusal: a script does not stop for what only its maker sees.
- **A value is written to be read at a glance**: three decimals, an entity by its id, sixteen of a list and no more than 200 letters.

## How it lies in the picture

- **It is an overlay that stands in the world** (`Sliced`, shared with the ground walkers stand on, `navigation.md`): a line is cut where it goes a twentieth
  farther from the eye, each part is hidden by what stands before it and shows through faintly, so one sees both that it is behind something and where it goes. Words stand at
  their place as a label does and stay readable through what hides them, for a word put on a thing stands inside it. It is laid over the developed picture, so it is never graded, denoised, upscaled or traced and
  no mirror and no other eye holds it, and the picture kept of a save is taken before it
  (`a_save_has_a_small_picture_beside_it_of_the_world_without_what_is_laid_over_it`).
- **What is watched stands in the corner lines of the interface's language begin at**, over the game's own interface, in the size of words the player chose, and a screen reader finds
  it as a group of its own after what the game shows (`is_told_with`, `what_is_watched_is_told_to_a_screen_reader_after_what_the_game_shows_and_never_speaks_up`). None of it speaks up by itself: values change every frame.
- **A capture holds none unless asked** (`--shows sketches`, `a_capture_holds_what_scripts_draw_only_where_that_was_asked_for`), which plays the scene from its
  beginning with them on. A window goes on showing whatever aspect it shows; F3 does not come to them.
- The editor shows them from the first (`what_scripts_draw`), has them in its Display menu and its palette, and follows the key while a game is in it.
