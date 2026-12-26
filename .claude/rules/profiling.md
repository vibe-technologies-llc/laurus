---
paths:
  - "crates/laurus-core/src/spans.rs"
  - "crates/laurus-core/src/spans/**"
  - "crates/laurus-script/src/tally.rs"
  - "crates/laurus-vk/src/timepiece.rs"
  - "crates/laurus-vk/src/graph/clock.rs"
  - "crates/laurus-vk/src/memory.rs"
  - "crates/laurus-runtime/src/telling.rs"
  - "crates/laurus-runtime/src/late.rs"
  - "crates/laurus-runtime/src/late/**"
  - "crates/laurus-runtime/src/systems.rs"
  - "crates/laurus-runtime/src/counted.rs"
  - "crates/laurus-runtime/src/costs.rs"
  - "crates/laurus-runtime/src/costs/**"
  - "crates/laurus-editor/src/profiling.rs"
  - "crates/laurus-editor/src/profiling/**"
  - "crates/laurus-editor/src/panels/profiler.rs"
  - "crates/laurus-editor/src/panels/profiler/**"
---

# Profiling

Where each frame's time went by thread and pass, shown in the Profiler pane, and what memory is held for.

## Spans

- **`span` of `laurus-core` returns a guard**; `waiting` marks waits, so they are not taken for work.
- **Nobody looking costs one relaxed load** (`records_spans`): 1 ns a span off, 70 ns on.
- Each thread has its own ring (`MOST_SPANS_OF_A_THREAD`); overflow is counted, never waited for.
- **A span is told at begin and end**, so long steps show as `running`; in a flood beginnings are dropped first. The
  editor draws them to the frame's edge, then whole in every frame.
- **A rayon loop is spanned per run** (`map_init` with `|| span("…")`), not per item; tiny loops not at all.
- Systems name themselves (`Tells`, `told`).
- **The sound callback has no spans** (may not lock or allocate); it stores `most_of_its_time_taken`.
- The film thread tells its steps.

## Frames

- `FrameTold` runs from the previous end, leaving no gap; asked by `asks_for_spans`, told a frame later.
- **Card time (`Measured`) arrives frames later and is put in the frame that asked.** On the CPU clock with calibrated
  timestamps (`Timepiece`, never required), else from the frame's start, and says so.

## Late frames

- **Watched for while a game is made** (`is_being_made`, not `is_still`, so a game played in the editor too); a shipped one records
  nothing (`Teller::watches`).
- **Spans are recorded all along**, not only after a late frame: a lone hitch has no frame after it to blame. Measured in
  release: 43 us a frame at 300 spans (recording, taking and judging), 136 us at 1000. While only watching for late frames,
  script costs run at `Tallying::Times` on the plain engine with operations absent (measured in `quick`: 1 hook of ~100 000
  operations 3.11 ms off, 3.14 ms timing only / +1.1%, 3.39 ms with operations / +9.2%; 1000 hooks of 20 operations 1.37 ms
  off, 1.45 ms timing only / +5.5%, 1.52 ms with operations / +10.7%).
- Late: `LATE_FROM_THIS_MANY_TIMES_ITS_USUAL` and `LATE_FROM_THIS_FAR_OVER_ITS_USUAL` both, over the median length of the last
  `THE_USUAL_IS_OF`. A name's usual follows within about a second; so does the length's, so a game slower for good stops being told.
- **Blamed is what is furthest over its own usual** by the time it took alone, so what holds others is not: on the main thread,
  what the systems' threads ran meanwhile is also taken from it. Other threads are not looked at. A wait gives way to a card pass
  over by half as much (`A_PASS_IS_WHAT_A_WAIT_WAITS_FOR_FROM`). Under `A_CAUSE_EXPLAINS_THIS_MUCH` of the extra, nothing is blamed.
  When a script-running system (`script_systems`, named from the systems' functions via `system_name`) is blamed, the file and
  hook that took most of that frame are named (`Blame::Script`).
- A frame is judged once the card said what it took, or after `MOST_FRAMES_THE_CARD_IS_BEHIND`.
- **Nothing is told across a change** (`Conditions`, scene, restart, load, a frame not presented): pause, menu, script debugger,
  focus, size or scale forget the usual, and `FRAMES_TO_LEARN` frames are learnt again. A compositor tells no window moves.
- The last `MOST_LATE_KEPT` are the session's, lent to the world (`LateFrames`) for `late_frames()` and the pane; a warning each
  `A_LINE_IS_LOGGED_EACH` at most, with how many were kept back.

## What frames cost, told

The Profiler pane, an agent's `play` and `laurus capture` share one reckoning (`costs` of `laurus-runtime`, no egui in it):
`rows_of` lays a frame out and takes what ran inside from what holds it, and `costliest` sums a frame for the pane.

- `Reckoning` is over a stretch of frames: the length (median, 95th, worst) and, by thread and name, work apart from
  waits, and by pass on the card, the median and worst of what each took alone. A frame without a name counts as nothing
  in its median. The `MOST_NAMES_TOLD` costliest in all are named and the rest summed frame by frame.
- **The pool's threads are one** (the trailing number of a name is dropped), as which of them runs a system is chance.
- **The first `FRAMES_LEFT_OUT` frames are left out**, while what is loaded comes in and tables fill.
- A span laid over several frames is in each for what lay in it. A pass is counted once a run of the graph.
- `Metering` records spans from its beginning until dropped, so nothing is recorded unless costs are asked for. A frame
  is the step and, with a device, a drawing of the game's own eye at the size asked for; bringing in what is coming is not
  in it.
- **Script costs are tallied alongside spans** (`records_script_costs`, one relaxed load when off): `Tallying::Times` times
  `(file, hook)` on the plain engine with operations absent while only late frames are watched for, and `Tallying::Operations`
  counts operations on the counting engine when costs are asked for (the Profiler pane, `Metering`), with calls, time, longest
  call, operations, most operations of one call and worst entity, bounded to `MOST_TALLIED` kinds with the rest summed as
  others. Nested calls count in their caller alone; running out of `MOST_OPERATIONS` counts as all of it, and half or more is
  marked near. `Reckoning` keeps them after `FRAMES_LEFT_OUT`, and `Report` carries the `MOST_NAMES_TOLD` costliest by time as
  `scripts` in its text and JSON (`capture --costs --for` and an agent's `play`).
- `Census` is what there is, looked at once when asked: parts counted, bodies, what the renderer holds (`holdings`),
  culled counts where the tally landed (triangles only of meshes in clusters) and memory. Nothing is counted per frame
  for it.
- `Report` says what it was measured on (size, lighting, card, a quick or debug build), with no path or name of the
  machine or person. The profile is told by the build script, as `quick` differs from release in no `cfg`.
- `capture --costs` tells of the frames the capture draws (`hears_each_frame`), which are not a game's; with `--for`,
  of the scene played with no window.

## The pane

- `Frames` keeps `MOST_FRAMES` and `MOST_BYTES`, no egui in it.
- Records while seen and not stopped; choosing a frame stops it. None chosen follows the newest, one per 250 ms.
- Late from a quarter past the meant time.
- The card lane is the frame's own graph; other eyes' graphs are in the Costs pane.
- Bars are lighter and sorted by time alone, without children; waits last.
- *Late* lists the late frames; choosing one goes to the frame begun when it did, while held.
- *Scripts* lists the chosen frame's hooks by time with budget share, worst entity and others; clicking a row opens the script
  at that hook (`takes_the_script_to_open`).
- `--picture --pane profiler` records frames of the scene as played (`frames_told`).

## A recording in a file

- *Save…* asks for a file (relative to the project; `.json` is added to another kind, so no authored file is overwritten) and writes
  the frames held as Trace Event JSON on a thread, whole or not at all (`write_whole`). `--recording file.json` does it for
  `--picture`.
- Tracks: frames, the main thread, the card, each other thread; categories `work`, `wait`, `card`, `frame`; counters for frame
  length, spans missed and sound. A span laid in several frames is written once. Only span, pass and thread names, no path.

## Memory

- **Every card allocation says what for** (`HeldFor`), so kinds plus free add to the reserved (`Streaming`).
- CPU: only what can be weighed (`HeldBesides`) beside `resident`; the rest is "everything else", not guessed.
- A solid shape is weighed once (`bytes_of_solids`), without rapier's pair data; scripts by variables only
  (`bytes_scripts_keep`).
- Counted twice a second, only while seen.
