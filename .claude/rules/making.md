---
paths:
  - "crates/laurus-runtime/src/sketches.rs"
  - "crates/laurus-runtime/src/sketches/**"
  - "crates/laurus-runtime/src/beheld.rs"
  - "crates/laurus-runtime/src/beheld/**"
  - "crates/laurus-runtime/src/stage/beheld.rs"
  - "crates/laurus-runtime/src/solid_lines.rs"
  - "crates/laurus-runtime/src/sound/told.rs"
  - "crates/laurus-physics/src/about.rs"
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
  - "scenes/sketches.toml"
  - "scenes/scripts/sketches.rhai"
---

# While a game is made

What the maker has over a playing game and a player does not: what scripts draw and watch, what is solid, what a
thing is, a console, and a deliberately bad network (`net.md`).

## Who has it

- **A game is being made while its scene is not in a pack** (`is_being_made`). `making_aids = true` in `project.toml`
  gives an export all of it, for testers.
- Its keys are their own context (`MAKING`, `while_it_is_made`), unlisted in other games. F1 asks what a thing is,
  Shift+F1 shows what is solid, F7 sketches, Shift+F7 what is heard, F8 opens the console; F2 to F4 are `laurus`'s, F5, F6 and F9 to F12 the
  editor's.

- Late frames are watched for and listed by `late_frames()` in the console (`profiling.md`).

## What scripts draw and watch

- `draw_line`, `draw_box`, `draw_ball`, `draw_words` and `watch` (`Sketches`). **Off, a verb does nothing and fails
  only on wrong arguments**, and arguments are still evaluated, or a game would run differently made than played.
- **Nothing of it is of the world**: not saved, sent, heard by minds or readable back.
- Drawn in a frame it lasts the frame; in a fixed step until the next, or it flickers. Seconds are game time.
- With an entity, for a frame, it stands where the entity is shown, not where the last step left it (`Anchor`).
- The engine watches `network` itself in network games, except where the editor plays several.
- Bounded (`MOST_LINES`, `MOST_WORDS`, `MOST_WATCHED`): the excess is said in the corner and logged once, not refused.

## How it lies in the picture

- **An overlay standing in the world** (`Sliced`, `navigation.md`): hidden parts show faintly, words stay readable. Laid
  over the developed picture, so never traced, upscaled or mirrored, and not in a save's picture.
- Watched values stand in the leading corner and are told to readers (`is_told_with`), never spoken up.
- A capture holds none unless `--shows sketches`. The editor shows them from the first (`what_scripts_draw`).

## The console

- **F8 opens it** (`OPENS_THE_CONSOLE`), the game going on, paused or not. Not while settings, a typed field or the
  debugger hold.
- A line is for someone (`me`): the chosen, else looked at, else played, else the scene (`whom`), settled on opening.
- **It may do only what a script may**: same engine, budgets and verbs, between frames (`lines_are_run`, `Slate`). An
  endless or wrong line is told and switches no script off.
- What it changes is the played world's alone, never the scene's. Lines are taped (`Taped`).
- **A joiner is refused**, the world being the host's, unless `making_aids` is set.
- While open every key, press and pad is its own (`its_console_hears`), and the game is let go of first.
- Offers come from `offered` (`laurus-script`), hooks left out; Up and Down otherwise walk history.
- History is the person's (`Typed`, `console.toml` beside `preferences.toml`, `MOST_KEPT`, `LONGEST_LINE`). An
  unreadable file is left and nothing is written over it.
- Read aloud by itself; code reads left to right in every language.
- It is a world of its own, unseen by scripts, saves and captures.
- In the editor Escape closes it before giving the pointer back.

## What is solid

- **Shift+F1 (`SHOWS_SOLIDS`) or `--shows solids`** draws what physics holds this step (`solids_about`), not what the
  scene says, at the step's own places and not between: colliders, growth and tiles included, joints and where wheels
  would touch.
- The lines are the editor's (`solid_lines.rs`, `lines_of_a_bulk`), laid like sketches, seen faintly through what hides
  them.
- Ink by `Ink`: never moves, led, loose and awake, asleep, lets through, and joints (broken faint).
- Bounded: nearest first up to `MOST_SOLID_LINES`, meshes and heights by the triangles near the eye; the corner says
  when more there is.

## What is heard

- **Shift+F7 (`SHOWS_SOUNDS`) or `--shows sounds`** marks every sound where it is, with a line from the ears and words
  in a corner for those that have no place. `what_is_heard()` writes the same as rows in the console and the script log.
- **It is what `Sounds` worked out for the mixer this step, never worked out again** (`Telling` in `sound/told.rs`,
  `Heard::losses`, `reached_and_met`). Nothing is gathered while neither shown nor asked; only why a sound ended is
  always kept (`Ended`).
- **One reason each, the first that shut it off** (`WhyNot`, one variant a cause in the code). A new way for a sound to
  go unheard takes a variant, its words and a scene that brings it about.
- **Losses are told apart**: distance, what lies between, the water's face and facing away (`Losses`).
- **Decibels are the sound's own as handed over**: what the mixer does after (making way, a treated group, rooms,
  echoes, the limiter) is not counted.
- **With no sink all is told as with one**, save that no voice is ever wanting.
- **A sound along a box or a curve is marked at the place it is heard from** (`sound.md`).
- **A line goes the way the sound is heard**: by the edge or opening it comes round, else straight, solid to the first
  thing met and dashed past it, a tick and its stuff at each. It starts below and ahead of the ears, or it is seen end on; at ears that are an entity's, at their place.
  What lies between is filled in as sounds are traced again, never sooner for being shown.
- Marks differ by shape and words as well as by ink (`HeardInk`). Bounded: loudest, then nearest, up to
  `MOST_SOUNDS_TOLD`; of words lying over each other the louder stay (`kept_apart`).
- **Showing it changes nothing heard**: no sound begins, ends or is ranked otherwise.

## What is this

- **F1 (`ASKS_WHAT_IS`)** asks of what is under the pointer where it is free, else in the middle of the view; F1 again
  in the console it opens pins the answer in the corner, and F1 then takes it away. `what_is()` and `what_is(thing)`
  ask from scripts and the console, and do nothing in a game that is not being made.
- **By what is drawn** (the renderer's `Found`, which also gives the material slot), else by a ray over solids, or in a
  flat scene by its plane; the answer says which.
- Told (`told_of`): id, names, prefab file, parts, model and material, how it is solid and how heavy, its script and the
  first variables it keeps, and what it hangs from. It is written in the console and, pinned, told to readers.
- **Asking changes nothing of the game**: no hook, no dice, no step.

