---
paths:
  - "crates/laurus-editor/**"
---

# The editor

`laurus-editor [scene]` is a binary over `laurus-runtime`, an `Overseer` of a `Session` (`scene.md`):
every frame it is told what happened and what is on the stage, draws itself, and says where the world
goes in the window, which events the world hears and where the eye stands.

## The document

- **The `Document` is the scene being edited**: a `Scene` as written, unfolded from its prefabs, and
  nothing of the world it is shown in. Panels change it alone; what changed is taken once a frame
  (`take_what_changed`) and handed to `Stage::change`, so there is one way from an edit to the picture
  and the world can never hold what the file would not.
- **Every change goes through `edit`**, which remembers what each entity it touches was, and makes a
  `Deed` of the difference: the entities' written forms before and after, by stable id. Undo puts the
  one back, redo the other, so a new kind of edit needs no code of its own for either, and an edit
  that changed nothing leaves no deed. Deeds are bounded in number and in the entities they hold.
- **One gesture is one deed.** An edit carries a `Hand`, and deeds of the same hand and name run
  together. The hand changes with each press of a button, Tab and Enter (`another_gesture`), so a
  drag, a colour being picked or a name being typed is undone whole. A drag given up with Escape is
  taken back and leaves neither an undo nor a redo.
- **Unsaved is a comparison, not a flag**: the number of the deed now last against the one last when
  it was saved, so undoing back to the saved state is saved again.
- **Places are written tidied**: what a drag did not change keeps its digits exactly, and what it did
  is rounded to a tenth of a millimetre and a thousandth of a degree.
- **What is copied is scene text**, folded as a file is, with what hung from something left behind
  standing where it stood. Pasting reads it as a scene is read and gives each entity an id that is
  free, as duplicating does (`takes_in`), so a piece of a scene can come from a file or a message.
- What is saved is folded back into its prefabs by the runtime's `PrefabFiles`, the same that opened it.
- **What another program writes to the scene or its prefabs is taken up as a deed** (`follows_its_files`), a
  field at a time beside what is not saved here, so neither is lost and it can be undone
  (`what_is_written_elsewhere_is_taken_up_beside_what_is_not_saved_and_can_be_undone`). The editor's own
  saves are known by a digest of the file.
- **Work not saved outlives the editor** (`Unsaved`): ten seconds after a change the scene as it would be
  saved is written to `unsaved/` among the person's settings, on a thread of its own, and goes when it is
  saved or lost on purpose. What is still there as a scene is opened is offered, and taking it up is a
  deed like any other, so it can be undone
  (`work_that_was_not_saved_when_the_editor_stopped_is_offered_again`).
- **Opening another scene or project is a new stage in the same window** (`take_what_to_open`). The
  project is the one the scene stands in, never a state of the editor's own (`scene.md`).
- **What the editor remembers is `editor.toml` among the person's settings** (`Memory`), text with a
  header and steps: what was opened, where one stood in each scene, and the panes (`layout.rs`, written as
  what stands across, down and in tabs). A layout that lacks a pane or has one twice is passed over. It is
  written as a scene is left and when Settings closes, since a write waits for the disk. With nothing named it
  opens the scene last open, and a project opens the scene of it last open here. One that cannot be read is said and then left as it is, not written over, and an
  editor without a window (`--picture`) keeps nothing (`remembering`).

## Settings

- Edit opens Settings, as does Ctrl+comma. General remembers the interface scale, whether to
  restore the camera and whether to show frame time and GPU usage. Viewport adjusts tracing
  while editing. Audio adjusts play mode volume without changing what the game stores.
  Controls sets the fly and orbit cameras and the four tool shortcuts. Assigning a letter
  already taken exchanges the two tools. The toolbar reads the same keys as the shortcuts.
- Game pages share the player's declarations and act on the open stage. Fullscreen is for
  the game window. The editor keeps its own window, scale and viewport preferences.
  Escape leaves capture first, then the window. Play keys wait while Settings is open
  (`settings_take_the_shortcut_and_keep_the_game_keys_until_closed`).

## Drawing

- **egui is handed events and gives back triangles** (`Face`); the renderer lays them over the world
  through its `Overlay` (`render.md`), so the panels and the viewport are one picture, encoded once for
  the display (`color.md`). Points become pixels there and nowhere else.
- **A shortcut follows the letter a key types**, a digit or a named key its place on the board
  (`a_shortcut_follows_the_letter_and_not_the_place_on_the_board`).
- **A sheet of glyphs that changes in part is put whole**, from a copy kept beside it: it happens only
  while new glyphs appear.
- The dark surfaces, blue accent, type and spacing live in `look.rs`. Words are in Inter, the same file
  games have (`INTER`), and what lines up in columns in JetBrains Mono; egui's own fonts stand behind them
  for a glyph they lack. Body text keeps at least 4.5:1
  contrast (`text_has_enough_contrast_on_every_surface_it_is_drawn_on`). Icons are drawn in points
  in `glyph.rs`, whose test fails on a glyph the fonts lack.
- A fresh dock takes its proportions from the first frame in points. The display scale is given
  to egui as the native pixels per point (`the_first_frame_lays_out_the_same_panes_at_every_display_scale`).
  Saved proportions take precedence.
- **A reflectance is shown in the display's primaries and kept in the working ones** (`colour.rs`).

## The viewport

- **What it asks of the renderer comes back a frame or more later**: a click on no mark asks what is
  seen at that pixel and keeps asking until it is answered, and a file dropped waits the same way to
  learn where the surface is.
- **The world hears nothing unless one flies or plays.** Holding the right button in the view flies
  (`Walk`, as in a game without a person); keys held as that ends are let go for the world, or it would
  walk on alone (`keys_reach_the_world_only_while_one_flies_through_it`).
- **Playing**: F5 plays and stops. Escape first gives the pointer back, so the panels can be used while
  it plays, then stops. The eye is put back where it stood. The document can be edited meanwhile; the
  world that plays does not change until it is played again.
- **Handles are arithmetic over a `Camera` and two points of the screen** (`handles.rs`), with no state
  and no egui but its points, so they are tested without a window. What is dragged starts each frame
  from where everything stood when it was gripped, never from the last frame, so nothing drifts. A ring
  seen nearly from its edge turns by the length of the drag, since the plane it lies in cannot be met.
- **What is chosen is outlined with all that hangs from it** (`PointedOut`), each by its own line; while a game
  plays nothing is. A mark says where in the world it stands by the rectangle it is cut to
  (`stands_in_the_world`), which is what tells its piece from the rest of a panel, and is dim behind a
  wall; half a metre is forgiven it, or a lamp would be hidden by its own shade.
- **What is dragged is dragged from where it is seen**, the stage's standing and not the document's, since
  what hangs from a joint stands where the motion has it
  (`what_hangs_from_a_joint_is_dragged_from_where_it_is_seen`). What a joint holds itself has no handles:
  its place would be written over.
- **Lists that follow the document are made again when its `revision` changes**, never each frame, and
  not while something is dragged. Where a mark stands is asked of the stage. At most `MOST_MARKS` are
  marked, and rows of a list are drawn only where they are seen.

## The panels

- **The inspector knows no part by name** but for which kind of file its `file` names and what `Moves`
  knows of a model, its clips and joints, which are offered by name: it is drawn from the `Registry`'s `Field`s and their `Kind`s, so a part a game declares is edited like any other. What
  a part holds beyond its fields, as a script's variables, is drawn by the kind of the value. What the script
  itself declares and the scene leaves to it is there too, dimmed, as the script has it (`Offered`), and
  what the scene says that no script of it declares is amber. With
  several entities chosen it shows what they share and changes all of them; a label turns amber where
  they differ.
- **A motion is played where it stands** under its part, without a game: `Preview` is the editor's alone,
  is not written to the document, and is over when something else is chosen
  (`a_motion_is_seen_at_any_moment_without_a_word_of_the_scene_changing`).
- **A text is taken when it is finished**, not letter by letter, or each letter of a file's name would
  send the stage looking for it.
- Errors of a panel, and whatever is logged, go to the messages pane (`log.rs`); only a window or a
  renderer that failed ends the editor.

## Testing and looking

- `editor/tests.rs` drives the whole editor through `oversees` with platform events and a stage, and no
  window: clicks, drags, shortcuts, playing, what is asked before unsaved work is lost.
- `laurus-editor <scene> --picture file.png [--size WxH] [--selects entity]` draws it into a file.
  Every change to how it looks is looked at this way.
