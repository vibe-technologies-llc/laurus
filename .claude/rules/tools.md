---
paths:
  - "crates/laurus-script/src/own_tools.rs"
  - "crates/laurus-script/src/own_tools/**"
  - "crates/laurus-runtime/src/own_tools.rs"
  - "crates/laurus-runtime/tests/own_tools.rs"
  - "crates/laurus-editor/src/tooling.rs"
  - "crates/laurus-editor/src/panels/tools.rs"
  - "crates/laurus-editor/src/panels/tools/**"
  - "crates/laurus-editor/src/mcp/running.rs"
  - "crates/laurus-editor/src/mcp/running/**"
  - "crates/laurus-editor/src/mcp/changing.rs"
  - "crates/laurus-editor/src/mcp/lowering.rs"
  - "crates/laurus-runtime/src/solid_as_written.rs"
  - "crates/laurus-physics/src/crossed.rs"
  - "scenes/parkour/tools/**"
---

# Tools of a project's own

A script in the project's folder `tools` changes the scene as it is written when a person or an agent asks.

```rhai
fn tool() {
    #{ name: "Raise", says: "Raises what is chosen.", takes: [
        #{ name: "what", kind: "chosen" },
        #{ name: "by", kind: "number", says: "Metres", first: 1.0, least: 0, most: 10 },
    ] }
}

fn runs(given) {
    for id in given.what {
        set_parts(id, #{ place: #{ at: read_part(id, "place").at + vec(0, given.by, 0) } });
    }
}
```

## What a tool is

- **A file of `tools/` itself is a tool**; one in a folder within it is only for `use`. Nothing is said in `project.toml`.
- **`tool()` says what it is, and reading it does nothing**: `OwnTool::read` runs it with a budget of its own and nothing to
  edit, so any verb refuses the file. Opening a stranger's project only reads.
- A row's `Kind` is a number, whole number, text, flag, colour, one of a list, an entity or the chosen. The table is
  distrusted: names, texts, rows and bounds are capped and checked (`Misdescribed`), and what is given is held to its row (`Ungiven`).
  Fuzzed in `fuzzed.rs` of the script crate and, run on a scene, in `mcp/fuzzed.rs`.
- `tool()` may also say `key` as a chord the editor spells (`"Ctrl+Alt+R"`, `Chord`). Letters and other typed keys need Ctrl
  or Alt; a key that cannot be read, lacks a modifier, clashes with the editor or clashes with an earlier tool by path is told
  as a remark (`Unkeyed`, `KeyRemark`), and the tool itself stays usable without a key.
- **A tool's chord is matched exactly and before the editor's own keys**, which pass over a Shift or Alt they do not ask for, so
  `Ctrl+Alt+S` would save. What the editor hears beyond its commands is in `OTHER_EDITOR_CHORDS`.
- **Names that clash are told and the first by path holds** (`CalledAsAnother`), letters' case aside. At most `MOST_TOOLS`, each of
  at most `MOST_BYTES_OF_A_TOOL`; one that cannot be used stays in `OwnTools` with why (`Unusable`).
- They are never packed or cooked, nor is what they alone name. `laurus check` reads them and says what is broken.

## A run

- **It is `change_scene`'s own code** (`Run`, `AsWritten`): each verb that changes becomes the table an agent would send and goes
  through `Changing`, so what is refused, hung, renamed or taken back from a prefab is the same. A thing `change_scene` learns
  is a tool's once it has a verb in `VERBS_OF_TOOLS`.
- `table_of` reads a TOML table of the project from disk with the game's own bounds (`table_at`), held inside the project, and
  only reads. No verb writes a file, fetches, starts a program or takes a path outside the project.
- `warns` keeps a line as a warning and goes on with the run, bounded together with printed lines (`MOST_LINES_OF_A_RUN`), and
  is shown in the pane (`CameOfIt`), the messages and an agent's answer even when nothing changed or the run fails later.
- **`set_down` asks for no graphics device**, so it is the one setting down that answers otherwise than G (`editor.md`): the
  arithmetic is G's (`Falling`, `Sounding`), so stacks stay stacks, but its lines are answered by rays over what is solid
  (`SolidAsWritten`, `of_all_that_is_solid_in`), bodies too, not by what is drawn. What is only drawn bears nothing, what is
  not solid falls by its place, what is strewn is passed over, and so is a solid a line begins within. No script of the scene
  runs and nothing steps. A flat scene seen from the side goes by its outlines as the agent's `set_down` does, one seen from
  above is refused.
  - The world of it is built at the first call and kept while the document is as it was, its own moves aside (`StillSolid`).
    A hundred crates took about 0.6 s of an unoptimized run, at once or one by one.
- **One run is one deed called by the tool**, or none where nothing changed. What fails, is refused, stopped or out of budget
  leaves the scene as it was. **A refused change ends the run even where the script catches it**, since half of it may have been made.
- **It ends within the frame that asked for it**: two million operations or `LONGEST_RUN`, whichever is first, so there is nothing
  to stop in the editor; an agent's run hears its `Halt`. The clock is read between verbs and by rhai's progress. A thousand
  entities added took about 0.1 s in an unoptimized build.
- At most `MOST_MADE_BY_A_RUN` entities, `MOST_LINES_OF_A_RUN` lines printed and warned, `MOST_IN_A_LIST_OF_A_TOOL` ids in a list.
- `random()` begins alike in every run; `seed(number)` begins it elsewhere.
- **Hidden and held bind no tool**, as they bind neither the inspector nor an agent: they are the editor's, not the document's.

## In the editor

- `Tooling` reads them on a thread as a scene of the project opens and again as a file they are made of changes.
- Each is in the palette and in the Edit menu, beside its key where it has one, and its key runs or opens it as any command's
  does (`shortcuts.rs`). **One that takes something shows the Tools pane** (`panels/tools.rs`), one that takes
  nothing runs. The pane is in no workspace. Its rows are the inspector's (`row_of_a_tool`); what is set stays while the editor is open.
- What went wrong is in the pane and the messages with file and line, and a press goes there (`Spot`).
- *New tool* writes `begun.rhai` under a free name and opens it. The Scripts pane knows a tool by its folder, as it does a test.

## An agent's

`read_project` lists them with what they take; `run_tool` is one more thing `change_scene` does, with `entities` as the chosen,
within the call's one deed and taken back with it. `scripting_reference` tells `tools` as a topic. There is no server tool for it (`mcp.md`).
