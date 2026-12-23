---
paths:
  - "crates/laurus-core/src/spans.rs"
  - "crates/laurus-core/src/spans/**"
  - "crates/laurus-vk/src/timepiece.rs"
  - "crates/laurus-vk/src/graph/clock.rs"
  - "crates/laurus-vk/src/memory.rs"
  - "crates/laurus-runtime/src/telling.rs"
  - "crates/laurus-runtime/src/systems.rs"
  - "crates/laurus-runtime/src/counted.rs"
  - "crates/laurus-editor/src/profiling.rs"
  - "crates/laurus-editor/src/profiling/**"
  - "crates/laurus-editor/src/panels/profiler.rs"
  - "crates/laurus-editor/src/panels/profiler/**"
---

# Profiling

Where the time of each frame went, thread by thread and pass by pass, kept over a while and looked through in the
Profiler pane, and what the memory is held for.

## Spans

- **A step says its name while it runs**: `span` of `laurus-core` hands back a guard, and what ran is told as it is
  dropped. `waiting` is the same for a thread that only waits, so waiting is never taken for work. It lies in
  `laurus-core` since crates that are blind to one another all have steps to name.
- **Nobody looking costs one relaxed load.** Recording is one switch for the program (`records_spans`), off unless somebody
  asks: about 1 ns a span while nobody looks and 65 to 70 ns while somebody does, measured by
  `what_a_span_costs_while_nobody_looks_and_while_somebody_does`. A frame of a small scene in a window has about 70 spans, so
  recording is some 5 µs of the 2.7 ms its thread works, which is less than one frame differs from the next: the two
  could not be told apart (`what_a_frame_costs_while_nobody_looks_and_while_somebody_does`). Both were measured in release, on
  a machine that was building beside.
- **Each thread writes into a ring of its own**, `MOST_SPANS_OF_A_THREAD` long and emptied once a frame, so the one lock and
  the one allocation of a thread are at its first span. What does not fit is counted as missed and said, never waited for.
- **A span is told as it begins and once it ends**, so a load that takes a second is there from its first frame, as
  still running (`OfAThread`'s `running`, `a_step_still_running_is_told_each_time_until_it_ends`). Whoever takes the spans
  keeps what each thread is in the middle of, and an end at a depth ends all that was deeper. In a flood the beginnings are left out
  first, so that there is room for the ends, and after one nothing is called running that may have ended.
- **The editor draws what is still running up to the end of the frame**, with a mark of `ACCENT` at that edge, and lays it whole
  into every frame it ran through once it has ended
  (`a_step_still_running_is_laid_to_the_end_of_each_frame_and_whole_once_it_ended`,
  `work_that_outlasts_a_frame_is_laid_in_every_frame_it_ran_through`).
- **A loop spread over threads by rayon is told by the run of items each thread took** and not by the item: its `map` is a
  `map_init` whose first closure is `|| span("…")`, which rayon calls once for each run it hands out and drops at its end
  (`a_loop_spread_over_threads_is_told_on_each_of_them`). What a thread does in between, being lent to another loop while it waits
  for its own, stands inside it as it ran. Loops too short to matter, over texels or corners, have none.
- **Systems name themselves** (`Tells`, `told`): a built-in system, a tuple of them or an ordered set is wrapped as it is
  added, and its span is the name of its function. Systems of a game are added through the same calls. In a release build bevy's pool runs most of
  them, so a frame's systems stand on lanes of its threads beside the main one.
- **The sound callback has no spans**, since its thread may neither lock nor allocate, even once. It stores the most of its time it
  took in an atomic (`most_of_its_time_taken`), and a frame says that share.
- **The thread that rolls a video tells its steps** (`the_thread_that_rolls_a_film_tells_what_it_does`): finding a key
  picture, decoding or handing to the card, developing, and waiting until a picture is wanted.

## Frames

- **A frame is told whole by the `Teller`** (`FrameTold`) from the end of the one before, so frames leave no gap between them:
  its threads, how long it was meant to take, the share of the sound and which run of the graph it asked for. It is asked for
  through `Oversight`'s `asks_for_spans` and comes in `Around`'s `told`, a frame later.
- **What the card took is told with the run it was of** (`Measured`), some frames later, and is put in the frame that asked, never
  in the one it arrived in
  (`what_the_card_took_is_laid_in_the_frame_that_asked_for_it_on_the_clock_or_from_its_beginning`).
- **It stands on the processor's clock where the driver tells both at once** (`Timepiece`, calibrated timestamps, taken where offered
  and never required). Elsewhere its lane begins where the frame does, and says so.

## The pane

- **`Frames` keeps the last `MOST_FRAMES`, and no more than `MOST_BYTES`**, the oldest going first. It has no egui in it.
- **It records while the pane is seen and not stopped.** Choosing a frame, by a click, a drag over the strip or the arrows, stops it, so what is looked at
  is not pushed out. The card's times of the last frames are still waited for, a few frames at most
  (`the_last_frames_are_told_what_the_card_took_once_it_is_stopped_and_no_more_are_kept`). Going on lets go of the choice.
- **With none chosen the newest frame is followed**, one for a quarter of a second, or nothing could be read.
- **A frame is late from a quarter past what it was meant to take**, and is `WARNING` in the strip, its line the time meant.
- **The card's lane is the frame's own graph.** Other eyes run graphs of their own before it (`render.md`), so what they took is read in the
  Costs pane, together.
- **Lanes stand main thread first, then the card, then the others.** A thread that only waited has none. The wheel zooms about the
  pointer, a drag moves, a double click fits a span or the whole frame. A bar is lighter the more of the frame it took
  *alone*, without what ran inside it, which is also what the costliest are sorted by; waits are sunken and stand last.
- `--picture` with `--pane profiler` has no session, so it records frames of the scene as played (`frames_told`).

## Memory

- **On the card every allocation says what it is for** (`HeldFor`), counted where it is made and given back, so the kinds add up to
  what is used and, with what is free in it, to what was reserved. Of the textures and the meshes it says too how much what is
  seen wants of those that are streamed (`Streaming`).
- **On the processor only what can be weighed is told** (`HeldBesides`: motions, heights, sounds, the parts of entities, solid
  shapes, what scripts keep, the interface, and the frames recorded), beside what the system says the program has
  (`resident`). The difference is said as everything else and not guessed at: the editor, the driver and the program are in it.
- **A solid shape is weighed once however many stand in it** (`bytes_of_solids`,
  `a_shape_is_weighed_by_its_triangles_and_once_however_many_stand_in_it`), with the bodies, and without what rapier keeps to find who
  meets whom, which it does not say. **Of scripts it is their variables alone** (`bytes_scripts_keep`): what rhai makes of their
  text is looked into only through its `internals`, which are kept for tests and for standing at a mark. Of the interface it is its fonts, the words laid out
  and the letters drawn; its pictures are on the card.
- It is counted twice a second, and only while it is seen
  (`memory_is_counted_by_what_it_is_for_and_comes_to_what_the_system_says`).
