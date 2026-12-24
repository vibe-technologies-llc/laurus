---
paths:
  - "crates/laurus-fuzz/**"
  - "crates/**/fuzzed.rs"
  - "crates/**/fuzzed/**"
  - "crates/xtask/**/decoders.rs"
---

# Broken input for every decoder

Whatever reads a file, a socket, a clipboard or a script is a target of `laurus-fuzz`, a small fuzzer of
our own in safe Rust: `cargo-fuzz` needs nightly, a C++ runtime and a build of its own, and knows neither
our seals nor what we call sound.

## How it works

- **A target is a test**: a `Fuzzer` over seeds (`of_bytes`, or `of_text` with the words of the language) and
  a closure that reads one input and says its `Verdict`. Each crate keeps its own in `src/fuzzed.rs`, and the
  nextest profile `fuzz` runs the tests of every module of that name.
- **The test runs its own binary again as a child** and watches it: memory is held to a limit of the process
  (`limits.rs`), so an allocation out of proportion ends it, and a child that says nothing new for too long is
  ended by the parent. A panic is caught in the child by a hook that keeps where it was (`trial.rs`). The input being tried is
  written down before it is tried, so it is there whatever the child died of.
  The clock runs from there, and a child that has yet to begin has `STARTS_WITHIN`, so a busy machine is not taken for a decoder that
  hangs (`a_slow_start_is_not_taken_for_a_run_that_never_ends`).
- **An input is timed by what it had on a processor** (`clocks.rs`): the child by the processor time of its process, so
  all its threads, the parent by the same read from `/proc`, and neither says longer than the clock on the wall does, so
  work on many threads is not charged for each. A machine with much else to do then fails no sound input
  (`an_input_that_waits_without_a_processor_is_not_said_to_hang`). What sleeps or waits for ever uses no processor, so
  past `waits_for_what_sleeps`, five times the patience and between 5 s and 240 s, the wall clock alone is heeded
  (`a_run_that_sleeps_for_ever_is_found`). A system without `/proc` has the wall clock only.
- **Every seed must be taken.** A seed that is refused tests the refusal and nothing behind it, and fails the target.
- What is taken, and what is refused for a reason not seen before, joins the seeds (`pool.rs`), so a run works
  its way in.
- **A digest is made right again** (`sealed_by`) on all inputs but one in `SEALED_BUT_ONE_IN`, or nothing behind it would
  ever be reached. `a_sealed_file_is_the_one_it_was_made_from` holds a seal to a file nobody broke.
- The dice are told apart by the seed and the target's name. The gate's seed is fixed, so the gate is the same
  every time; a run by hand takes one from the clock and prints it.

## What is watched

No panic, overflow or index past an end; no more memory than `within` allows (256 MiB unless said); no input
that takes longer than `no_longer_than` (2 s unless said, on a processor). The rest is the closure's to assert of what was
taken: every number finite, every index naming something, every path inside its folder, and **what is taken can be
written and read back as the same**, which is what finds a check the writer and the reader do not share.

## Running it

- The gate gives each target a thousand inputs or a second, whichever is first.
- `cargo xtask fuzz --for 10m` runs every target ten minutes, `cargo xtask fuzz packs --for 10m` those with `packs`
  in their names, `-- -p laurus-asset` those of one crate.
- **A failure is shrunk and left behind** under `target/tmp/fuzz/<crate>.<target>/`, and the test prints the
  seed, the path and the command that plays it: `cargo xtask fuzz <target> --play <file>`. It runs the input alone
  in the test's own process, so a debugger sees it.
- What is found is mended with a test of its own input beside the reader, never by narrowing the target.

## Which decoders there are

`DECODERS` in `crates/xtask/tests/decoders.rs` lists every file that reads what comes from outside, each with the targets that
try it (`TriedBy`) or why none does (`LeftOut`). `every_decoder_is_given_broken_input_or_is_left_out_for_a_reason` finds
such a file by the calls it makes outside its tests (`READS` in `xtask`'s `decoders.rs`: opening a file, taking a number out of
bytes, reading text as a value), so **a new decoder fails the gate until it has a target**, and fails too on a target
no file is listed with. A decoder that makes none of those calls goes unseen: add its call to `READS`, and
its file to the list.

- **A video is tried whole and in its parts** (`laurus-video/src/fuzzed.rs`): a file of any bytes is opened, rolled,
  decoded and converted under a small cap on pixels, or refused, and a sequence header of any bytes is read or refused.
  Pictures of any bytes are parsed for the card, and each one told holds together (its tiles cover it and lie in its
  bytes, what it refers to is there) or none is. The card itself is given broken films only by the tests of
  `laurus-runtime`, a few and always the same: a driver is not ours to break.
  Subtitles of any text are read, said at a few times within their cues, written as WebVTT again and read back as the
  same, or refused (`laurus-video/src/fuzzed.rs`, `video.md`).
- **An IES file of any text** is a lamp whose table is whole and holds only finite light, its strongest one and its mean what it says, or is refused
  (`an_ies_file_of_any_text_is_a_lamp_that_gives_finite_light_or_refused`, `laurus-asset/src/fuzzed/lamps.rs`).
- **An OBJ, its materials and the names of its pictures are tried each alone** (`laurus-asset/src/fuzzed/brought.rs`): any text is a model that holds together or
  refused, any materials leave the model standing, and a picture of any name is found inside the folder or nowhere.
- **An FBX is tried as bytes and as text** (`laurus-asset/src/fuzzed/brought.rs`), from one small file written by hand that has a skin, steps between a morph, layers of a
  clip, levels and pictures in it, the bytes being that text put into the binary kind (`as_binary`, `fbx/binary.rs`).
- **A picture of a sky is tried in each of its files and as it is stored** (`laurus-asset/src/fuzzed/skies.rs`): what is taken is
  stored and read back as the same, a sun in it points one way, and it can be shown small if and only if it can be read.
- **A grading table is tried as text** (`laurus-asset/src/fuzzed/tables.rs`): what is taken is written and read back as the same, and gives finite light
  in every space it may be laid in.
- **What an agent sends is tried down the pipe and as a conversation** (`laurus-editor/src/mcp/fuzzed.rs`, `mcp.md`): bytes cut into
  lines under a cap, each a request or refused, and calls of the tools over a small project, whose scene is written, read back
  as the same and undone to what it was. Tools that need a device, time or the disk are left to the tests over the pipe.
- **A project's code is tried at every step on its way to the card** (`materials.md`): its text as what brings in others and as what the editor colours, offers and tells, what a compiler
  says and the reflection it writes (`laurus-shader/src/fuzzed.rs`, `laurus-editor/src/scripts/fuzzed.rs`), the SPIR-V it compiled to, refused or joined into a whole
  (`laurus-vk/src/code/fuzzed.rs`), and what is kept of it (`a_worked_surface_of_any_bytes_is_whole_or_refused`). Neither the compiler nor the driver is
  handed the broken ones: neither is ours to break, and the check stands before the driver for that. The nodes a text may be made from are tried as a file, as what was
  copied, as edits one after another and as the text they come to, and so is the file of values it may read
  (`a_file_of_shared_values_of_any_text_is_read_and_written_as_the_same_or_refused`, `laurus-scene/src/fuzzed.rs`).
- **What a translator sends is tried as a file and as what it comes to in a table** (`laurus-interface/src/fuzzed.rs`, `interface.md`): what is taken is written and read back as the same, and what of it is brought
  in makes a table with nothing wrong in it. A table of any text that is written into says what was meant and all it said before, or is refused.
- **An effect is tried as a file and run by hand** (`laurus-scene/src/fuzzed.rs`, `effects.md`): what is taken is written and read back as the
  same, and its emitters come to steps within their caps that give finite numbers, or are refused.
- What is left out is vouched for by a digest (AMD's libraries once they are loaded), given by the person or the system
  itself, made by our own build, or letters that any bytes will do for.
- **The editor is looked at like the rest**, in `fuzzed` modules beside the readers: what it remembers of its own
  (`memory/fuzzed.rs`: settings, what was opened, where each scene was stood in, the raw layout), the layout alone
  (`layout/fuzzed.rs`: every pane once, shares finite and within their cap, nesting within its guard, and the dock
  drawn once in a headless frame), and what was left unsaved (`unsaved/fuzzed.rs`, pictures beside it included), and the scenes an id is
  followed into (`following/fuzzed.rs`: the same entities after as before, but for the one renamed). The
  layout reads a value another file already parsed, so no call in `READS` shows it and its line in the list is kept by
  hand. A script the Scripts pane opens is any text, and what the pane makes of it, its tokens, its faults and the
  names it defines, is tried in `laurus-script`'s `fuzzed.rs`, every span within the text and on whole letters. So are a mark on any line of it,
  any condition, and a script that stands at every line, which comes to what it would have without
  (`a_script_of_any_text_that_stands_at_its_lines_comes_to_what_it_would_have`).
  What is offered anywhere in any text is tried in the editor's, and a line of any text is helped with and run on a world in `laurus-script`'s
  (`a_line_of_any_text_is_helped_and_run_on_a_world_within_its_bounds_or_refused`).
  What the person types into a field, and what the editor only copies, hashes or looks through for a
  name (`filing.rs`, before a file is moved), is left out.
- **A folder of files of any text is checked** (`laurus-runtime/src/uses/fuzzed.rs`, `scene.md`): one text as a scene, a material, a table of words, a script, code and a model at
  once, named by a scene that stands; every finding is one line, of a line the file has, and the same the second time.
- **A seed that is taken may carry what the reader must drop** (a direction of no length, a picture that leads out of its
  folder, an entry of no absolute path): a reader broken to keep it fails on the seed itself, in the gate's second, where
  random breaking would take longer to meet it.
