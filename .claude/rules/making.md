---
paths:
  - "crates/laurus-runtime/src/sketches.rs"
  - "crates/laurus-runtime/src/sketches/**"
  - "crates/laurus-runtime/src/sliced.rs"
  - "crates/laurus-runtime/src/on_show.rs"
  - "crates/laurus-runtime/src/console.rs"
  - "crates/laurus-runtime/src/console/**"
  - "crates/laurus-runtime/src/interface/console.rs"
  - "crates/laurus-runtime/src/stage/consoled.rs"
  - "crates/laurus-runtime/src/stage/consoled/**"
  - "crates/laurus-script/src/running/slate.rs"
  - "crates/laurus-runtime/src/stage.rs"
  - "crates/laurus-runtime/tests/sketching.rs"
  - "crates/laurus-scene/src/project.rs"
  - "crates/laurus/src/looking.rs"
  - "crates/laurus/src/network.rs"
  - "scenes/sketches.toml"
  - "scenes/scripts/sketches.rhai"
---

# While a game is made

What whoever makes a game has over it as it plays, and nobody who only plays it does: what its scripts draw and watch, a console, and a network made worse on purpose (`net.md`).

## Who has it

- **A game is being made while its scene is not in a pack** (`is_being_made`): in the editor, in `laurus <scene>`, and nowhere in an
  export. `making_aids = true` in `project.toml`, a switch among the project's settings in the editor, says an export has it all too, for a build that is tried by others.
- **Its keys are a context of their own** (`MAKING`, `while_it_is_made`), which is entered only where a game is being made, bound anew in the
  settings and by a project as every other, and listed in the settings of no game that is not
  (`an_exported_game_draws_nothing_whatever_is_asked_unless_its_project_says_so`). As every key of the game they type while a field is typed in,
  and are not heard while the settings are open. F7 shows and hides what scripts draw and F8 opens the console; F2 to F4 are taken by `laurus`, F5, F6 and F9 to F12 by the editor.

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
- **The engine watches one thing itself**: `network`, in a game played with others, as measured (`net.md`); not where the editor plays it for several, whose captions say the same (`editor.md`).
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

## The console

- **F8 opens it over the lower part of the picture** (`OPENS_THE_CONSOLE`), and the game goes on meanwhile: a line changes it as it runs, and one that says
  `pause()` stands it still, where lines run on (`a_line_is_run_while_the_game_is_paused_and_may_let_it_go_on`). A cutscene, a menu of the game's own and a pause change nothing for it, for it
  hears before they do. It does not open while the settings are open, while a field of the game is typed in or while the debugger stands the game still; and a line that opens the settings closes it.
- **A line is for someone, and `me` in it is they**: who is chosen in the editor (`has_chosen`), else what is looked at (`is_looked_at`: the first solid the middle of the
  picture meets, or whoever stands nearest it where none does), else who is played, else the scene itself (`whom`). It is settled as the console opens, said before the line, and changes under it only as another is chosen.
- **It may do what a script may and no more.** It is the scripts' own language, run by the same engine under the same budgets with the same verbs, between two frames before the steps of the
  next (`lines_are_run`). It reads and sets what the script of whom it is for keeps and calls its functions (`Slate`, `script.md`). An endless one is stopped and a wrong one told with its place, as `console:1:5`; neither
  switches a script off, and the game goes on (`an_endless_line_is_stopped_and_a_wrong_one_told_with_its_place_while_the_game_goes_on`).
- **What it changes is the played world's alone**: nothing is written into the scene, as nothing a script does is
  (`a_line_runs_while_the_game_is_paused_and_what_it_changed_is_not_written_into_the_scene`). A save made afterwards holds it, being a save of that world.
- **A line is on the tape** (`Taped`), so a game goes again as it went with what was typed into it (`a_game_played_back_runs_the_lines_that_were_typed_into_it`).
- **Whoever joined a game over the network is refused**, from the moment they ask to join, and told so, for the world is the host's; the host has it. `making_aids = true` in the project lets a joiner run lines on their own
  copy, which the host's telling goes over as it goes over whatever a joiner's scripts do (`a_line_of_one_who_joined_is_refused_unless_the_game_says_so`).
- **While it is open every key, press and pad is its own** (`its_console_hears`): the game is let go of as it opens, so nothing held stays held, and hears only that the window changed
  (`a_key_held_or_struck_while_the_console_is_open_reaches_nothing_else`). Its key closes it again, as Escape does and the pad's east button.
- **What is offered is what the Scripts pane offers** (`offered` in `laurus-script`, `editor.md`), with what the script of whom the line is for keeps and what earlier lines let; a hook is not, being no use on a line. Tab
  takes the first or the one stood on, Up and Down go through them, Enter takes the one stood on and otherwise runs the line, and Escape puts them away before it closes. With none offered Up and Down go through what was typed, which
  keeps what was being written for the way back.
- **What was typed is the person's own** (`Typed`): `console.toml` beside `preferences.toml`, never in a project, the last `MOST_KEPT` of them with one typed again kept once, written through a rename at each. A line longer than
  `LONGEST_LINE` is not kept. A file that cannot be read is passed over, said in the log and left as it is, and nothing is kept that day rather than written over it
  (`a_damaged_file_of_lines_is_passed_over_and_left_as_it_is`).
- **It is read aloud by itself** (`is_told_with`): the line is a field named by whom it is for, which the reader stands on; what a line prints and gives speaks up as it comes, and so does the offer stood on with what it says, but not the line one has just written
  (`a_screen_reader_is_told_the_line_whom_it_is_for_and_what_it_gives_as_it_comes`). What is asked of it aloud goes to it and not to the game.
- **Code reads from the left in every language**: the console mirrors nothing but the sentence that says how it is used. It grows with the size of words the player chose.
- It is a world of its own beside the game's, as the settings are, so no script meets it and nothing of it is saved or sent. A capture has none.
- **In the editor** a command opens it, and Escape is the console's until it is closed, then gives the pointer back
  (`the_console_of_a_game_is_opened_on_what_is_chosen_and_has_escape_until_it_is_closed`).
