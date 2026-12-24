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

## The pane

- `Frames` keeps `MOST_FRAMES` and `MOST_BYTES`, no egui in it.
- Records while seen and not stopped; choosing a frame stops it. None chosen follows the newest, one per 250 ms.
- Late from a quarter past the meant time.
- The card lane is the frame's own graph; other eyes' graphs are in the Costs pane.
- Bars are lighter and sorted by time alone, without children; waits last.
- `--picture --pane profiler` records frames of the scene as played (`frames_told`).

## Memory

- **Every card allocation says what for** (`HeldFor`), so kinds plus free add to the reserved (`Streaming`).
- CPU: only what can be weighed (`HeldBesides`) beside `resident`; the rest is "everything else", not guessed.
- A solid shape is weighed once (`bytes_of_solids`), without rapier's pair data; scripts by variables only
  (`bytes_scripts_keep`).
- Counted twice a second, only while seen.
