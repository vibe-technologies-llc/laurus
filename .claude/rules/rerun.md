---
paths:
  - "crates/laurus-runtime/src/rerun.rs"
  - "crates/laurus-runtime/src/rerun/**"
  - "crates/laurus-runtime/src/stage/looked_back.rs"
---

# Looking back on a run

The last of a game that plays in the editor is kept, and gone back and forth through while the game stands still. It is of
one sitting and one machine: nothing of it is written anywhere.

## What is kept

- **A run is stretches**: a `Footing` (the whole of the game at a moment) and the `Taped` of every frame after it. A moment is
  shown by a game begun from the footing before it and led through those frames (`Past`, `Scenario::goes_on_from`).
- **The played game is never touched**: it stands aside and goes on as one never looked back on
  (`a_game_looked_back_on_goes_on_as_one_never_looked_back_on`).
- **A footing is what a save writes, and what a save leaves out**: time left over, the clock and its slowing, the record,
  what was set, volumes, languages and voices, wishes of bindings, the scripts' texts, and which scripts were switched off by
  a failure. Things with no id are given one for it, and lose it again in both games.
- What was walked on is laid again before the first frame, but only where someone navigates.
- Things on their way out as a footing is taken are not in it.
- **Frames are numbered over the whole run**, never twice; frame n is the game after n frames, and a stretch that begins at n
  needs none led through to show it.
- **What comes from outside the frames cuts a run** (`is_changed_from_outside`): an edit led in, a script written again, a value
  set at a mark. A stretch after it `is_apart` and is never reached by going on from the one before.

## How true it is

- **A `Print` is kept every half a second and where the game stops**: places moved since the last, how many things there are,
  what scripts keep, the dice. A rerun is held against each, and the first that differs is told by name (`Stray`, `Strayed`).
  A stray between two prints is told at the later one.
- Two centimetres, three degrees and a hundredth of a number pass: a solver begun anew keeps no warmth of its contacts.
- Of the samples that open without a card, those in `END_AS_THEY_WERE_PLAYED` end within that; the others say so where they
  stray, being piles, ropes, vehicles and cloths.

## Bounds and costs

- `MOST_TIME_KEPT` and `MOST_BYTES_KEPT`; the oldest stretch goes whole, with what happened in it.
- **A footing is copied on the frame and written on `laurus-footing`.** Optimized, 1.2 to 3 ms in the samples and 7 ms at
  30 000 things; so the next waits a thousand times what one took, within 2 to 15 s. A print is 0.05 to 0.2 ms, 3 ms at
  30 000, and is spaced alike. A run is about 0.2 MB a second.
- To begin a rerun is 30 to 90 ms, 240 at 30 000 things, and it goes some ten times as fast as it was played.
- Going back is on a thread, `laurus-rerun`, the newest wish winning and the picture staying until it is there; going on a
  little is led in place, a few milliseconds a frame.

## What a rerun does not do

- It writes no file, grants no wish, logs nothing anew, sounds nothing, buzzes nothing and opens no connection; its `Saves`
  are only looked into. Marks do not stop it.
- The run of a game that joined another is not kept (`WhyNoRun::IsOfWhoJoined`); who joins is on the host's tape as it saw them.

## In the stage

- `keeps_its_run`, `looks_back_to`, `comes_back_from_its_run`; only while held or at a mark. **The game shown takes the place of
  the played one in the stage**, so the view, the inspector and what scripts keep read it as they read any other.
- Going on, a step, stopping and a change of the hold come back first. Edits wait, as at a mark.
