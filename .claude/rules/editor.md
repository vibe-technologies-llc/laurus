---
paths:
  - "crates/laurus-editor/**"
---

# The editor

`laurus-editor [scene]` is a binary over `laurus-runtime`, an `Overseer` of a `Session` (`scene.md`).

## The document

- **The `Document` is the scene being edited**, a `Scene` unfolded from its prefabs, with nothing of the world. Panels change it
  alone, and `Stage::change` takes what changed once a frame, so the world never holds what the file would not.
- **Every change goes through `edit`**, which makes a `Deed` of the entities' written forms before and after by stable id, so a
  new kind of edit needs no undo code. An edit that changed nothing leaves no deed. Deeds are bounded.
- **The list of deeds** (`deeds.rs`, *Go back to…* in the Edit menu and palette) goes several at once by `undo` and `redo`
  (`goes_to`), latest on top, the present and the deed the save lies at marked, waiting where Undo does
  (`goes_back_to`). The row below all is the scene as opened, or before the deeds kept.
- **One gesture is one deed**: deeds of the same `Hand` and name run together, and the hand changes with each press of a button,
  Tab and Enter (`another_gesture`). A drag given up with Escape leaves no undo and no redo.
- **`as_one` gathers many deeds into one**, all taken back where one is refused (agents' changes, `mcp.md`).
- **Unsaved is a comparison, not a flag**: the last deed's number against the one at the save.
- **Places are written tidied**: what a drag did not change keeps its digits, what it did is rounded to 0.1 mm and 0.001 degree.
- **What is copied is scene text**; paste reads it as a scene and gives free ids (`takes_in`).
- **A part is copied alone** (`CopiedPart`), told from entities by its header, so Ctrl+V takes either, in any scene. It goes onto
  all that is chosen in one deed, replacing the part or giving it; a part of the whole scene (`PARTS_OF_THE_WHOLE`) goes on the
  scene and on no entity, each left out being named. A field naming an entity that is not in the scene is left unsaid and told.
- **Put back as made** (`puts_back_as_made`) is what the prefab gives where one gives the entity and the part
  (`takes_back_what_differs`), else the part unsaid; one deed, offered only where it differs (`differs_as_made`), and it removes
  no part.
- **One file is taken for another** (`replaces_file`) in the open scene alone, by the walk over fields the Files pane moves by
  (`replaces_in`, lanes' keys too). It walks the folded scene, so what a prefab gives is left and only the instance's
  changes follow; prefabs that name the file are counted, not written (`prefabs_naming`). Counted before it is done
  (`would_replace`). Files are one where their names resolve alike.
- **Order among siblings is said by `Among`**, taken along by the deed that hangs, places or adds. Copy, duplicate, prefab and a
  new id keep the order, writing again only a group that had one.
- **A panel put beside another takes its `rank`** (`ranks_among`) or loses its own, since a `rank` comes before any order
  (`interface.md`); it then stands on screen where the tree puts it (`hangs_by_its_id`).
- **An entity gets another id in one deed with every place that names it** (`Calling`): children, `Strays`, `Kind::Entity`
  fields, texts a part keeps (script variables). A name is rewritten only where it would no longer find the entity, and as it was
  said. A refused id says why (`Unfit`).
- **Script text is the person's**: a line naming the old id is only told (`StillSaid`), not touched (`quoted_in`).
- **A scene is saved with what its entities were once called** (`called_anew`, `CalledAnew::and_since`, `scene.md`), for players'
  saves: renames of what lay on disk, none for entities made since or renames undone before the save. Past `MOST_CALLED_ANEW` the
  oldest go. A game played from unsaved work has them too.
- **An id is followed into other scenes only once saved and only on the person's yes** (`Following`, `NamedElsewhere`,
  `called_since_it_was_saved`): every scene that places this one, however deep. The scene is written first; what waited for the
  save waits for the answer. Saved games need none.
- **What does not read cleanly is never touched**: a file that does not read, already uses the new id or would find another by it
  stays, as do scenes that place it (`Told::lacks`). Each is re-read before writing and written through a temporary file, sync and
  rename. Packs are never written, *Save as* follows nothing, other scenes' scripts keep what they say.
- **A prefab made of entities stands in for them** (`stands_in`, `prefab_of`): the file is written, then one deed places it where
  the first stood. Undo keeps the file. It does not stand in (`Unstood`, file still written) where they have different parents,
  one comes from a prefab, one acts on its own parent (`ACTS_ON_WHAT_IT_HANGS_FROM`), a name could not be said, or the scene
  would read another file by the new name. `Placing` cuts a scene into regions (`regions.md`).
- What is saved is folded back into prefabs by the runtime's `PrefabFiles`, which opened it.
- **What differs from a prefab is taken back, written in or parted from** (`document/placed.rs`), each one deed, refused with why
  (`Unplaced`). All speak to the file this scene places, never one further in, since that is where the scene says it (`scene.md`).
  - *Taken back* (`takes_back_what_differs`): the pieces leave the folded scene, which is laid out again, so nothing is left of
    them. An added entity goes with all below it; another `from` goes with what was said inside it.
  - *Written in* (`writes_into_its_prefab`) **is a draft** (`PrefabDrafts`), as a material's change is: other places show it at
    once, its file is written with the scene's save, and before that nothing is on disk. So undo is undo: after a save it makes
    the next save write the file back. The file is read again first and once more at the save, and what others changed is kept.
    Names are said as the prefab would say them. Refused: a name, parent or order outside the prefab, a file of a pack, outside
    the project or that does not read, a stray, and whatever would not look the same here after (`WouldLookOtherwise`).
  - *Parted* (`parts_from_its_prefab`): `gate/flame` becomes `gate-flame`, or the next free; prefabs inside it stay prefabs. All
    that names one follows as a new id does, cutscenes, saves and other scenes included. One inside another is refused with the outer to part
    from first; a region too, since it has to be a file (`regions.md`). Strays go, and are told.
- **`Bench::differed` remembers what differs by when its place was last touched** (`touched_at`), so dragging one thing reckons
  no other; the tree asks only for rows that are seen.
- **A prefab is opened as the document** (`Ask::GoInto`, unsaved work asked about first), at what was chosen inside it.
  `came_from` stacks the scenes and what was chosen there, for *Back* (`Ask::GoBack`, Alt+Left); opening any other scene clears it.
  A pack's is not opened, since it could not be saved.
- **A drawn picture is of the document** (`Pictures`): deeds hold it whole before and after (pages are shared, deeds bounded by
  unshared bytes). `draw` in one `edit` makes one deed. `Stage::shapes` gets it once a frame, not in play. `revision` does not
  count it, or lists would be rebuilt at every dab.
- **Saving writes pictures first and the scene last**, so a scene never names a missing one. A new picture no part names is not
  written.
- **Materials, effects, stories, casts, shared values, figures and `brought.toml` changed are of the document too** (`OwnFiles`, `Own`;
  `materials.md`, `effects.md`, `2d.md`), written between the two.
- **Pictures are encoded and written on a thread**, temporary file and rename. `Document::save` only begins; `finishes_saving`
  writes the scene once they are done. A save asked meanwhile runs one more round with the newest. Any failure writes no scene,
  stays unsaved and is said.
- **What waits for a save waits** (`after_saving`): leaving or opening during a write goes on after it, dropped on failure. A
  document let go waits for the thread.
- **A picture written elsewhere is taken up as a deed, a sample at a time**: theirs where they changed it, mine elsewhere. It is
  looked for again at save and what cannot be read is not written over. The editor knows its own writing by length and time.
- **What another program writes to the scene or prefabs is taken up as a deed** (`follows_its_files`), a field at a time beside
  unsaved work. Own saves are known by a digest; with no stage watching, `takes_up_what_was_written_elsewhere` looks
  (`written_again`).
- **Export** (`Ask::Export`, `Dialog::Export`) asks about unsaved changes first and runs the runtime's `exported` on a thread
  (`Exporting`). The program copied is the `laurus` beside the editor, since the editor is no game. *As one file too* is
  `--one-file`, and *Export anyway* keeps it. Messages say where that file is, what a shop's words lack and how the game
  is put into a menu (`said_of_what_is_handed_on`, `scene.md`, *Exporting*).
- **In a mod's folder what is saved over a file of the game is kept as changes** (`writes_text`, `mods.md`), and the menu packs the
  mod in place of exporting and tries it in the game, both on that same thread.
- **Filming a cutscene** goes as an export does, from the Timeline (`Ask::Film`, `Filming`, `filming.md`).
- **Work not saved outlives the editor** (`Unsaved`): ten seconds after a change it is written on a thread to `unsaved/` in the
  person's settings, with changed pictures and `called` renames (absent reads as none). It is offered at open and taken up as a
  deed. It goes when saved or lost on purpose.
- **Opening another scene or project is a new stage in the same window** (`take_what_to_open`). The project is the one the scene
  stands in, never editor state.
- **Places of the eye** (`places.rs`, `memory/places.rs`) are named per scene in the memory, never in the scene: where the eye
  stands, its `Facing`, height and metres to the middle (`Standpoint`). Alt+1 to Alt+9 go and with Shift keep, since Ctrl+number
  turns the workspace. At most `MOST_PLACES` a scene, names of `LONGEST_A_PLACE_NAME`, and `MOST_SCENES_WITH_PLACES` scenes, the
  longest unchanged let go, so the file stays within what is read. Kept at once, not on leaving. Refused while the game's own
  eye is looked through.
- **The editor remembers in `editor.toml`** (`Memory`): visits, camera per scene, places of the eye, script marks, workspace, effect view, changed
  `Docks` per workspace. A layout may lack any pane but the view; lacking it or doubling a pane is passed over. Panes added later
  (`ADDED_LATER`) join another's tabs. Written when a scene is left and Settings closes, not each change. Unreadable is said and
  left unwritten; `--picture` keeps nothing (`remembering`). Versions 1 to 6 each have a step, never edited (`opened_as_tables`; `part_the_scripts_from_the_view`; `panes_of_the_workspace_that_builds`; `a_mind_beside_the_motion`;
  `clips_beside_the_motion`; `places_of_the_eye`).

## The hub

`hub.rs`, shown with no scene open (`shows_the_hub`). It has no state the rest reads.

- The last project leads, large, with the one accent button; others, then `TEMPLATES` (`Template`, `scene.md`), then samples.
  New project makes a folder of the name where the last project was, else home.
- **A beginning's card says one line, read whole on the narrowest card** (`CARD`), held by a test with no card to draw on.
  Cards wrap into as many rows as the window asks, on the hub and in the *New project* dialogue, which scrolls them where
  the window is low.
- *Make a mod of a game…* stands beside the templates, and a mod's folder is a card as a project's is (`mods.md`, *In the editor*).
- Cards (`hub/card.rs`) list projects from the memory. A gone folder is shown as gone and does not open; removing a card touches
  nothing on disk.
- A card says branch, ahead and behind, uncommitted files and the latest `COMMITS_SHOWN` commits, only for what is under the
  project's folder. It keeps its height whatever it says, so nothing moves when the answer comes. An unreadable repository is said
  and the hub goes on. The hub does no git action.
- **No frame waits on git**: one reader thread (`Histories`) answers folder by folder, on show and on focus; it is dropped without
  join. `--picture` answers at once (`answers_git_at_once`).
- *Close project* (`Ask::Close`) returns here, asking about unsaved work, and gives the stage up (`Session::closes`).
- **A project's picture is the view as last saved, closed or left** (`asks_for_a_snapshot`, `scene.md`; *Snap steps*), never while playing;
  derived data in the settings' `hub/` (`Album`), never in the project, written on a thread.

### Samples

The shelf for them (`Shelf`, `hub/shelf.rs`); what a sample is and how one is added is in `scene.md` (*Samples*).

- **A press makes a copy and opens it**, asking nothing but about unsaved work; the copy is numbered where the name is taken, so
  a sample reopened is as it came.
- Two rows (`ROWS_AT_FIRST`), then "Show all"; most telling first, large models last.
- A sample whose models are missing is dimmed, says which and where, and makes nothing; re-looked at on focus.
- Pictures and missing files are read on a thread. The copy is made in the frame, files in parallel (60 ms at most).
- Each card is a button for keys and screen readers.

**The samples are in the program.** `crates/laurus-editor/build.rs` compiles every file of `scenes/` in, LZ4 where smaller, and
`shipped_with_the_editor` hands them to `files::carry` (`asset.md`). Nothing is unpacked until one is opened.

- Not a `laurus-asset` pack: the build script would build that crate twice, and pack digests guard against disk and strangers,
  neither between a program and itself.
- Costs about 6 MB of the release program.

**Pictures are `scenes/pictures/<name>.webp`**, 480 by 272, made by hand with `cargo run --profile quick -p laurus -- samples
[name]...` from the repository root, on a machine with the large models, when a scene looks otherwise (`sample_pictured`). They
are illustrations, not golden images: tests check only that each exists and is small.

## Settings

- Edit or Ctrl+comma; the palette opens a setting's page. Pages are `Section`s, editor's above the game's. General has
  `wants_less_motion`. Taking a tool letter already assigned swaps the two, and hints follow.
- Game pages share the player's declarations and act on the open stage (`said_of_what_upscales`, `upscaling.md`). The editor keeps
  its own window, scale and viewport preferences.
- **Network is among the game's pages, not in the game's menu** (`Section::Network`): it is for who makes a game and applies to
  `laurus --join` (`net.md`).
- Pads stand over bindings, unknown ones first; naming one asks at the foot of the window and never widens it.
- Escape leaves capture first, then the window. Play keys wait while Settings is open.

## Drawing

- **egui gets events and returns triangles** (`Face`), laid over the world by the renderer's `Overlay` (`render.md`), encoded once
  (`color.md`). Points become pixels there only.
- Input methods: `Face` maps `Composing` and `Written`, gives the caret in pixels, or nothing for the frame egui breaks off a
  composition. While the game is played and egui types nowhere, the game's box is told.
- A field's text is taken from egui's events (`TypedIn`), so an input method is told surrounding text, never of a password; text
  the editor puts in is told only with the next change.
- A settled selection is offered as primary selection (never passwords), and a middle press pastes where pressed (`selects`,
  `asks_to_paste_the_selection`), though the text arrives frames later.
- A shortcut follows the letter a key types; a digit or named key its place.
- A glyph sheet changed in part is put whole, from a kept copy.
- Colours, type, sizes live in `look.rs`, icons in `glyph.rs`; no panel has its own.
- A fresh dock takes proportions from the first frame in points (`laid_out`), the display scale given to egui as native pixels per
  point. Saved proportions win.
- **egui carries BT.709 in 8 bits** (`interface.md`): a wider colour is made paler whole (`drawn`), never cut per channel, and the
  swatch and picker say which it is past.

## The look

A quiet bench round a picture whose colour is judged: neutral greys, one signal, rank by lightness, weight and space. Every
control comes from `look.rs`.

- **Surfaces are neutral greys** in one order (`UNDER_ALL`, `INPUT`, `PANEL`, `RAISED`; text `TEXT`, `QUIET`, `DIM`) with R = G =
  B, so no hue leans the picture. Slate blue and yellowish graphite were tried and turned down by the user.
- Panes are round-cornered sheets `GUTTER` apart (`rounds_off`); no line parts panes, `LINE` only inside one.
- **`ACCENT` means what one has hold of and nothing else** (selection bar and outline, held handle, focus ring, caret, Enter's
  button, palette matches, listened key, brush, chosen tiles, drop target). Not tabs, tools on, switches or Play. It is violet, 30
  degrees of hue from the Z axis blue.
- One `primary` button a surface; others `RAISED`, rare ones flat icons.
- States: `WRONG` failed or destroys, `WARNING` not as it will be shown, `SUCCESS` what the playing game has. `AXES` only on
  handles and letters before numbers. All keep 4.5:1 on every surface.
- **An edge means a thing floats**: `BORDER`, shadow or `GLASS` with `FLOATS`; controls at rest have no line, `ROUND` corners,
  nested `NESTED`.
- Hover is a step lighter (`RAISED`, `HOVERED`), on is `CHOSEN`, pressed `PRESSED`.
- Lines are whole pixels at every scale (`hair`, `fitted`), heights whole at 1, 1.25, 1.5, 2: multiples of four points
  (`CONTROL`, `ROW` 24, `SECTION` 32, `TAB` 36, `BAR` 40, `STATUS` 28).
- Inter, weight carries rank; few sizes (`BODY` 13, `SMALL_TYPE`, `HEADING`, `TITLE`, `DISPLAY`); sentence case, no capitals or
  spacing. `InterVariable.ttf` has its digits mapped to tabular figures so numbers do not jitter. JetBrains Mono only for ids,
  paths and scripts (`code`). Games keep their own fonts.
- **Scripts are the one place hue tells words apart** (`of_code`): each colour 4.5:1 and at least 20 Oklch degrees from accent,
  axes and each other.
- Icons are data (`Icon`, `Mark`, `Pen`) with whole-pixel pens on pixel middles, sharp at every scale; never font glyphs
  (`the_fonts_have_every_glyph_that_is_written`). `paint_times` enlarges them.
- Icons stand before actions, part names (`of_part`) and pane tabs (`Pane`'s `icon`). A narrow tab strip says less, never half
  (`Room`).
- A wordless control has a name (`named`, `Named`) for reader, hint and tests.
- **Same thing, same control**: one of few `segments`, of many a menu; `switch` in properties, `checkbox` in menus and lists;
  ranged numbers filled (`number_between`); `field` for text, `search` for seeking.
- Lists are lit rows (`band`); row actions at the end show on hover or focus, room kept (`icon_seen_when`).
- Over-long field text ends in an ellipsis unless typed in (`ends_short`), whole in its hint.
- **Nothing said is cut sideways** from 1280x720 up at any scale: heads wrap to two rows, a narrow view folds its bars into a menu
  (`ROOM_FOR_EVERY_CONTROL`), long menus scroll (`long_menu`).
- Empty states say what they are for with the button that begins (`blank`, `nothing`). Hints say what labels do not.
- Animation is `animation_time` (a tenth of a second); nothing moves untouched, so an idle bench draws no frames.

## The shell

- The application bar (`bar.rs`) has menus, workspaces, palette field and Play. **What acts on the view lies over the view**
  (`panels/over.rs`) and takes the pointer from the world. Status line: `status.rs`.
- A `Workspace` is an arrangement of panes (Build, Animate, Script, Measure), by press or Ctrl+number, each keeping its own changes
  and reset alone. Any pane can stand in any; only the view cannot be closed. A pane asked for is shown in its workspace; nodes and
  findings in the one in front (`is_shown_once_asked_for`).
- **A side pane is never narrower than in an editor opened fresh at this size** (`dock/sides.rs`, `widens`), while the window
  keeps the panes' shares: the floor is laid over the shares for one frame and taken off again, so a window that grows gives the
  width back, and what is in the middle gives way first. A side pane is one beside the view, or beside the scripts in the Script
  workspace. One the person dragged narrower, by pointer or keys, is left so (`narrowed` in `editor.toml`) until dragged out.
- A tab strip too narrow for its icons draws them bare and the pane in front by its name alone (`Room`).
- **Every action is a `Command`** (`commands.rs`); menus, right presses and palette are made of them. A new action is a new
  `Command`.
- Ctrl+P is the palette (`palette.rs`, `sought.rs`); it gathers on open and searches only as text changes. No letter is a shortcut
  while open.
- **The bar is the title bar** where the window draws its own (`Framing`'s `draws_its_own`, asked on every compositor,
  `decorations.rs`), showing only controls the compositor offers (`WINDOW_CONTROL`); where it insists on its own there are never
  two. Close asks as Quit does.
- Edges resize unless maximized, tiled or fullscreen (`is_resized_by_its_edges`, `edge_at`, `Edge::held_at`); egui hears nothing
  there, and a drag begun inside is not taken. Move, resize, minimize, maximize go through `Oversight`'s `steers`, never a
  backend.
- A `Dialog` asks one thing, Enter the filled button, Escape Cancel, destructive in `WRONG`. No dialog or pane cuts its text.

## The viewport

- What is asked of the renderer (pick, drop surface) answers a frame or more later and is asked until answered.
- The world hears nothing unless one flies (right button, `Walk`) or plays; keys held as flight ends are released.
- F5 plays and stops; the stage gets the document's prefabs first (`mcp.md`). Escape closes the game console (`making.md`), then
  releases the pointer, then stops; a click or Enter re-enters. The camera returns. F5 at a mark runs on. While a value is
  typed anew where the game stands, Escape gives that up and nothing else.
- **The document is edited while playing and the game takes each change**, undo and redo too (`scene.md`). What it cannot take is
  warned (`TAKEN_AS_IT_RUNS_ON`). The game's own doing changes no document.
- With keys out of the game, tools ask the game's world where things are (`in_the_game.rs`) and still write to the document
  alone, a deed each, which the game then takes. Moving, turning and scaling what is chosen (`reaches_into_the_game`, held while
  gripped), *Along surfaces*, set down, brushes over terrain and tiles, and files or models let go in the view all work so.
  - **What is written is what the person saw.** Something new is where it was let go in the world; what hangs from a moved or
    turned thing, a mark laid on one too, is written against its parent as the parent stands in the game
    (`writes_what_stands_in_the_game`, `as_it_stands`). Only fields that moved are written (`stands_in_the_game`), and only
    what `hangs_as_written` is moved.
  - A stroke shows at once; its solids and walkers' ways follow as after any stroke (`terrain.md`), and a held game takes
    all edits when it runs on.
  - While a brush takes the press the view does not take the keys (Enter does), and Escape gives up a stroke before it
    stops anything.
  - At a mark of the debugger, or while the game plays another scene, they wait and say why (`Wait`).
  - **F frames only an eye the editor leads** (held, keys out), and says so otherwise. Corners of flat shapes, the Rooms tool
    and posing still wait until nothing plays.
- **Handles are arithmetic over a `Camera` and screen points** (`handles.rs`), no state, no egui. A drag starts from where things
  stood at the grip, never from the last frame. Edge-on rings turn by drag length; edge-on planes are not drawn.
- **One entity whose `footing` is an outline has a handle at each corner** (`outlining.rs`, `panels/outlining.rs`), in every
  tool but Shape and Rooms, never while playing or posing, and before the tool's own handles. A corner is dragged in the plane of
  the outline (`Lies`), snapping as a flat shape's does (`Pulling`, shared with `corners.rs`); a smaller handle in the middle of
  a side becomes a corner once dragged. A click chooses a corner (`ChosenCorner` on the bench), and Delete then means it, never
  leaving fewer than three, and Escape lets it go first. The menu's Delete still means the entity. Unreadable points show none.
- A flat scene is seen straight on, never flown (*In the editor* in `2d.md`).
- Chosen things are outlined with their children (`PointedOut`), not in play, and what is chosen wins over a thing's own
  `outline` (`scene.md`), which shows while editing as every part does; overlay lines carry depth by the cut rectangle
  (`stands_in_the_world`) and are dim behind walls. A mark is forgiven half a metre.
- **F frames all chosen with children** (`around`); with nothing sized, a point, unwidened by unsized children.
- A chosen entity's solid and joint are lines (`Stage::touch_of`, *What is told without a step* in `physics.md`, `solid_lines.rs` of the runtime, shared with what
  a playing game shows, sliced by `felt.rs`); also
  wheels (`treads_of`), `swing` bones (`motion.md`), water rooms and openings, `footing` (`edges_of_a_footing`). Outline colour,
  the unheld joint body in faint `TEXT`, never `AXES`. `Sliced` slices lines by depth.
- "Solids and joints" shows all near (`MOST_FELT`, `FARTHEST_FELT`), never in play.
- **A click goes to what is in front**: handle, game interface panel, mark, world. Repeated clicks walk panels inner to outer then
  behind; a label and the world compete by depth. Screen-only panels have no handles; a hidden interface takes no click.
- **An entity without a `place` has no handles or mark**, or a handle would write it one.
- A drag starts from where a thing is seen (its standing), so joint-hung children drag right. What a joint holds has no handles.
- **G sets down all that is chosen, Shift+G leans it with the slope as well** (`SET_DOWN`, `SET_DOWN_ON_THE_SLOPE`,
  `setting_down.rs`): one deed; lines over each footprint (`MOST_PLUMBS`), falling by the least gap; the renderer answers (*What
  lies over the world* in `render.md`). Lamps and decals fall by place. Children go along and bear nothing; chosen ones below fall
  first, so stacks stay. Nothing under: stays and is named. Refused while a joint is posed. Agents use the same `Sounding`.
  - **A flat scene seen from the side has no rays to ask** (`in_the_plane.rs`): the fall is worked out from outlines in the plane
    (`InThePlane`, the shapes the game would have, one-way ones bearing from above; without one, the box of the picture or
    shape), so no device is wanted. What is sunk under a centimetre is lifted; deeper it stays. Seen from above there is no down,
    which G says.
- G leaves rotation as it is; Shift+G uses the mean slope under all of it, the upmost axis turned to it, then lets lines down
  again.
- Shift-drag or *Along surfaces* (Ctrl+G) lies on what is under the pointer (`panels/settling.rs`), box against the facing side;
  release waits for the answer. It catches at others (`catching.rs`, `POINTS_CAUGHT_WITHIN`) on boxes flattened along the surface
  normal, or a low box would lift to a tall one's corner. In a flat scene seen from the side it lies on the outline nearest the
  pointer, however far; seen from above it does nothing and the command is greyed.
- **Turned to what it lies on** (`TURNS_TO_SURFACES`, off, kept in `editor.toml`): the upmost axis goes to the normal under the
  pointer as it is dragged. In space each turn is carried from the last (`Steady`), so a normal that wavers never spins it; in
  the plane the angle is the side's alone. Escape gives the old turn back.
- Lists are rebuilt when the document `revision` changes (keyed by value: `serial`, `revision`, unfolded, search), never each
  frame or mid-drag, never by remembering to invalidate. At most `MOST_MARKS`; only visible rows drawn (`below_the_rows`).

## Snap steps, and what is hidden or held

- **`Steps` on the bench are what everything snaps by**: metres, degrees and scale, each one of those offered (`METRES_OFFERED`,
  `DEGREES_OFFERED`, `SCALES_OFFERED`), from a menu over the view or two commands for the metres. Drags, nudges, corners,
  posed joints and the Rooms tool take them; nothing snaps to a constant of its own. Kept in `editor.toml`, a value not offered
  being the usual one.
- **Hidden and held are the editor's alone** (`KeptBack`): ids on the bench, never in the document, the undo stack or the memory.
  What hangs from one is so too; they follow renames, go with what is removed and with the scene. A row's eye and lock turn
  its own, as do the commands for the chosen.
- **A hidden entity is not in the edited world**: the stage is handed the scene without it and told it changed, so it is
  neither drawn nor picked, has no handles, marks or outlines, and what the world alone knows of it (a model's slots, a rig)
  is not there to show. Playing hands over everything first. The document, the save and the game are never short of it.
- **A held entity is drawn and passed over**: its mark and panels take no press, and a pick or a material let go on it is asked
  again as a line through the pixel that passes all held things (`Passing`, a `Plumb`), which also passes what is strewn and
  meets no water. A material let go through one goes on the slot that line hit of the model behind: the line's answer says which
  part it met (`Met`, `slot_of_part`).
- **An entity the game hides or puts to rest** (`hidden`, `resting`, `scene.md`) is in the edited world, drawn as the game draws it,
  so not at all: its row is dim, with a mark whose words say which and whether by its own part (`Out`), told aloud too. It is chosen in
  the tree and has its handles.
- **Held means held.** Handles, nudges, setting down, the Rooms tool, brushes over land and tiles, corners pulled or keyed and
  joints posed or mirrored change nothing hidden or held, and say why once where they would have begun (`stays_where_it_is`),
  which a reader is told. A hidden block shows no holds. The inspector and tree work as ever.
- **A project's picture hides nothing.** With something hidden, leaving or closing first hands the stage everything and waits
  until nothing is being brought for a while (`Portraying`), then takes the picture and goes on; saving or going to another
  scene meanwhile takes none, so the last whole one stands.

## Several views at once

- **The Viewport pane is one, two or four views** (`Split`), one pane whichever, halved on whole pixels (`Divided`); below
  `LEAST_A_VIEW` fewer are shown, the worked one always.
- **One is worked in: the frame's eye**, lit as the project is, with game interface, outlines, picking and flight. Others are
  extra eyes (*Other eyes* in `render.md`) via `Oversight`'s `beside`, egui textures numbered by `EyeId`.
- A press, wheel or drag over a view selects it before it is heard, so one press grips. It never changes while a handle or brush
  is held, one flies or a drop awaits.
- Each keeps its camera and `Showing` (aspect, marks, solids, navigation, `Facing`); `Bench`'s `shows` is the worked view's.
  Navigation is drawn there only.
- Views are free or straight (top, front, right; `2d.md`); turning keeps the middle and size. A first-opened view is Perspective,
  Top, Front, Right by number (`TIMES_WIDER_AT_FIRST`); flat scenes are all along -Z, heeding `high` only there
  (`as_it_is_looked_at`). Arrows pointing at the eye are not gripped.
- Outlines and mark hiding come from the frame eye's pictures, so other views box the chosen (`amid_the_world`) and draw marks
  whole.
- A game plays in the worked view; no other is turned to until it stops.
- Split and worked view are per workspace; camera per scene for all. Stored beside older memory, never in place of it, so old and
  new editors read it.
- **Unworked views are raster-lit, one frame in three, and rest once still**; one showing an aspect is lit as the game. Worst
  about 3 ms of card time and 90 to 200 MB each (*What another eye sees* in `interface.md`).

## Holding a game still

A game played here is held and led on (Ctrl+F5, Ctrl+Shift+F5, beside Play, in the palette), only while one plays and none
stands at a mark (`holds_still`, `leads_on_by_a_step`, `stage/holding.rs`).

- **The hold is the stage's, not the game's**: nothing of the game runs and `is_paused` stays false. Sounds are as at a mark, no
  rumble, keys let go, edits wait like a mark's, and nothing is caught up. It goes over to a scene begun while held; stopping or
  playing ends it.
- **A step is one frame holding one fixed step** (`Goes::ByOneStep`), whatever the pace, and is drawn as that step, not between
  two. A game paused by itself takes none. A step asked while regions or ground still come waits for them. A step meeting a mark
  stands there and is held once it has run on. After a step the game is one step ahead of its frames.
- **What is drawn goes on being followed** (`stays_held`), so streaming and fades finish. The view leaves the game's eye by the
  pointer (orbit, pan, wheel, flying); a click chooses. Regions are brought in only for a scene still coming.
- With several at play all are held and each led by a step, as a mark stops all of them.
- **The inspector lists what the chosen entity's script keeps** (`panels/variables.rs`, `script_shows`, cut as a mark's values),
  read only, looked at four times a second, at most `MOST_ROWS` rows. Not at a mark, where the Scripts pane says.
- **While it stands, a strip over the foot of the view goes back through the last of the run** (`rerun.md`); Escape at an
  earlier moment goes back to the run before it would stop the game.

## Several at play

The editor hosts and up to `MOST_WHO_JOIN` join (`together.rs`), by Shift+F5. A script that asks to host or join here is refused,
and the messages name *One more joins the game*.

- **Joiners are stages in this process** (`Guest`, *Staging* in `scene.md`) on the same `Net`, handshake and sockets as another
  machine. It shares device and library and leaves no orphan process. Costs: the world is on the card once a player, all advance
  on the editor's thread, one crash takes the editor.
- **All play what is edited, unsaved** (`stands_as_it_is_edited`), and get every later change and script save. Restart, travel,
  load and standing at a mark take joiners along. Marks stop the scripts of every game here: a joined one runs all the
  scene's scripts itself, hearing no actions but in `leads`. **While one of them stands all do**: the host is held
  (`holds_still`), the others are not led on, so no link's clock runs and none times out. The pane says whose game it is,
  going on and steps act on that one, and whoever stood last is led on after the others (`in_turn`), so a second mark
  met meanwhile is shown next. A joiner takes the host's marks before it plays (`Stage::halts`).
- **Nothing listens beyond loopback** (`Net::on_this_machine`), and only once someone comes, known by key.
- All use one `NetworkChosen`, changeable while playing from the menu over each who joined (`seats.rs`) and in the settings
  of the network: a kind, *Goes dead for a moment* (how long, how often) and *Goes dead now*, which cuts that one's line
  alone for a chosen time under what a link gives up after. The choice is told on the menu and to a reader.
- **One has the keys** (`Together::has_the_keys`), with pads, rumble, sound and reader; others hear all let go. A click gives them
  (not while a game holds the pointer), F4 passes them (no game hears it), Escape returns to the editor; tools then act on the
  host's game, which decides.
- The pane is split among them (`beside_one_another`), host first; keyed one lit as the game, others raster every other frame. A
  line short of room drops figures, never the name. With no person left a joiner plays nobody and is told.
- The same menu gives one who joined a made-up voice; the person's own microphone is off until ticked over the host's view
  (`voices.md`).
- Stop ends all; closing one leaves the rest, saying goodbye over a restored network.
- An agent plays alone or with others who join, in its own process (`mcp.md`).

## The Files pane

Shared with file pickers. A thread checks directory times every half second (missing roots too); hidden entries and symlinks below
a root are skipped; scans bounded by `MOST_LOOKED_AT` and `DEEPEST`.

- **The made clips of a `.clips` folder are files of their own kind** (`Kind::Clip`): opened in the Clips pane on a model of
  the scene that has them, or said why not, and renamed, never moved apart from their model. A rename is one deed over the
  file and every saying of the clip `uses` finds (`who_names_a_clip`), lanes' keys among them; scripts that quote the name are
  told with file and line and left as they are. Where the model has a clip of the name, the row says so and what says the name
  follows all the same.
- **A saying is respelt in the file that writes it.** The open scene's follows in the document; another scene's or a prefab's is
  written on disk in the same deed (`Rewritten`), only the value changed in its text (`respelt_in_text`) and the whole read back
  before it is trusted, so comments, order and spacing stay. A prefab the open scene stands is read anew after the write, undo
  and redo (`follows_what_was_written`). Nothing is renamed where a saying cannot be placed for certain or also means another
  model's clip of the name (`NamedBy`), where a file to write lies in the game alone under a mod (`OfTheGame`), or is open with
  changes not saved, or a changed prefab says the name (`HasChangesNotSaved`).
- A TOML file that says something, is nothing of ours and no scene is a table of data (`Kind::Data`): listed, never placed, not opened.
  A table of words is listed as `Kind::Words`, never placed either.
- **Scripts, tables of words and casts are made where materials are** (`Begun`, `making_files.rs`): named first, written whole,
  never over a file, and each begun so its own reader takes it. A table is always `words/<language>.toml`, offered in the
  language the project is made in (`language_made_in`). A script opens in the Scripts pane; the others are chosen in the pane.
- **Duplicate** (the menu, or Ctrl+D while the list has the keys) puts a copy beside each file under the next free name
  (`Shelves::doubling`, `doubling.rs`), with what moving it would take along. Copies are made off the frame as `.partial` files
  and renamed, all or none, and are no deed to undo. Folders, pack and game files, and tables of words (named by their
  language) are refused with why.
- **Show in the desktop's files** (`shown.rs`) asks `org.freedesktop.FileManager1` off the frame and opens the folder with
  `xdg-open` where nothing answers. It is a field of the bench (`Desktop`), so tests ask no desktop.
- **What is asked of a sound or a picture as it is brought in** (`asset.md`) opens from its menu in the inspector (`tailoring.rs`,
  `inspector/brought.rs`): for each thing that suits it what holds and which file says it. Setting one writes a rule with the file's
  plain name into the `brought.toml` of its folder, one deed, and it is done to the file once the scene is saved, since what is
  brought in reads the disk. Rules for many are written by hand; what is written there meanwhile is taken up by name and field
  (`Rules::taking_what_changed`). Of a pack or out of the project it is only told (`NotAsked`). The rule that names a file
  goes along as it is moved here; moved outside, it is left behind, which the check tells. `brought.toml` itself is not listed.
- One folder as tiles (`panels/files.rs`, `panels/files/tile.rs`), folders first; a folder exists if a listed file lies under it.
  Tiles fill the width in whole four-point steps (`tile_across`); only visible rows drawn; rows instead by `SHOWS_ROWS`. Folder
  tree beside (`Folders`) takes drops. Search lists all folders.
- In a mod's folder the game's files are listed too, dimmed, and told in words as the game's or as changed by the mod
  (`OfTheGame`); their menu offers *Change it whole* and neither moves nor deletes them (`mods.md`).
- Ctrl and Shift select; Delete means files while the list has the keys, else entities.
- **Deletion always asks** (`deleting.rs`, `Dialog::Delete`), naming who names it (project check plus unsaved open scene) and
  cannot be answered before known. Clips made of a model go with it. The open scene, unsaved files and sources outside the project
  are refused.
- **Deleted goes into the desktop trash** (`trash.rs`) with its origin; with no trash possible it stays.
  Its note carries the moment to the nanosecond (`X-Laurus-Moment`), as an inode freed is given again at once on ext4.
- **A deletion is one deed, and undo puts it back** (`Deletion`): all that went in one asking, redo throwing away again. The deed
  shares a record of where each thing lies, which the bench rewrites as it moves them (`Errand`, `does_what_was_undone`), so the
  document never touches the disk and the record goes with the deed. It writes nothing, so it alone leaves the scene saved.
  Nothing is put over what stands at the origin, nor taken from a bin that no longer holds that very thing (`Thrown`); what could
  not come back stays in the trash and is said, and only what did is thrown away again. With no document open there is no undo.
- **A model made of blocks goes with its deed** (`Made`, `made_files.rs`): undoing throws the file into the trash and redoing
  takes it out again, unless it was changed since or another scene, saved or open, names it, when it stays and that is said.
- Drags: tiles give a `Load`; folders and path steps take drops, a drag held `OPENS_AFTER` opens. `KIND_SHOWN` filters.
- A scene tile is the hub's picture (`picture_of_a_scene`). Pictures, models, videos, skies (`Pictured`, `pictured.rs`) and
  materials are shown; others are icons; a broken file keeps its icon and says why (`Unpictured`).
- **No frame waits for a picture**: threads for pictures (`MOST_TEXELS_ACROSS`, `MOST_BYTES_OF_A_PICTURE`) and for models and
  videos (`Portraits`, on the frame's device), newest asked first, visible tiles only.
- A video still is a quarter in (`MOST_SECONDS_PASSED_OVER`), not the black opening, decoded under video caps
  (`LONGEST_WAIT_FOR_A_STILL`), shown SDR, not kept on disk. A sky has its own exposure and is kept as a portrait (`asset.md`).
- Held within `MOST_BYTES_SHOWN` (never evicting last frame's); re-checked every `SECONDS_BEFORE_IT_IS_LOOKED_AT_AGAIN` including
  linked files; old picture stays until the new.
- A model's portrait is kept beside the library (`asset.md`). The drawing thread is waited for on close, so the device is not let
  go under a frame.
- `--picture` waits `LONGEST_WAITED_FOR_PICTURES`.

## Dragging and dropping

Whatever is carried is one `Load` (`dragging.rs`).

- egui carries what starts inside; `Dragging` says what it would do. Surfaces call `Dragging::over` and `Dragging::aims` (`Would`);
  the first to aim in a frame gets the drop; `Dragging::ends` draws.
- The ghost says what letting go does (`Does`) or why not (`Refused`). External files are refused as soon as named (`FilesNamed`,
  `platform.md`; `where_dropped`).
- **Escape gives a drag up and nothing changes; a drop is one deed.**
- View: a file is placed; on a surface a picture is a decal (`decals.md`), on nothing interface; a material is worn
  (`materials.md`); a sky sets `[sky]` `picture` wherever dropped (`sets_the_sky`), and the tree refuses it. A video on a tree row
  is a sheet.
- **The tree marks by shape**: a pencil for what differs from its prefab, a plus for what was added to it.
- Tree: rows take children, their top and bottom quarters siblings; the scene row and empty room the root. Alt+Up and Down move
  among siblings; search results order by id. World place is kept, Shift keeps the written place. A cycle is refused. Held rows
  open (`OPENS_AFTER`), list scrolls (`POINTS_A_SECOND_IT_SCROLLS`).
- Inspector fields take files of their kind (`names_a_file`) and refuse others; fonts only there (`stands_in_a_scene`); entity
  fields and Parent take one entity.
- Files pane: moving a file renames every reference in the document in one deed, undo moves back (`Shelves::moving`,
  `does_what_was_undone`). References are found by `replaces_in`, the one walk over the fields of parts, lanes' keys among
  them. Refused where another scene, script, table of data or `project.toml` names it, it is placed or painted unsaved,
  unsaved `brought.toml` rules touch it, the moved file or one within a moved folder is open with changes not saved, a Slang
  text open with changes not saved would have an import respelt on disk or in its tab (`HasChangesNotSaved`, or `ImportedBy`
  where its unsaved words cannot be respelt), the name is taken, into itself, or the open scene. Slang texts that import it and
  exact `brought.toml` rules above it (`asset.md`) are rewritten on disk in the same deed (`Rewritten`, `Held`, `materials.md`),
  creating a destination `brought.toml` or deleting an emptied source and leaving an unreadable one alone: a write that fails
  moves the file and earlier texts back, and undo or redo is never refused, deleting any file the deed made, leaving one
  written by something else since as it is, and warning when a rewritten text is open with changes not saved. An open tab
  follows its file as after any write. Entities dropped become a prefab (*The document*).
- A pack dragged onto *In the project* is added.

### Files from another program

Taken by view, tree, Files pane and file fields (`bringing.rs`).

- **egui is not told of them**: it gets no position and a fake pointer would light everything. `Carried` holds the points;
  `is_under`.
- Over the view the renderer is asked each frame and a ring shows the spot; at drop the pixel is asked once, so a slow copy lands
  where dropped.
- A file the scene can already name stays; others are copied by kind (`models/`, `sounds/`, etc.): same bytes reused, other bytes
  numbered, never overwritten.
- A model with linked files gets its own folder; a link leading outside, by symlink too, refuses it.
- **A material brings what it names** (`Gathering`): pictures, fonts and the like, and the materials it is made after with
  theirs, `MOST_MADE_AFTER` deep and a ring taken once, each to the folder of its kind.
  - A name is looked for in the project the dropped one lies in (`Opened::around`), then in the folder of the material that
    says it and those above, up to that project's folder, or with no project `MOST_FOLDERS_UP_WITHOUT_A_PROJECT` above the
    dropped one. Only a plain file that lies, links followed, within the folder looked from is taken, and no absolute name or
    one with `..` is looked for.
  - A name this project already finds with the same bytes stays. Any other is written into the material as it is called here
    (`MaterialFile::renamed`); a material whose names do not change is copied byte for byte.
  - Code, scenes and clips are left behind. What did not come and is not found here is said by name in one message, and the
    material comes all the same.
  - Every file is chosen before any is written, so it is one bringing, the dropped document last.
- `NotTaken`: folders, symlinks, unknown kinds, foreign scenes, new files without a project or in exports.
- One thread (`Bringer`) copies via `write_through`, document last. Failure or abandonment removes what it wrote and only empty
  folders it made (`Missing`).
- Undo removes the entity, not the file.

## Shaping a terrain

The Shape tool on a chosen terrain, or one under a chosen `ground` or `strewn` (`shaping.rs`, `panels/shaping.rs`; `terrain.md`).

- Brushes raise, lower, smooth, flatten, set, terrace, roughen, wear, ramp, stamp, paint, unpaint, pierce, mend; Ctrl reverses
  (roughen and stamp take away), Shift smooths. Pen pressure is strength or size (`ByPressing`, `AtHand`, since egui knows no pen);
  its eraser reverses. Keys without pointer: `editor-aloud.md`. Digits choose them, Shift with a digit the later shapes of land.
- A brush that shapes heights shows its own numbers in the bar and one limit (off) by height and slope. The stamp's picture is
  `Stamping` on the bench: read once until the file changes, and `Cannot` says when it is none, too large or broken.
- **The pointer meets the ground itself** (`Ground::met_by`), answered same frame, testable without a window.
- A stroke is one deed, Escape takes it back, external writes wait. Raising goes by brush width per second.
- A cover or plant without `painted` gets one with the first stroke in the same deed. **It begins black when the stroke paints and
  white when it unpaints**, since without a picture it is everywhere.
- Holes: the ring pierces at once (`Sculpt::Pierce`, `Sculpt::Mend`), Strength and Softness greyed; the first makes `holes` in the
  same deed.
- `Cannot` says why in the bar; a click still chooses.

## Drawing rooms

The Rooms tool draws, stretches and cuts blocks (`panels/rooms.rs`, `rooms/`): `rooms.md`. A tool that asks what lies under a press
waits for the answer (`Why::Drawing`) before it begins.

## Painting tiles

The Shape tool on a tilemap (`tiling.rs`, `panels/tiling.rs`; `2d.md`).

- `Lay` tools: pencil, eraser, rectangle, bucket, picker; Ctrl erases; Alt-click picks, Alt-drag pans.
- A `Stamp` is up to `MOST_ACROSS_A_STAMP` a side, keeps empty cells, repeats without overlap, and paints every crossed cell.
  `[`, `]` and `M`, or their buttons, turn and mirror it as a whole (`Turn`), not while a kind is the brush. The picker takes
  cells as they lie; the palette shows the sheet.
- The bucket fills alike touching tiles and never grows the map.
- **On a grid of no squares** (*Tiles that are no squares* in `2d.md`) lines, fills and growth are the `Weave`'s, what is under the
  brush is outlined by its cells (`Footprint`), stamps only mirror (`Turn::is_for`), and keys go along the grid's own axes, right a
  column and down a row. A stamp remembers the cell it `begins` at, so one of staggered rows keeps its shape wherever it is laid;
  a rectangle repeats it by the map's rows and columns.
- A `Brush` may be a kind of tile (*Kinds of tile* in `2d.md`), filling alike by kind. Kinds are made and marked in
  `panels/tiling/kinds.rs`; feels in `panels/tiling/feels.rs` (`Marks::Feels`), one drag one deed. **Feel text that makes no sense
  is said and no click touches it**; a gone kind's name is passed over. Renaming or removing a kind keeps feels in the same deed
  (`Says::followed_by`), or writes neither and says why.
- The pointer meets the tilemap's plane (`cell_under`); a stroke keeps its starting standing, so growth up or left does not lag.
- A stroke writes `tiles` and place under one `Hand`; rectangle restarts each frame from the stroke's start; picker writes
  nothing.
- **The palette is in the brush bar** (`TILE_SHOWN`, `SHARE_OF_THE_VIEW_A_PALETTE_TAKES`), wanted only with the tool. Its pictures
  are read from the tileset file (`MOST_TEXELS_ACROSS_A_SET`), not back from the renderer's compressed copy.
- `Cannot`: unreadable, over `MOST_TILES`, not yet standing.
- `--shapes pencil|erase|rectangle|fill|pick` with `--selects` holds a tool for `--picture`.

## The panels

- A part's band has a menu (*Copy part*, *Paste part*, *Put back as made*); a file field's *Choose a file* and the Files pane's
  menu offer *Replace in the scene…*.
- **The inspector knows no part by name** but file-naming fields (`names_a_file`), band icons (`of_part`), worn materials and
  `Moves`; it is drawn from the `Registry`'s `Field`s and `Kind`s, so a game's parts edit alike. Script-declared values are shown
  dimmed (`Offered`), undeclared ones in warning. Multi-selection shows shared fields. Effects: `effects.md`.
- `Kind::Files` and `Kind::Entities` are a row each plus an empty one (`inspector/any_of.rs`).
- A field a style gives is shown dimmed with a button to the style (`worn.rs`, `Styles::worn`, one wearer only); a change is said
  by the wearer and a button returns it.
- **A key field shows what it says** in the view's language, warning if missing. Scripts egui cannot write are inked by the game's
  fonts (`Stage::inks`, `Speaking`). Where the entity's `words.marked` is on, the preview and the keys offered while typing strip
  marks (`Speech::says_without_marks`) in letters and inked pictures alike; unmarked words, hints and panel names stay as written.
  Keys are offered while typing (`panels/spoken.rs`, `is_a_key`).
- The view's language (Display) is the bench's, changes no setting; missing keys are said (`Tells`); made-up languages follow
  (`interface.md`). A table is not a scene (`is_a_table_of_words`).
- Sound and video fields say which languages lie beside (`OfAVoice`, `Files::voices_of`), worked out off the frame. *Voices* sets
  what is heard; the Timeline lays cues by it (`cutscenes.md`).
- **In play, what the game made stands beside the scene** (`Beside`) with Keep, never automatic; keeping is a deed that does not
  change the game. Only the chosen is read (`held_in_the_game`), made things a slice a frame.
- **A place is kept as authored** (`Place`, not `Standing`), tidied; not alone under a parent the game changed, nor where the
  parent is missing or a joint holds it.
- Things made without id (`MadeInTheGame`) exclude place-less or self-expiring ones (`goes_after`). Looking gives no ids in the
  game's world, or it would run differently; the editor tags them (`told_apart_by`). Once kept, not listed again.
- Motion previews under its part with `Preview`, writes nothing, ends on new selection; `MARKS_THIS_MOMENT` sets a mark in one
  deed.
- Particles play only while chosen (`lets_particles_go`, `particles.md`).
- Parts: fields in `part!` groups (`scene.md`), folded ones open where set; Place and sky first (`COME_FIRST`). Set labels `TEXT`,
  unset `QUIET`, with reset. Two fixed columns; row actions at the end; ranges filled (`number_between`), typing may exceed the
  usual.
- Multiline text (`lines`) in code face; Shift+Enter breaks only where `may_be_of_lines`.
- A colour field is one control opening the picker.
- **The picker is the editor's own** (`picker.rs`, `colour.rs`), since egui's stops at BT.709: HSV of the working primaries on the
  sRGB curve, so every point is a valid colour and none is missing (a perceptual space would not). BT.709 and display limits are
  lines (`Around`'s `display`). Opening or reading changes no digit; drags keep four. A drag is one deed; first Escape takes it
  back, the next closes.
- A text is taken when finished, not per letter, or each letter would make the stage look for files.
- The Costs pane shows device pass times as measured (`Costs`, `Around`'s `timed`, `culled`), averaged, `other eyes` together.
  Rays per pixel (`Cast`, `render.md`) are counted only while shown. `--picture` films frames first.
- The Profiler pane lists late frames and saves a recording (`profiling.md`).
- The `Graph` pane reads the renderer's `Account` only while seen. A clicked picture is peeked in the view (`peeks_at`, `Spot`),
  warned where no longer written; buffers and dropped ones show nothing.
- **Findings** (`panels/findings.rs`): from *Check project*, *What names it*, delete dialog; in no workspace. `Uses::of`
  (`scene.md`) on a thread only while asked (`checking.rs`), over saved files, redone on change (`AsItStands`). Nothing there
  deletes or mends.
- **What git says of the project is the Git pane** (`git.md`); changed files are marked by letter.
- **A changed scene is listed by entity and field** (`panels/difference.rs`), *As a scene* first: entities by name, id and the
  tree's icon, fields by the inspector's labels and words (`label_of`, `after_a_number`), before and after. An entity of more
  than `MOST_ROWS_UNFOLDED_UNASKED` lines is folded; `MOST_ENTITIES_SHOWN` and `MOST_ROWS_SHOWN_OF_ONE` bound it, saying how
  many are left out. A press chooses the entity only where the file is the open scene, since another's ids are its own.
- Errors and logs go to messages (`log.rs`, `panels/messages.rs`), one that knows its script's line with a button there (`Spot`); only a failed window or renderer ends the editor.
- An editor crash is written to `crashes/laurus-editor` (`scene.md`, *Crashes*) and said at next start, no dialog.
- **Tests** (`panels/tests.rs`): the project's own, from *Run tests*; in no workspace, played by `testing.rs` off the
  frame (`game-tests.md`).
- **Tools** (`panels/tools.rs`): the project's own scripts that change the scene, each in the palette and the Edit menu; in no
  workspace (`tools.md`).

- **The tree's search** matches id, name, part, name known as, and the files an entity names in any file field
  (`files_named_in`), each by part and regardless of case; a row found by a file says which. Ctrl+Enter in the field, or the
  button beside it, chooses all found as one change of the choice.

## The Scripts pane

`Writing` over `Scripts` on the bench, right of the view. `opens_a_script` finds scripts beside the scene, in the project or
sources, never outside (`script_at`).

- Takes room only while open (`is_open`, `WhereWritten::settles`); under `LEAST_FOR_BOTH` it is a view tab, kept stored as beside.
  Reference goes under the text below `NARROWEST_FOR_BOTH_ACROSS`.
- A script is a `Tab` with its own undo, not a document deed; over `MOST_BYTES` refused. Ctrl+S saves the script while typed in
  (`write_whole`); closing or leaving asks about unsaved ones (`ScriptsUnsaved`).
- **The editor reloads nothing**: the stage follows the file (*Files* in `script.md`).
- All knowledge comes from `Scripting` through `laurus-script` (no rhai types), lexed once per change (`Lexed`, `Read`).
- Completions (`offered`, shared with the console, `making.md`). Functions of used files count (`functions_reached`, `Reached` as
  in `script.md`, `MOST_TAKEN`; own, then first file, by arity); unsaved tabs count. Dot calls: functions using `this`
  (`is_of_what_it_is_called_on`, `function_called_on_what_is_before`) and engine verbs (`verbs_by_a_dot`) rank as a play would
  resolve; unknown receivers get verbs only after a letter.
- Pack scripts are read only; *Copy into the project* (`copied_into`).
- Files are followed on a thread (`Shelf`). An unedited tab takes new text as an undoable step; an edited one keeps the typing and
  warns; a gone file is unsaved; reads begun before a save are ignored (`hears_of_its_file`).
- Hints (`hint_at`), hover (`told_at`).
- Faults are found without running, after `WAITS`, on a thread above `LARGE` (`Checking`), answer dropped if text moved; missing
  `use` (`Lacking`).
- Running-game faults (`Flaw`) are placed by the saved text, carried to the typed, kept until save or replay.
- F12 or Ctrl+click goes to definitions (`goes_from`).
- Ctrl+G asks `line` or `line:column` (`place_of`); past the end is the last line.
- **The bracket that belongs to the one beside the caret is marked** (`scripts/brackets.rs`), found among tokens, so none in a
  string or comment counts; one with no other is underlined as wrong. Ctrl+Shift+\ goes to it.
- **Scripts of the project that are not open are read too** (`Elsewhere`, `scripts/elsewhere.rs`), on a thread, as they change
  on disk. One that does not read is listed under the messages and marked in the Files pane with line and why.
- **Words are sought as `Words` says** (`scripts/finding.rs`): no regular expressions, case ignored and parts of words found
  unless *Match case* or *Whole word*. Ctrl+F finds, Ctrl+H adds *Replace with*. *Replace* goes to a match first and then
  changes the chosen one; *Replace all* is one step of undo. Both go through the tab, so marks follow. Pack tabs are only searched.
- **Search in scripts** (Ctrl+Shift+F, `panels/scripts/everywhere.rs`, `Across`) lies under the text of the pane. It is over the
  project's folder, or the scene's where there is no project, never the person's `sources`, and over what the Files pane lists
  there. Open tabs are searched as they stand. A thread per asking, given up as words, tabs or files change, bounded by
  `Bounds`, and says where it stopped. A pack's files are shown and never replaced in.
- **Replace in all asks first** (`Dialog::ReplaceInAll`). Open tabs change in the tab, unsaved; other files are written whole and
  cannot be undone, one changed on disk since it was searched (`ToReplace`) or wanting a lock is left alone and named.
- Slang material text is a tab too (`Tongue`, `materials.md`); its vocabulary table (`scripts/slang.rs`) is hand-written and held
  by test; compiler faults on a thread; no marks.
- **A Slang text has argument hints and F12 / Ctrl+click** by an outline made of its tokens alone (`scripts/slang/outline.rs`,
  no parser or compiler; what it cannot make out it leaves out). `scripts/slang/names.rs` looks in the text, then in what it
  imports and what that imports, nearest first, the table last. Imports are followed by the shelf that reads rhai's used
  files, open tabs before the disk. A field is gone to through a value of `Properties` alone; an engine name goes nowhere,
  as the Slang reference cannot be opened at a word.

## Marks and standing still

Lines marked here stop a game played here (*Standing still at a mark* in `script.md`), pack scripts too.

- Margin click or F9 marks the line or the next runnable in its function. A condition (Shift+F9) counts only once left or Enter, so
  no half condition stops the game.
- **A mark follows its line** by a diff (`lines_led`), and to the text the game runs (`text_played_of`).
- Marks are per person, in `editor.toml`, never in the project.
- **Every mark is listed** under the tabs while there is one (`panels/scripts/marked.rs`, `scripts/every_mark.rs`), by file
  and line: folded at first, a press opens it there, Delete or the cross lets one go, `LETS_ALL_MARKS_GO` all. One whose
  file is gone or whose line runs nothing is dim and says so.
- **A value is typed anew in the standing pane** (Enter or a click on it), set by Enter or leaving the field, left by
  Escape; what is not of its kind is refused in words. Its ask goes before any other of the frame.
- Stopped (`Stood`, `panels/scripts/standing.rs`): focus stays, so values can be watched. The game gives the keys back and regains
  them; its wishes (scene, save) wait. F10, F11, Shift+F11, Escape, Stop; commands in `HELD`.

## The settings of a project

*Project settings* is one dialogue over `project.toml` (`OfTheProject`, `project_settings.rs`): every setting that has no
other place, in groups under short headings, then language, voices and keys, scrolling as one and following the focus.

- **Every field of `Project` has a row or is said elsewhere** (`opens`, `packs`), held by
  `every_field_of_a_project_is_said_here_or_elsewhere`. A field left unsaid reads as what the engine does then and can be made
  unsaid again. A group whose effect waits says until when.
- **A row is judged by the engine's own check** (`seen_as_an_icon`, `may_be_shipped`, `SoundGroups`, `Release::read` and
  their like), never a second one, said under it, and Save waits until it is mended, but
  not for what was wrong in the file already and is left as it was. A file is judged again only once it or
  its name changes, since a program is read whole.
- **Save writes only what the dialogue changed** (`takes_what_differs`), into the file as it lies then, and nothing where
  that changes nothing.

## The keys of a project

- Settings edit every action's `bindings` (`OfTheProject`); shared keys in warning.
- **`laurus-input` reads and writes them, never the editor** (`Making`, `making_of`), only differences from the engine.
- A binding for nothing asked makes a play drop all project keys, so it is said, with removal.
- A listened key reaches neither editor nor game. `project.toml` is written by Save only, no scene deed (packs are);
  `reload_bindings` same frame.

## The language of a project

- Language and a font per script (`Lettering`, `scripts_written_in`); project values nobody has are shown as written, in warning.
  Subtitle font too (`video.md`). Saved as keys are and spoken at once.
- **Voices** (`listed_voices`) lists what `project.toml` says in `voices`, one not known said so as an export warns of it.
  Saved changes are a deed of their own (`lists_voices`), so one undo takes them back and nothing else of the settings.

## Packs

- The pane (`panels/packs.rs`) lists the project's used, kept, then the library's, unless same-named.
- **Adding and removing are deeds** (`uses_packs`), written to `project.toml` and laid the same frame
  (`take_the_packs_if_changed`), since stage and export read it. Undo keeps the file; a removed pack's models stay until reopen
  (*Files written again* in `scene.md`).
- A pack that cannot be linked is copied by the bringing thread (`begins_a_pack`), a deed once done.
- A pack without a picture shows four of its models or pictures, never stored in it.
- The Files pane lists pack contents where read.

## Free assets

`panels/free.rs` over Poly Haven and ambientCG (`fetch.md`), drawn as Files tiles (`Tile`).

## Graphs of motion

The Motion pane (`panels/motion.rs`) edits the model's graph.

- It shows the document, never the world (`Chart`, `graphing.rs`, no egui). Graphs within graphs open by double click (`Opened`,
  `path_to`).
- **Every edit is one deed** via `graphing.rs`; renames carry ways; a way naming none is from any state; a drag is one deed; names
  checked as typed (`Misnamed`).
- Box places are the state's `x` and `y`, gridded until moved. The canvas follows resize (`READABLE_ZOOM`, `MOST_FITTED_ZOOM`)
  until the person zooms.
- Conditions are checked as typed (`fault_in`) and written only once they read, as `Condition` writes them.
- A space is its plane or line with runtime triangles (`triangles_between`). A repertoire says its choice and costs
  (`panels/motion/matched.rs`, `motion.md`).
- Try sets values without touching the scene (`tries_on`, `Stage::tries`, `GoesOnAlone`), restored when stopped. In play the pane
  is live (`graph_of`).
- **No node-graph crate**: those draw data-flow pins, not conditioned states, with their own look, tied to one egui.
- One canvas for states (`panels/canvas.rs`: `Boxed`, `Line`, `Words`, `Asked`, never touching the document), shared with Mind,
  rows in `panels/canvas/side.rs`. Socket nodes (`panels/canvas/wired.rs`) share the one `Canvas` (materials, effects; *On the
  canvas* in `materials.md` and `effects.md`; stories, `story.md`) and one search for what to add (`panels/canvas/adding.rs`);
  words are dropped rather than cut.

## Graphs of minds

The Mind pane (`panels/mind.rs`, `minds.md`), on the motion canvas.

- Shows the document (`Chart`, `minding.rs`): `intent` boxes, `turn` arrows, `then` arrows (edited at their state, not alone).
- **Every edit is one deed**; renames follow turns, `then`s and `mind`; a walker without a mind gets one with a start state in one
  deed.
- Live in play (`Stage::mind_of`). Tried by hand (`Tried`) through the same `States` as a game, touching neither scene nor world.
- Senses are drawn in the view (`panels/senses.rs`, `senses.rs`).

## The nodes of a story

The Story pane (`panels/story.rs`): *In the editor* in `story.md`.

## The timeline of a cutscene

`panels/timeline.rs` (`cutscenes.md`); ruler and zoom shared with the profiler (`Scale`, `along.rs`).

## Clips made of others

`panels/clips.rs`: *The Clips pane* and *Posing in the view* in `motion.md`.

## Without a pointer or without sight

Every pane goes by keys and screen reader (`editor-aloud.md`); a new pane names its rows and painted things and gives keys, or a
test fails.

## Testing and looking

- `editor/tests.rs` drives the whole editor through `oversees` with events and a stage, no window.
- **A test gets its device through `a_device`**, none where `LAURUS_GPU` is `skip`: `let Some(mut driven) = Driven::new("name")
  else { return };`. `no_test_of_the_editor_opens_a_device_but_through_the_one_that_asks_for_skip`.
- `Face` keeps drawn words (`said`, `cut_short`); `editor/tests/looks.rs` holds the look at every window and scale.
- `laurus-editor <scene> --picture file.png [--size WxH] [--scale n] [--selects entity] [--shapes brush] [--pane name] [--peeks
  pass.picture] [--picks part.colour] [--script file.rhai] [--plays] [--joined count] [--project] [--hub] [--crashed] [--pad name]
  [--language code] [--voices code] [--workspace name] [--views count] [--finds text]` draws it to a file (`stopped_before`,
  `recalling` reads the memory, never writes). Every change to its look is checked this way.
- A picture follows an opening as the window does (`take_what_to_open`): the scene gets an `OnStage` of its own, which
  settles before the next `Does` is heard; one that does not open fails the command and writes nothing.
- States no flag names are reached by `Does`, in order, in picture pixels: `--clicks`, `--holds`, `--points`, `--menus`,
  `--carries file@X,Y`, `--drops`, `--presses Control+KeyS`, `--types`. They really act (*Save* writes), so save on a copy. The
  renderer is not asked what lies under, so drops land on the ground.
