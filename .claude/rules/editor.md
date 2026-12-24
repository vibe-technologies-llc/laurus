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
- **Many deeds are gathered into one** by `as_one`, for what does several things at one word: it is undone and done again
  whole (`many_deeds_gathered_are_undone_and_done_again_as_one`), and where one of them is refused all are taken back, with
  what could be done again left as it was
  (`deeds_gathered_are_all_taken_back_when_one_is_refused_and_none_is_left_of_nothing`). It is what an agent's changes go
  through (`mcp.md`).
- **Unsaved is a comparison, not a flag**: the number of the deed now last against the one last when
  it was saved, so undoing back to the saved state is saved again.
- **Places are written tidied**: what a drag did not change keeps its digits exactly, and what it did
  is rounded to a tenth of a millimetre and a thousandth of a degree.
- **What is copied is scene text**, folded as a file is, with what hung from something left behind
  standing where it stood. Pasting reads it as a scene is read and gives each entity an id that is
  free, as duplicating does (`takes_in`), so a piece of a scene can come from a file or a message.
- **Where a thing is put among its siblings is said by `Among`** (`among.rs`): by its id, right before or after one, or last. A
  deed that hangs, places or adds takes it along, so it is one undo, and several moved at once keep the order they stood in.
  A copy, a duplicate, a prefab made and the one that stands in for what it was made of, and an entity given another id keep
  the order there was: only a group that had one is written again, and only where the new ids would break it
  (`another_id_leaves_every_row_where_it_stood`,
  `what_is_copied_or_duplicated_keeps_its_order_and_stands_beside_what_it_was_made_of`,
  `a_prefab_keeps_the_order_it_was_made_with_and_stands_where_what_it_took_stood`). A panel added is last.
- **A panel put beside another takes its `rank`** (`ranks_among`), or loses its own where that has none, and comes before or after it by the
  order the same deed gives, since a `rank` comes before any order (`interface.md`). So it stands on the screen where it was put in the
  tree, by a drag, a step (`ranks_of_a_step`), adding it or an agent's `before` and `after`, and nothing else is written
  (`a_panel_with_a_rank_stands_on_the_screen_where_it_is_put_in_the_tree`,
  `a_step_past_a_panel_with_a_rank_passes_it_on_the_screen_too`). Put last it takes that of the last on the screen. Where the two disagree, a drop
  where the tree already shows it still counts (`a_panel_a_rank_keeps_from_where_the_tree_shows_it_is_not_there_already`). What is hung
  without a word of beside what, dropped onto another or by an agent, takes the `rank` of the panel the tree shows it right after, or
  before the first, and keeps its own where no panel is
  (`hangs_by_its_id`, `a_panel_dropped_onto_another_stands_on_the_screen_where_the_tree_shows_it`).
- **An entity is given another id in one deed with every place that names it** (`Calling`): what is inside it and
  hangs from it, changes waiting in `Strays`, fields of `Kind::Entity`, and texts a part keeps beyond its fields, as
  a script's variables. A name is written again only where it would no longer find the entity, and as it was
  said, whole or from inside the prefab
  (`every_place_that_names_an_entity_follows_it_to_another_id_and_comes_back_at_once`). What may not be given says
  why under the row it is typed in (`Unfit`), the id that would make another entity's words find the wrong one
  among them. What is chosen or unfolded follows, through undo too (`called_anew`).
- **The text of scripts is the person's**: a line that would still find the entity by its old id is told in the
  messages with its file and line, for what carries the script (`StillSaid`), and is not touched. Quotes are read by
  `laurus-script` (`quoted_in`), which knows the language.
- **A scene is saved with what its entities were once called** (`called_anew`, `scene.md`), for players' saves, and nobody is asked:
  as it lies on the disk and then every rename since, of what lay there (`CalledAnew::and_since`). One of an entity made since is none, and neither is a rename undone or made back
  before the save; one made back after it is a line more, since a save from between has the other name
  (`a_scene_says_what_was_called_anew_once_it_is_saved_and_nothing_of_what_was_never_on_disk`). The lines are with the document from the rename on, so
  a game played from what is edited, and work taken up again, have them too
  (`what_is_played_before_it_is_saved_and_what_is_kept_of_it_say_what_was_called_anew_too`). Past `MOST_CALLED_ANEW` the oldest go.
- **An id that changed is followed into other scenes once the scene is saved, and only when the person says so** (`Following`,
  `following.rs`). A document keeps what was called anew since it was last saved (`called_since_it_was_saved`): a rename undone, or
  made back, is not among it. As the scene is saved, what else says the old id is worked out from the file as it lay on the disk: every
  scene of the project that places this one, or places one that does, however deep
  (`an_id_that_changes_is_followed_into_every_scene_that_places_it_however_deep`). Saved games need none of it: they find who is meant as they are loaded
  (`a_game_saved_before_an_id_changed_goes_on_with_what_it_did_to_the_one_called_so`). The scene itself is written at once and a dialog
  (`NamedElsewhere`) names each file, how many of its lines change and whether its own layout or comments go; *Rename there too*
  writes them, *Leave them* writes nothing, and what waited for the save waits for the answer
  (`what_waited_for_the_save_waits_for_the_answer_and_what_is_left_is_not_written`). A name is followed where it is meant and as it was said, by the
  same `Calling` as within a scene, one of an entity the scene took out included (`Told::lacks`).
- **What does not read cleanly is never touched, and nothing is guessed.** A file that does not read, that says something of
  the new id already, or in which another would be found by it, stays as it is and the dialog says why, and so does every scene that places it.
  Each is read again right before it is written and left where something else wrote it meanwhile, and goes through a temporary
  file, a sync and a rename (`what_cannot_be_told_apart_or_was_written_meanwhile_stays_as_it_is`). Packs are never written, *Save as* follows nothing,
  and the scripts of other scenes keep what they say.
- **A prefab made of entities stands in for them** (`stands_in`, `standing_in.rs`): the file is written
  (`prefab_of`), then one deed takes them out and places it under the parent they had, where the first of them stood,
  its own place left out of the file. Undo brings them back as they were and leaves the file, as it leaves one brought
  from elsewhere, so nothing is lost. What lay in them is then named from within the one placed (`lantern/wick`), and
  every name of it follows as for another id
  (`a_prefab_stands_where_what_it_was_made_of_stood_and_every_field_that_names_it_follows`,
  `a_prefab_that_is_placed_goes_into_another_with_its_changes_and_what_it_kept`). Where that cannot be true they stay as
  they are, the file written all the same, and the messages say why (`Unstood`): they hang from different entities, one
  is given by a prefab, one acts on the very entity it hangs from (`ACTS_ON_WHAT_IT_HANGS_FROM`, which the one placed
  would come between), or a name could not be said any more
  (`what_cannot_give_way_to_a_prefab_stays_as_it_is_and_says_why`,
  `a_prefab_does_not_stand_in_where_a_name_of_what_it_takes_could_not_be_said_any_more`). Nor do they where the scene
  would read another file by the name the new one has. `Placing` says where else it may stand and with what reach, which is
  how a scene is cut into regions (`regions.md`).
- What is saved is folded back into its prefabs by the runtime's `PrefabFiles`, the same that opened it.
- **A picture that is drawn in is of the document as the scene is** (`Pictures`): a deed holds it before and after, whole,
  since the two share every page that did not change, and deeds are bounded by the bytes they do not share. `draw`
  beside an entity's change in one `edit` makes both one deed. What was drawn goes to `Stage::shapes` once a frame, not
  while a game plays. `revision` does not count it, or lists would be made again at every dab.
- **Saving writes the pictures first and the scene last**, each whole, so a scene never names one that is not there; one
  that fails leaves what is not written unsaved
  (`a_picture_that_cannot_be_written_stays_unsaved_and_is_written_once_it_can`). A new picture no part names any more is
  not written.
- **A material that is changed is of the document too** (`materials.md`), and so are the effects opened or named (`effects.md`) and the values a project shares, by the same `OwnFiles` (`Own` holds the three); all are written between the two.
- **The pictures are encoded and written on a thread of their own**, one after another, each through a temporary file and a
  rename, so the file that was there is whole until the new one is (`a_save_goes_on_beside_the_document_and_the_old_file_is_whole_until_it_is_done`).
  `Document::save` only begins it; `finishes_saving` is asked each frame, takes in what the thread wrote and only then writes the
  scene, so a document is unsaved all the while. A save asked for while one goes on ends with the newest, in a round of its own
  (`a_save_asked_while_one_goes_on_ends_with_the_newest`), and the scene is written once, after the last. A failure of any
  picture stops the round, leaves the document unsaved, writes no scene and is said
  (`a_save_that_fails_leaves_the_document_unsaved_and_the_scene_as_it_was`). A document with no picture to write saves in the
  frame as before.
- **What waits for a save is asked again when it is done.** Leaving, a new scene or another one to open, asked while the pictures
  are being written, is kept (`after_saving`) instead of offering to lose them, and goes on once the scene is written; a failure
  drops it (`leaving_waits_for_the_pictures_that_are_still_being_written_and_then_goes`,
  `a_save_that_fails_while_leaving_waits_says_so_and_stays_unsaved`). A document let go of while it writes waits for the thread
  (`a_document_that_is_let_go_of_finishes_what_it_was_writing`).
- **A picture written elsewhere is taken up as a deed, a sample at a time**: theirs where they changed it, mine elsewhere,
  and undo gives mine back whole (`a_picture_written_elsewhere_is_taken_up_beside_the_strokes_that_are_not_saved`). It is looked for
  again as it is saved, and what cannot be read is not written over
  (`what_was_written_elsewhere_a_moment_before_a_save_is_not_written_over`). The editor's own writing is known by the length
  and the time it left, taken by the thread as it is done, and a picture that is being written is not looked at for what was written
  elsewhere, so a save is never taken up as another program's
  (`what_a_save_wrote_is_not_taken_for_what_another_program_wrote`).
- **What another program writes to the scene or its prefabs is taken up as a deed** (`follows_its_files`), a
  field at a time beside what is not saved here, so neither is lost and it can be undone
  (`what_is_written_elsewhere_is_taken_up_beside_what_is_not_saved_and_can_be_undone`). The editor's own
  saves are known by a digest of the file. Where no stage watches the files, `takes_up_what_was_written_elsewhere` looks at
  them itself: the scene by its digest, its prefabs by the length and time each had as it was read (`written_again`,
  `what_nobody_watches_is_taken_up_when_it_is_asked_after`).
- **A project is exported from the Scene menu** (`Ask::Export`, "Export project…", on while a project is open): it asks
  for a folder in the dialog `Dialog::Export` as a new project does, and a document with changes not saved is asked
  about first, as any action that needs the saved scene is
  (`an_export_asked_with_changes_unsaved_asks_to_save_them_first`). `Exporting` (`exporting.rs`) runs the runtime's
  `exported` on a thread of its own, one at a time, so a frame is never held; the status line shows a spinner and
  "Exporting into" its folder while it goes, and the messages say the outcome: what was asked for and not found as
  warnings, then the files and megabytes written, or the error with its causes
  (`a_project_is_exported_from_the_menu_into_the_folder_asked_for_and_the_outcome_is_said`). The program copied is the
  `laurus` beside the editor, since the editor itself is no game; where it is not there the error says where it was
  looked for (`an_export_without_the_game_beside_the_editor_says_so_and_goes_nowhere`).
- **Work not saved outlives the editor** (`Unsaved`): ten seconds after a change the scene as it would be
  saved is written to `unsaved/` among the person's settings, on a thread of its own, and goes when it is
  saved or lost on purpose. Pictures drawn in lie beside it, those that changed since they were last put there
  (`strokes_that_were_not_saved_when_the_editor_stopped_are_offered_again`), and so do the ids that changed, `called`, which a file from
  before they were kept lacks and reads as none
  (`an_id_that_changed_before_the_editor_stopped_is_still_followed_once_the_work_is_taken_up`). What is still there as a scene is opened is offered, and taking it up is a
  deed like any other, so it can be undone
  (`work_that_was_not_saved_when_the_editor_stopped_is_offered_again`,
  `a_scene_not_saved_as_the_editor_stopped_is_asked_about_whole_in_any_window`).
- **Opening another scene or project is a new stage in the same window** (`take_what_to_open`). The
  project is the one the scene stands in, never a state of the editor's own (`scene.md`).
- **What the editor remembers is `editor.toml` among the person's settings** (`Memory`), text with a
  header and steps: what was opened and when (`Visit`), where one stood in each scene, the lines of scripts marked to stop at, the workspace in front, whether an effect is seen in place of its canvas (`effects.md`), and the panes of each workspace that was changed (`Docks`, `layout.rs`, written as
  what stands across, down and in tabs). A layout may lack any pane but the view, and one that
  lacks that or has a pane twice is passed over (`a_layout_that_lacks_the_view_or_has_a_pane_twice_is_passed_over`). One written by an
  older editor gets the panes added since (`ADDED_LATER`) in the tabs of another
  (`a_layout_stored_before_a_pane_was_added_keeps_all_it_says_and_has_the_pane_beside_another`). It is
  written as a scene is left and when Settings closes, since a write waits for the disk. A project opens the scene of
  it last open here. One that cannot be read is said and then left as it is, not written over, and an
  editor without a window (`--picture`) keeps nothing (`remembering`). Version 1 said what was opened as paths alone;
  its step makes each a table with no time (`opened_as_tables`,
  `what_was_opened_before_the_memory_said_when_is_kept_in_its_order`). Version 2 could hold the scripts among the tabs
  of the view, where an open one hid the scene; its step parts them and changes nothing else
  (`part_the_scripts_from_the_view`,
  `an_arrangement_kept_with_the_scripts_among_the_tabs_of_the_view_opens_with_them_beside_it`). Version 3 held one
  arrangement of every pane; its step keeps it as that of Build, less what another workspace holds now
  (`panes_of_the_workspace_that_builds`,
  `an_arrangement_of_every_pane_is_what_one_builds_in_less_what_another_workspace_holds`). Version 4 had no pane for minds;
  its step puts it beside the motion where one animates (`a_mind_beside_the_motion`,
  `an_arrangement_to_animate_in_kept_before_there_were_minds_has_their_pane_beside_the_motion`). Version 5 had none for clips, which stands last
  beside the motion likewise (`clips_beside_the_motion`,
  `an_arrangement_kept_before_clips_were_made_has_their_pane_last_beside_the_timeline`).

## The hub

The start of the editor, `hub.rs`: what is shown while no scene is open, so with nothing named, after a project is
closed, and when one could not be opened (`shows_the_hub`). It has no state the rest of the editor reads.

- **The project worked on last leads** (`show_first`): its picture large, what git says of it beside, and the one button filled with the
  accent, since that is where one nearly always goes. The others follow as cards, then the templates, each with a drawn
  picture, then the samples. With nothing opened yet a welcome leads, over the templates and the samples in the same
  columns (`with_nothing_to_open_the_editor_starts_on_the_hub`).
- **Begin a project** from one of the `TEMPLATES` the engine carries (`Template`, `scene.md`), as the Scene menu's
  "New project…" does: the dialog asks a name and a location, makes the folder of that name inside it and opens the
  project (`a_project_begun_from_each_template_on_the_hub_opens`). The location is where the last project was, else
  the home folder.
- **The samples come last** (*Samples*, below), with nothing opened yet and beside what was
  (`the_hub_lists_samples_by_default_and_beside_what_was_opened_before`).
- **The projects opened before**, the latest first, each a card (`hub/card.rs`): a picture, its name, its folder by its end
  (`by_its_end`), when it was last opened, and its history from git (`Histories`, `hub/history.rs`). What was opened that is a scene and no project
  is passed over; a folder that is gone is shown as gone, in `WARNING`,
  and does not open (`a_project_whose_folder_is_gone_is_shown_so_and_one_taken_off_keeps_its_files`). Taking one off
  forgets it and its picture and touches nothing in its folder. The list is the memory's, so it survives a restart
  and reads one written before it said when
  (`the_hub_lists_what_was_opened_the_latest_first_and_still_does_once_started_again`).
- **A card says where its project stands in git**: the branch and, where there is an upstream, how far ahead and
  behind it is (`Kept`); whether work is uncommitted, with how many files; and the latest `COMMITS_SHOWN` commits,
  newest first, each with its first line and how long ago, said as the card says when it was opened. The first project shows
  all of it, a card the branch and what is uncommitted, with the commits in its hint
  (`a_card_of_a_repository_shows_its_branch_its_latest_commits_in_order_and_uncommitted_work`,
  `how_far_a_branch_is_from_its_upstream_is_said_in_words_and_only_when_one_is_known`). Only what is under the
  project's folder counts, as in the Git pane. A folder in no repository says so, and a repository with no commits
  says that (`a_folder_outside_git_says_so_and_so_does_a_repository_with_no_commits`); one that cannot be read says
  so, is warned of in the log, and the rest of the hub goes on (`a_repository_that_cannot_be_read_is_said_and_the_hub_goes_on`).
  A folder that is gone has no history. A card keeps its height whatever it says, so nothing moves
  when the answer comes, and a long line ends in an ellipsis
  (`nothing_on_a_card_of_a_repository_is_cut_short_sideways_in_any_window_at_any_scale`).
- **No frame waits on it.** One reader thread (`Histories`) is asked for every card's folder when the hub is shown
  and again when the window gains focus, and answers one folder after another; a card says
  that it is reading until its answer comes, and keeps the last answer while the next is read. The hub drops the
  thread without joining it, so a slow repository holds nothing up. A picture (`--picture`) has git answer at once
  (`answers_git_at_once`). The hub does no git action: commit, pull and the rest stay in the Git pane.
- **"Open…"** is the Open dialog, for a folder or a scene not on the list.
- **Close project in the Scene menu goes back to it** (`Ask::Close`), asking first about what is not saved as leaving
  does (`closing_asks_first_about_what_is_not_saved`); the window gives the stage up (`Session::closes`).
- **The picture of a project is the world in the view as it was last saved, closed, left or gone from**, asked of the
  session as a snapshot (`asks_for_a_snapshot`, `scene.md`) in that frame, and never while a game plays. It is
  derived data, kept among the person's settings in `hub/` under the project's folder as a name (`Album`), never in
  the project, written by a thread of its own through a temporary file. The newest is held as it came, so a card
  shows it before the thread is done
  (`a_picture_of_a_project_is_asked_for_as_it_is_saved_closed_and_left_and_shown_on_its_card`). One that cannot be
  read is said and the card has none.

### Samples

What the engine can do, shown by scenes of `scenes/` one can open and take apart. What a sample is, how one is copied and
how one is added is in `scene.md` (*Samples*); this is the shelf they stand on (`Shelf`, `hub/shelf.rs`).

- **A press on a card makes a copy and opens it**, and nothing is asked: the copy is a folder named after the sample where
  new projects go, which the line over the cards says, and one with a number behind it where that is taken. Work not
  saved is asked about first, as leaving does. What is changed is the copy, so a sample opened again is as it came
  (`a_sample_is_opened_and_played_as_a_copy_and_opened_again_is_as_it_came`).
- **Two rows are shown, and "Show all" the rest** (`ROWS_AT_FIRST`), so the hub stays short. They are in the order of the
  list, the most telling first and those that need large models last.
- **A sample whose models are not on this machine says so on its card**, dimmed: what it needs and which folder it is
  looked for in, every file in its hint. A press says the same and makes nothing. Its files are looked for again when the window gains focus, so
  it opens once they are there
  (`a_sample_without_its_models_says_which_does_not_open_and_does_once_they_are_there`,
  `what_a_sample_needs_is_told_in_a_line_however_much_it_is`).
- **No frame waits on the pictures or on what is missing**: a reader thread of the shelf's own tells one sample after
  another, and a picture of the editor (`--picture`) has them at once, as it has git. The copy itself is made in the frame it is
  asked for, its files beside one another: 60 ms for `parkour`, which has the most, against 480 ms one after another, and
  about 20 ms for most, on btrfs and an SSD with each file synced.
- **Each card is a button for keys and a screen reader**, called by its name and what it shows or what it needs, and is
  scrolled to as it is reached (`every_sample_is_reached_by_keys_and_opened_by_enter`,
  `nothing_of_the_samples_is_cut_short_sideways_in_any_window_at_any_scale`).

**The samples are in the program.** The editor's build script (`crates/laurus-editor/build.rs`) lays every file of `scenes/`
one after another, each an LZ4 block where that is smaller, and lists their names and lengths; both are compiled in, and
`shipped_with_the_editor` hands them to `files::carry` (`asset.md`). So the program offers them wherever it is copied
(`the_program_copied_alone_to_an_empty_folder_opens_its_samples`, `the_editor_holds_every_file_of_the_scenes`), and nothing is
unpacked until a sample is opened.

- It is no pack of `laurus-asset`'s, because a build script that wrote one would have that crate and all it stands on
  built a second time for the script. `lz4_flex` is built for the renderer's build script already, and a pack's digests guard against a disk
  and a stranger, neither of which is between the program and itself.
- **What it costs**, measured in December 2026: 6.3 MB of the 111 MB the release program weighs, out of the 9.7 MB of `scenes/`, of which the
  pictures are 0.4; and 0.3 seconds of the script beside the 5.5 the editor takes to compile again in the `dev` profile.
- Cargo runs the script again only when a file of `scenes/` or the script changed, and the editor is compiled again after it.

**Their pictures are `scenes/pictures/<name>.webp`**, 480 by 272 and about ten kilobytes each, taken by
`cargo run --profile quick -p laurus -- samples [name]...` from the root of the repository: all of them, or those named, each
captured until its grain is too fine to be seen, from the view and at the moment its `Sample` says (`sample_pictured`). They are made again when a
scene comes to look otherwise, by hand and on a machine that has the large models among its sources. They are
illustrations and no golden images: a test asks only that each is there and small, and none compares one.

## Settings

- Edit opens Settings, as does Ctrl+comma, and the palette opens it at the page of a setting. Its pages are `Section`s, those of the
  editor over those of the game, along a rail at the left; a row is a setting's name and its control at the right end, a
  few choices beside each other, more in a menu. General remembers the interface scale, whether to
  restore the camera, whether to show frame time and GPU usage, and whether anything moves as it changes
  (`wants_less_motion`, `nothing_slides_once_less_motion_is_asked_for`). Viewport adjusts tracing
  while editing. Audio adjusts play mode volume without changing what the game stores.
  Controls sets the fly and orbit cameras and the five tool shortcuts. Assigning a letter
  already taken exchanges the two tools. The hint of a tool over the view says the key it has now.
- Game pages share the player's declarations and act on the open stage. Graphics says beneath the upscaler what makes
  the viewport's picture now, in the words of the game's menu (`said_of_what_upscales`, `upscaling.md`). Fullscreen is for
  the game window. The editor keeps its own window, scale and viewport preferences.
- **Network stands among the game's pages and not in the game's own menu** (`Section::Network`): it is for who makes a game, and says what a game joined with `laurus --join` goes over (`net.md`). Beneath the kind stand its numbers
  (`the_network_a_joined_game_goes_over_is_chosen_among_the_settings_of_the_game_and_put_back`). The editor cannot host or join, so nothing played in it changes.
- **Pads plugged in stand over the bindings**, those the system does not know first, each name and its buttons in the columns
  of the bindings. Naming one asks in two lines at the foot of the window: what to press, how far it has come and for which pad, and
  under it the keys that pass one over, go back or give up. Neither it nor a key asked for makes the window wider
  (`a_pad_the_system_does_not_know_is_named_within_the_settings_in_any_window`).
- Escape leaves capture first, then the window. Play keys wait while Settings is open
  (`settings_take_the_shortcut_and_keep_the_game_keys_until_closed`).

## Drawing

- **egui is handed events and gives back triangles** (`Face`); the renderer lays them over the world
  through its `Overlay` (`render.md`), so the panels and the viewport are one picture, encoded once for
  the display (`color.md`). Points become pixels there and nowhere else.
- **A field of the editor takes an input method as a game's does**: `Face` turns `Composing` and `Written` into egui's
  own and says where its caret is in pixels, or nothing for the frame egui wants a composition broken off
  (`a_field_takes_what_is_composed_and_what_is_written_of_it`). While the game is played in the viewport and egui
  types nowhere, the box of the game is told instead.
- **What a field of the editor says is kept from what egui tells of it** (`TypedIn`), as its events for a screen reader say it
  at every change; of a field entered without one it is what egui would undo to. So an input method is told the text around the caret and takes letters
  back, and never of a password (`a_field_says_what_is_around_its_caret_and_lets_an_input_method_take_letters_back`).
  Text the editor itself puts into a field that is typed in is told only with the next change.
- **What a field of the editor has chosen is offered as the primary selection, and a middle press pastes it** where
  the pointer stands: egui says when a choice has settled and never for a password, `Face` hands it on as `selects`, and
  asks for the other board as `asks_to_paste_the_selection` at the press, keeping where it was, so the text that comes
  frames later is given to the field there as egui's own middle paste
  (`what_is_chosen_in_a_field_is_offered_as_the_selection_and_a_secret_never_is`,
  `a_middle_press_asks_for_the_selection_and_it_comes_into_the_field_where_it_was_pressed`).
- **A shortcut follows the letter a key types**, a digit or a named key its place on the board
  (`a_shortcut_follows_the_letter_and_not_the_place_on_the_board`).
- **A sheet of glyphs that changes in part is put whole**, from a copy kept beside it: it happens only
  while new glyphs appear.
- How it looks is *The look* below: its colours, type and sizes live in `look.rs` and its icons in `glyph.rs`,
  and no panel has a colour, a size or a corner of its own.
- A fresh dock takes its proportions from the first frame in points (`laid_out`): the sides a share of the window
  between a least and a most, the panes below a whole number of rows. The display scale is given
  to egui as the native pixels per point (`the_first_frame_lays_out_the_same_panes_at_every_display_scale`).
  Saved proportions take precedence.
- **egui carries BT.709 in eight bits and no more**, a vertex's colour as a texel's, though the overlay takes any colour
  (`interface.md`). So a colour past it is drawn made paler whole (`drawn`), never cut channel by channel, and beside it
  stands that it is: a corner of its swatch is in the colour of a warning and the picker says which it is past, BT.709
  or the display.

## The look

A quiet bench round a picture whose colour is judged: neutral greys near black, one signal, and rank told by lightness,
weight and space. What is worked on stands out, what is seldom needed is one step away, and every control comes
from `look.rs` and its modules, so a pane has no colour, size or corner of its own.

- **Surfaces are neutral greys near black, in one order**
  (`the_surfaces_and_their_words_are_neutral_greys_with_no_cast_and_stand_in_one_order`): `UNDER_ALL` is the bench,
  seen between the sheets, behind the application bar and the status line, `INPUT` sunk for what is typed into or
  filled, `PANEL` the sheets work is read on, `RAISED` for what is pressed. Each has its red, green and blue alike, so no hue leans the
  picture in the viewport, warm or cool; a slate of blue and one of yellowish graphite were each tried and turned
  down by the person who uses it. `TEXT`, `QUIET` and `DIM` are greys too, at lighter steps.
- **Every pane is a sheet with round corners, `GUTTER` apart on the bench** (`rounds_off`): its tabs and its work are of one
  surface, and the view's picture reaches its edges. No line parts panes; a `LINE` stands only inside one, between a head and
  what it governs and between parts.
- **`ACCENT` means what one has hold of and nothing else**: the short bar at the foremost of what is chosen, the outline in the
  world, a handle held, the ring of the keyboard's focus, the caret and what is selected of a text, what Enter does in
  a dialog or a blank pane, the letters a palette found, a key being listened for, the brush, the tiles chosen in a palette of
  tiles, where a carried file would land. A tab, a tool that is on, a switch and Play do not take it. It is violet
  (`the_accent_is_a_violet_apart_from_the_blue_of_the_z_axis`): a hue at least thirty degrees from the blue of
  `AXES`' Z, with a chroma well above any surface, so the one signal is never taken for a surface or for an axis.
- **One button of a surface is `primary`**, filled with the accent: what the person came to do there. The rest are
  `RAISED`, and what is done now and then is a flat icon.
- **A state has a colour and a meaning**: `WRONG` for what failed or destroys, `WARNING` for what is not as it will
  be shown or differs, `SUCCESS` for what the game that plays has. `AXES` are X, Y and Z, on handles and on the letter
  before a number alone. Every one keeps 4.5:1 on every surface it is written on
  (`text_has_enough_contrast_on_every_surface_it_is_drawn_on`).
- **An edge means that a thing floats.** A menu, a hint, a dialog and the bars over the view have a `BORDER`, a shadow or
  `GLASS` that the world shows faintly through, and `FLOATS` for corners. A control at rest has no line round it and `ROUND` for corners, and
  what stands inside another control `NESTED`, so arcs run beside each other.
- **Under the pointer a thing is one step lighter**: what is flat becomes `RAISED`, what is raised `HOVERED`, and a
  tool or a choice that is on is `CHOSEN`, lighter than either, so the one pointed at is never taken for the one
  that is on. What is pressed is `PRESSED`, darker again.
- **A line is a whole number of pixels at every scale** (`hair`, set again each frame by `fitted`), and every height
  is one too at 1, 1.25, 1.5 and 2 (`every_height_is_a_whole_number_of_pixels_at_every_scale`): sizes are multiples
  of four points. `CONTROL` and `ROW` are twenty-four, `SECTION` thirty-two, `TAB` thirty-six, `BAR` forty and `STATUS`
  twenty-eight; a row of properties is a control and four of air
  (`entities_stand_a_row_apart_and_properties_a_control_and_its_gap_apart`).
- **Words are in Inter and weight carries rank**: regular for what is read and typed, medium for what is pressed and
  for tabs, semibold for the titles of parts and dialogs. Sizes are few: `BODY` thirteen points, `SMALL_TYPE` eleven for the status
  line, the names of groups and what stands aside, `HEADING` fifteen, `TITLE` twenty for a dialog and `DISPLAY` twenty-eight
  for the hub and for a figure that is the point of its pane. Sentence case, never capitals or spaced letters.
  `InterVariable.ttf` is the editor's own, beside its licence, and games keep theirs: it is Inter 4.1's variable font
  with the digits of its character map pointed at its own tabular figures, so a number does not jitter while it is
  dragged and columns line up without a second face. JetBrains Mono is only for an id or a path as it is typed, and for a script (`code`).
  egui's fonts stand behind both for a glyph they lack.
- **A script is the one place hue tells words apart** (`of_code`): keywords, verbs, hooks, handles, parts, texts and numbers
  each by a colour of its own, operators and punctuation quiet, remarks dim and names in the colour of text. They are
  soft pastels set on hues the signals leave free: each keeps 4.5:1 on every surface a script is shown on, and stands
  at least 20 degrees of Oklch hue from the accent, each axis and every other colour of code, so none is taken for
  what one has hold of or for an axis (`code_is_coloured_by_its_kind_and_every_colour_reads_where_code_is_shown`).
- **An icon is data** (`Icon`, its `Mark`s in half points from the middle of a sixteen point box), drawn by a `Pen`
  that is a whole number of pixels across and puts every corner on the middle of a pixel, so one is as sharp at 1.25 as
  at 2. Tests hold each inside its box and centred, what runs along an axis on whole points, no two alike
  (`no_two_icons_are_drawn_alike`) and the pen whole at every scale. Nothing is an icon by being a glyph of a font, and
  `the_fonts_have_every_glyph_that_is_written` fails on a sign the words use that Inter lacks. A larger
  icon is the same data drawn a whole number of times larger (`paint_times`), its pen growing by half as much, so it
  stays sharp.
- **An icon stands beside the word where it reads faster**: before every action in a menu and in the palette, before the name of
  every part, chosen by the part's name (`of_part`, a part a game declares has the plain one and
  `every_part_the_engine_declares_has_an_icon_of_its_kind` holds the table to the registry), and before the title of
  every pane's tab (`Pane`'s `icon`). A narrow strip of tabs says less, never half (`Room`): without
  icons first, then the tab in front by its name and the others by their icons, their names in their hints.
- **What has no words has a name** (`named`): an icon that is pressed says what it does to a screen reader and in its
  hint, and tests press it by that name (`Named`), which is kept in constants where a test names it.
- **The same thing is the same control everywhere.** What is one of a few is `segments`, one of many a menu; on or off is a `switch`
  among properties and settings and a `checkbox` in a menu or a list; a number with a known range is filled up to where it stands
  (`number_between`), one without is a plain field, and both are dragged or typed into. Text is typed into `field`, sought in `search`.
- **A list is rows that light up** (`band`), four points in from the edges with round corners: lit under the pointer, `CHOSEN` where it is
  chosen, the foremost with the bar of the accent. What acts on one row stands at its end and is seen as the row is
  pointed at or holds the focus (`icon_seen_when`), its room kept so nothing moves.
- **A text that is too long for its field ends in an ellipsis** while it is not typed in (`ends_short`), whole in its
  hint, and is shown whole and scrolled while it is: a file's path, an id, an entity's name.
- **Nothing that is said is cut off sideways** from 1280 by 720 up, at any scale
  (`nothing_said_is_cut_short_sideways_in_any_window_at_any_scale`,
  `no_workspace_and_no_menu_cuts_what_it_says_short_in_any_window`). A label too long ends in an ellipsis and says
  itself whole in its hint. A head whose controls do not fit beside each other stands in two rows, and where the view is too narrow for its bars
  (`ROOM_FOR_EVERY_CONTROL`) its axes, marks, display and views go into one menu. A menu longer than the window is scrolled (`long_menu`).
- **What is empty says what it is for and offers the way on** (`blank`): an icon, a title, one line, and the button that begins it where there is
  one (`nothing` where there is none). A hint says what its label does not: the key, the modifier, what follows. Words are a verb and what it acts on.
- **What moves takes a tenth of a second** (`animation_time`), a switch or a thing unfolding, and nothing moves that nobody touched, so a bench at
  rest draws no frame for its own sake.

## The shell

- **The application bar holds the application** (`bar.rs`): its menus, the workspaces, the field that opens the palette and says what is open, with a dot while
  it is not saved, and Play. **What acts on the view lies over the view** (`panels/over.rs`): the tools at its
  left, display and views at its right, and under them the brush or the tiles while one is held, so the world has the whole sheet. What lies there takes
  the pointer from the world (`what_lies_over_the_view_is_pressed_and_not_the_world_under_it`). The status line (`status.rs`) says what is going on at its
  left and what a frame costs at its right.
- **A workspace is an arrangement of panes for one kind of work** (`Workspace`): Build a scene, Animate it, Script it, Measure it, turned to
  by a press or by Ctrl and its number. Each keeps what the person changed in it, alone, and Reset layout puts back
  the one in front (`each_workspace_brings_its_own_panes_and_keeps_what_was_changed_in_it`,
  `each_workspace_is_kept_apart_and_put_back_alone`). Any pane can stand in any of them: the plus at the end of a strip of tabs and the View menu show one, a middle
  press or the tab's menu puts it away, and only the view stays (`a_pane_put_away_can_be_shown_again_in_every_workspace_but_the_view_stays`).
  A pane asked for that is not in the workspace in front is shown in the one it belongs to
  (`a_pane_brought_up_turns_to_its_workspace_unless_it_is_already_here`); nodes and findings belong to none (`is_shown_once_asked_for`) and are shown in the one in front.
- **Every action is a `Command`** (`commands.rs`): what it is called, its keys, its icon, what it needs to be possible and
  what it does. The menus, what a right press offers and the palette are made of them, so none is told in two ways
  (`no_two_commands_are_called_alike_or_asked_for_by_the_same_keys`). A new action is a new `Command`.
- **Ctrl+P opens the palette** (`palette.rs`): every command that is possible now, every tool, pane and thing to add, every setting by its label, every
  file and every entity, found by a run of letters anywhere or by the first letters of words (`sought.rs`), and gone to by
  Enter (`an_entity_a_command_a_pane_and_a_setting_are_gone_to_by_a_few_letters`). Tab narrows it to commands, entities, files or
  settings. What it lists is gathered as it opens and sought again only as what is typed changes, so a frame with it open costs the rows it shows. While it is open no
  letter is a shortcut (`letters_typed_into_the_palette_are_no_shortcuts_of_the_view`).
- **The application bar is the title bar** wherever the window draws its own (`Framing`'s `draws_its_own`), which the
  editor asks for on every compositor (`decorations.rs`). Its empty part moves the window and a double click on it
  maximizes or restores it; minimize, maximize or restore, and close stand at its right end, each `WINDOW_CONTROL`
  wide and the bar's height, square, flat, `RAISED` under the pointer and close `WRONG`, with the icon dark on it. Only
  what the compositor offers is shown, and close asks to leave as Quit does, so unsaved work is asked about
  (`the_controls_at_the_end_of_the_bar_minimize_maximize_and_close_the_editor`). Where the compositor insists on
  drawing the title bar itself the bar is only the application's, and there are never two
  (`where_the_compositor_draws_the_title_bar_the_editor_draws_none_of_it`).
- **The window's edges resize it** while it is neither maximized, tiled nor fills the screen
  (`is_resized_by_its_edges`): a few points along each edge and more at a corner (`edge_at`, over the
  `Edge::held_at` a game's own frame is held by), where the cursor says which way and egui hears neither the pointer nor the press
  (`an_edge_resizes_the_window_and_what_lies_under_it_hears_nothing_of_the_press`). A drag begun inside is not taken by
  an edge it comes to. Move, resize, minimize and maximize are asked of the window through the seam (`Oversight`'s
  `steers`), never of a backend.

- **A dialog says what it is about and asks one thing** (`Dialog`): a title, a line where it needs one, what is filled in, and at
  its foot what Enter does as the one filled button, with Cancel beside it as Escape does; what loses something is in `WRONG`.
  Neither a dialog nor a page of the settings cuts what it says at any size
  (`no_dialog_and_no_page_of_the_settings_cuts_what_it_says_short_in_any_window`), and neither does a pane
  (`no_pane_cuts_what_it_says_short_in_any_window`).

## The viewport

- **What it asks of the renderer comes back a frame or more later**: a click on no panel and no mark asks what is
  seen at that pixel and keeps asking until it is answered, and a file dropped waits the same way to
  learn where the surface is.
- **The world hears nothing unless one flies or plays.** Holding the right button in the view flies
  (`Walk`, as in a game without a person); keys held as that ends are let go for the world, or it would
  walk on alone (`keys_reach_the_world_only_while_one_flies_through_it`).
- **Playing**: F5 plays and stops. The stage is given the document's prefabs first, as the server for agents gives them
  (`mcp.md`), so a file placed since the scene was opened is played like any other
  (`a_prefab_placed_for_the_first_time_is_played_at_once`). Escape first closes the console of the game where it is open (`making.md`), then gives the pointer back, so the panels can be used while
  it plays, then stops; a click in the view or Enter in it goes into the game again. What a reader is told of it is in
  `editor-aloud.md`. While the game stands still at a mark F5 runs it on and the editor has the keys (*Marks and standing still*). The eye is put back where it stood.
- **The document is edited while it plays and the game takes every change at once**, by the field, undoing and doing again too (`scene.md`,
  `a_lamp_dimmed_in_the_inspector_is_dimmed_in_the_game_and_the_rest_is_as_the_game_has_it`,
  `a_part_added_an_entity_made_and_one_taken_away_are_so_in_the_game_and_come_back_undone`). What the game cannot take is a warning among the
  messages, and what waits for it to run on from a mark is said over the inspector (`TAKEN_AS_IT_RUNS_ON`). What the game does itself changes nothing of
  the document.
- **With the keys out of the game the tools move, turn and scale what is chosen where the game has it** (`reaches_into_the_game`): held there while the
  handle is, going on from there once it is let go
  (`a_thing_dragged_as_it_falls_is_held_there_and_falls_on_once_it_is_let_go`). Only the fields the grip moved are written
  (`stands_in_the_game`), as they then hold in the game, so a turn does not write where a thing had fallen to. A press on a handle
  does not go into the game, and Escape gives a drag up before it stops anything
  (`a_drag_given_up_in_the_game_goes_back_and_the_game_goes_on`). What the game hung elsewhere has no handles. Brushes, surfaces to follow, setting down,
  framing and what is dropped into the view wait until nothing plays: they go by the scene as it is written, not as the game has it.
- **Handles are arithmetic over a `Camera` and two points of the screen** (`handles.rs`), with no state
  and no egui but its points, so they are tested without a window. What is dragged starts each frame
  from where everything stood when it was gripped, never from the last frame, so nothing drifts. A ring
  seen nearly from its edge turns by the length of the drag, since the plane it lies in cannot be met.
  A plane seen from its edge is left out, neither drawn nor gripped: its outline would be a spike across the view
  (`a_plane_seen_from_its_edge_is_neither_drawn_nor_gripped`).
- **A flat scene is looked at straight on**, panned and zoomed and never flown or orbited, with handles held to its
  plane and a picture placed as a sprite (*In the editor* in `2d.md`).
- **What is chosen is outlined with all that hangs from it** (`PointedOut`), each by its own line; while a game
  plays nothing is. What is drawn over the world says how far ahead it stands by the rectangle it is cut to
  (`stands_in_the_world`), which is what tells its piece from the rest of a panel, and is dim behind a wall. The
  rectangle that comes back is the one to cut to: it is a hair smaller than the one before, so many depths share one place
  (`what_stands_at_several_depths_in_one_rect_is_told_apart_and_covers_the_same_pixels`). A mark is forgiven half a
  metre, or a lamp would be hidden by its own shade.
- **F frames what is chosen with all that hangs from it** (`around`): the reach of every model, sprite, shape and other
  thing with a size at any depth, taken together. A chosen entity with nothing of a size in or under it is framed as a
  point with a little room, and what hangs under it without a size does not widen that
  (`framing_what_holds_models_takes_in_all_that_hangs_from_it_at_any_depth`).
- **What is chosen shows its solid and its joint as lines**: the shape it is to the touch, whatever it looks like, and of a
  joint its axis or anchor, what its limits leave it and the two it holds. Both come from physics (`Stage::touch_of`,
  *What is told without a step* in `physics.md`), and `felt.rs` makes lines of them over a `Camera`, with no egui
  but its points, as handles are. What limits leave is a line from the least to the most; without limits it goes all
  round or on and on, fainter.
- **A chosen car shows its wheels** (`treads_of`, *What is told without a step* in `physics.md`): of each, the travel of
  its hub from let out to all in, and its circle where it would touch solid ground below, with a mark across the bottom of
  the tyre, or faint where it is let out and hangs (`a_chosen_car_shows_the_circle_and_the_travel_of_each_wheel`,
  `a_wheel_is_drawn_as_its_circle_and_its_travel_where_it_would_touch`).
- **A chosen `swing` shows its bones and the limbs they are kept out of** (`motion.md`, *What swings after*).
- **A chosen room of water shows its box and a chosen opening its hole**, where neither has a picture of its own
  (`a_chosen_room_of_water_is_shown_as_its_box_and_an_opening_as_its_hole`); the level is the sheet, outlined as anything is.
- **A chosen `footing` is shown as the box, the ball or the outline it is** (`edges_of_a_footing`), seen or not, since nothing else of it is.
- **The lines of what is chosen are in the colour of its outline**, and the two bodies of a joint, which one does not have
  hold of, in `TEXT` made fainter. `AXES` are not used: a hinge's axis is no X, Y or Z.
- **A line is dim where it is hidden, not whole**: `Sliced` parts it by how far ahead it is, each slice a piece of its
  own with the depth of its nearest end, and what follows on in a slice is one run, or the ends would show through each
  other (`what_is_drawn_of_a_solid_stands_as_far_ahead_as_it_is_and_is_dim_behind_a_wall`).
- **"Solids and joints" in the view's menu shows those of everything near**, at most `MOST_FELT` within `FARTHEST_FELT`, the
  nearest first. Never while a game plays
  (`every_solid_and_joint_is_shown_only_when_it_is_asked_for_and_never_while_one_plays`).
- **A click goes to what is in front**: a handle, then a panel of the game's interface, then a mark, then the world. The
  innermost panel is chosen first and each more click on the same spot chooses the one around it, then what is behind; a click elsewhere,
  or after something else was chosen, begins anew
  (`a_click_on_a_panel_chooses_the_innermost_and_each_more_the_one_around_it`). A label stands in the world, so what is
  seen there is asked first and the nearer of the two is chosen (`a_label_is_chosen_unless_the_world_hides_it`).
- **A chosen panel is outlined by its rectangle** on whole pixels, as far as it is seen. What stands on the screen alone has
  no handles and no mark (`what_stands_on_the_screen_alone_is_not_moved_through_the_world`). An interface that is hidden, by the menu or
  under a view of one aspect, takes no click.
- **An entity without a `place` has no handles and no mark**: it stands where what it hangs from does, and a handle would
  write it a place of its own, as the states and ways of a graph would be given one. Choosing it still chooses it
  (`a_child_without_a_place_has_no_handles_while_one_with_a_place_has`).
- **What is dragged is dragged from where it is seen**, the stage's standing and not the document's, since
  what hangs from a joint stands where the motion has it
  (`what_hangs_from_a_joint_is_dragged_from_where_it_is_seen`). What a joint holds itself has no handles:
  its place would be written over.
- **G sets down all that is chosen, Shift+G leans it with the slope as well** (`SET_DOWN`, `SET_DOWN_ON_THE_SLOPE`, in the menus and
  the palette too), one deed undone at once. `setting_down.rs` lets lines down over the whole footprint of each, no more than
  `MOST_PLUMBS` in all, and it falls by the least gap, so a chair stands on its legs and a rock on its lowest point; the renderer answers
  (*What lies over the world* in `render.md`), since only what is seen is lain on. What has no body of its own, a lamp or a decal, falls
  by its place. **What hangs from it goes with it and bears nothing, and what is chosen under it falls first**, so a stack set down whole stays a
  stack (`all_that_is_chosen_is_set_down_as_one_deed_and_lies_one_upon_another`). What nothing lies under stays, and the messages name it
  (`what_nothing_lies_under_stays_and_is_told_of_by_its_name`). Nothing is set down while a joint is posed, or the model would go from under
  the clip (`a_model_whose_joint_is_posed_is_not_set_down`). An agent sets down by the same `Sounding` (`mcp.md`).
- **G leaves it turned as it is**, or what was laid on its side would be stood up. The slope is the mean of how what bears it faces under all of it, never one
  triangle's, and whichever of its own axes is upmost is turned to it, so a barrel on its side stays on its side. Turned, its underside is another, so lines are let down a second time
  before the one deed is done (`what_is_set_down_on_a_slope_leans_with_it_or_stays_as_it_is_turned`).
- **What is dragged with Shift held, or while *Along surfaces* is on (Ctrl+G), lies on what is under the pointer** and not along the axis
  that is gripped (`panels/settling.rs`): the line from the eye passes all that is dragged, and its box is laid against the surface from the side it
  faces, so a crate stands on a floor and a picture hangs on a wall. Over nothing it goes freely. The answer comes a frame or
  more later, so what is let go waits for the one of where it was let go
  (`what_is_dragged_with_shift_lies_on_what_is_under_the_pointer_and_freely_without`).
- **There it catches at others** (`catching.rs`): its box is flattened along the way the surface faces, and a corner of it within `POINTS_CAUGHT_WITHIN` of
  a corner of another's box is laid on that, or else on the nearest edge, along which it then slides. Flattened, or a low thing beside a high one would be
  lifted to its top corner. One on another floor catches nothing. A dot marks what caught it
  (`what_is_dragged_along_catches_at_the_corners_and_edges_of_others`). None of this is in a flat scene, where nothing lies under anything.
- **Lists that follow the document are made again when its `revision` changes**, never each frame, and
  not while something is dragged. Where a mark stands is asked of the stage. At most `MOST_MARKS` are
  marked, and rows of a list are drawn only where they are seen. The tree's rows are made again when anything they
  are made of differs by value: the document (`serial`, one to each `Document` made, since a new one starts at revision 0), its
  `revision`, which entities are unfolded and the text sought, never by remembering to say so where one changes. The room
  below the rows is the scroll area's own rest (`below_the_rows`), laid over it after the rows: a click there chooses
  nothing and a drop lands at the root.

## Several views at once

- **The Viewport pane is one view, two or four** (`Split`), and is one pane whichever: a pane a view would be docked, tabbed and stored
  each on its own, and the world would have no one place in the window. Views part the pane in halves on whole pixels (`Divided`),
  two along its longer side, and where one would be smaller than `LEAST_A_VIEW` fewer are shown, the one worked in always
  (`views_part_the_whole_room_on_whole_pixels_and_none_lies_over_another`,
  `a_room_too_small_for_every_view_keeps_the_one_worked_in`). One view is whichever was worked in, so it is how a view is
  made to fill the pane and be put back.
- **One is worked in, and it is the world of the frame**: the session's own eye, lit as the project is, with the interface of the
  game, outlines, picking and flight. The others are eyes besides it (*Other eyes* in `render.md`), asked for as `Oversight`'s
  `beside` and laid as pictures of egui whose texture is the number of an `EyeId`
  (`four_views_part_the_pane_each_an_eye_of_its_own_and_one_is_the_only_one_the_frame_waits_for`).
- **A press, a turn of the wheel or something carried over a view makes it the one worked in**, before that press is heard, so a handle
  is gripped and a mark chosen in another view by one press and not two
  (`what_is_pressed_in_another_view_is_chosen_and_dragged_there_at_the_first_press`,
  `a_view_asks_what_is_seen_where_it_was_clicked_and_of_its_own_eye`). It never changes while a handle or a brush is held, while
  one flies or while a file dropped waits to learn where it lies. The eye that was worked in gathers its light anew: the frame has one eye that
  is traced, and it goes where the work is.
- **Each keeps its own camera and what it shows** (`Showing`): the aspect, side by side or not, marks, solids, navigation, and how it is
  seen (`Facing`). `Bench`'s `shows` is that of the view worked in, so every command and menu acts on that one, and is lent to
  another only while its marks are painted (`each_view_keeps_its_own_camera_and_what_it_shows`). Navigation is drawn over the view
  worked in alone, and there is no grid to show in any.
- **A view is free or straight on**: from above, the front or the right, a far eye as that of a flat scene (`2d.md`), panned by the
  middle or the right button and zoomed by the wheel. Turning keeps what is in the middle there and as large
  (`a_view_turned_straight_and_back_still_looks_at_the_same_spot_as_large`,
  `a_view_is_turned_straight_on_and_back_and_what_it_looked_at_stays_in_its_middle`). A view opened for the first time is Perspective,
  Top, Front or Right by its number, about what the one worked in looks at and `TIMES_WIDER_AT_FIRST`. In a flat scene all are straight on along
  -Z, each at its own height, and no other way is offered
  (`every_view_of_a_flat_scene_is_straight_on_at_a_height_of_its_own`). The stage keeps such a view as it is looked at
  (`as_it_is_looked_at`), where a `high` a scene writes outside of a flat one is still not heeded. What is placed from above lies on the ground, from the
  side in the plane through the middle
  (`a_view_from_above_is_panned_and_what_is_let_go_in_it_lies_on_the_ground_under_the_pointer`). It sees from outside all that stands before the
  middle, so of a closed room its wall. An arrow that points at the eye is not gripped, or it would be held
  instead of the two beside it.
- **What is not seen in the others**: an outline and what hides a mark are drawn from the pictures of the frame's own eye, so what is chosen is boxed by
  lines there with all that hangs from it (`what_is_chosen_is_boxed_with_all_that_hangs_from_it_in_the_views_not_worked_in`), and marks and
  lines are drawn whole (`amid_the_world`). Handles are shown in each.
- **A game is played in the view worked in** while the others look on, and none is turned to until it stops
  (`a_game_is_played_in_the_view_worked_in_while_the_others_look_on`).
- **How the pane is parted and which view is worked in belong to the workspace**, where each view stands to the scene, one for all
  workspaces, as where one stood ever did. Both are said beside what was remembered before and never in place of it: an older memory opens as
  one view where one stood, and an older editor stands where one last worked
  (`a_scene_kept_before_there_were_views_stands_as_it_did_and_views_are_kept_beside_it`,
  `views_stand_and_are_parted_as_they_were_when_the_editor_is_started_again`). Reset layout makes it one again.
- **Views not worked in are lit by raster, drawn one frame in three by turns, and rest once still**: one of them a frame while anything
  changes, and none otherwise, when a frame only reads what they saw. One that shows an aspect is lit as the game is, or it would show another
  light than the one asked about. Measured on an RX 9070 XT in release beside other work, four views in a window of 1920x1080 (each 609x361), as the
  card's time for the one drawn in a frame, half of 192 frames below the first number and nine in ten below the second: Sponza 0.39
  and 0.47 ms, the bistro at night 0.40 and 2.4, by day 1.3 and 3.0, the dearest being the one from above, which sees the whole quarter at once.
  Each holds 90 to 200 MB while its pane is seen (*What another eye sees* in `interface.md`).

## Several at play

A game for several is played here as its host and as up to three who join it (`together.rs`, `MOST_WHO_JOIN`): *One more joins the game* (Shift+F5, the person beside
Play, the palette) plays the scene and has one join, or has one more join what plays.

- **Whoever joins is played in this process, as a stage of their own** (`Guest`, *Staging* in `scene.md`), and not in a second program the editor starts. Theirs is the same `Net`, the same handshake and the
  same way through a socket as from another machine, so what a game shows here it shows over a wire. It shares the device, its pipelines and the library, where a second program has all of them again; what is edited
  reaches it as it reaches the host's; keys, pads, the reader and pictures are the editor's to give; and as there is no other process, none is left when the editor is killed, and the system
  closes the sockets with it. What it costs: a world is on the card once a player, all of them advance on the editor's thread, and one that crashes takes the editor with it, as a game played alone does.
  What crashes leave is in *Crashes* of `scene.md`.
- **They play what is edited and not saved, both of them**: the stage is opened on a thread and brought to the document as it stands (`stands_as_it_is_edited`: entities, prefabs, drawn ground, drafts of
  materials and effects, shared values, clips), then begins what the host began. From then on every change goes to each stage, where the host's game takes it and tells it, and a script saved is read by each
  (`two_play_over_a_bad_network_and_a_press_of_each_is_heard_under_their_number`). Where the host's game starts over, goes elsewhere or loads, they join it there. While the host stands still at a mark so
  do they; marks stop the host's scripts alone, where the rules of a game run.
- **Nothing listens where another machine could reach it**: the host's game is bound to the loopback address (`Net::on_this_machine`) and only once somebody comes, whom it knows by key.
- **They go over the network the settings name** (`NETWORK`), each on their own end, said over their picture with how long there and back and how much was lost. Another is chosen there or in the settings while they play
  and holds for all of them at once: it is the one setting (`the_network_between_them_is_changed_while_they_play`).
- **One has the keys** (`Together::has_the_keys`), and with them the pointer, the pads, the rumble, the sound and the reader; the rest hear that all was let go and play on. A click in a picture gives them to its player
  (`a_click_in_the_picture_of_a_player_gives_them_the_keys`), and while a game holds the pointer a click is the game's. F4 gives them to the next, in the game or out of it, and no game hears it while
  several play. Escape gives them back to the editor as ever, and tools then reach into the host's game, which is the one that says what holds.
- **The Viewport pane is parted among them** (`beside_one_another`), the host first, each under a line that names them; the views it was parted into come back afterwards. Who has the keys is outlined and lit as
  the game is, the others by raster, one frame in two. What a line has no room for it leaves out, from the figures on, and never the name
  (`what_is_said_of_who_plays_is_whole_in_every_window`). One who joins a scene with no person left plays nobody and is told so (`one_more_than_a_scene_has_persons_for_is_told_so`).
- **Stop ends it for everyone**, and closing one leaves the rest at play and their person free (`one_who_leaves_leaves_the_game_going_on`): they say goodbye over a network made good again, so it is heard at once.
- An agent plays alone (`mcp.md`): its tools play a scene for seconds and tell what became of it, with nobody at the keys of either side.

## The Files pane

The Files pane and file pickers share a list. A background thread checks directory modification times
every half second, including roots that were missing, and rescans when one changes or Refresh is pressed.
The window takes a finished list without waiting. Hidden entries and symbolic links below a root are
skipped. A scan is bounded by `MOST_LOOKED_AT` and `DEEPEST`.

- **One folder at a time, as tiles** (`panels/files.rs`, `panels/files/tile.rs`): its folders first, then its files, each by name
  without regard to case, a tile the picture of what it is or a large icon on a sunk well, with a small badge of its kind where a picture hides it,
  and the name under it in two lines at most, ending in an ellipsis and whole in its hint (`the_files_are_listed_as_rows_or_tiles_and_nothing_said_is_cut_short_in_either`).
  A folder is one some listed file lies under, so the roots read as one tree, and a folder emptied of what is shown
  gives way to the nearest one above it that is not.
- **Tiles fill the width in whole steps of four points** (`tile_across`): as many columns as the size asked for
  allows, each widened to share what is left, so they are sharp at every scale. The size is a slider beside the
  toggles where the head has room; a list of rows (`SHOWS_ROWS`) is the other way to see the same folder, rows
  as the tree's are. Only the rows of tiles that are seen are drawn.
- **The folders stand in a tree beside the tiles** where the pane has the room (`Folders`, `panels/files/folders.rs`), the one shown marked: a press goes to
  one, its chevron unfolds it, and it takes a drop as a folder tile does
  (`a_folder_is_gone_to_by_the_tree_beside_the_files_and_unfolded_in_it`).
- **A folder opens on a double click** and the path above the tiles goes back up, the top named after the project or
  the scene's folder; where the path is too long its first folders give way to an ellipsis
  (`files_are_tiles_a_folder_opens_on_a_double_click_and_its_path_goes_back_up`). Searching lists every file whose
  path holds what is typed, from all folders, with its folder beside it in a list.
- **A click chooses, Ctrl adds or takes away one and Shift takes all between** the last one clicked and this one; a
  click on the room below lets go of all (`a_click_chooses_a_file_control_adds_one_and_shift_takes_all_between`). The
  choice is the pane's alone; Delete is of it while the list has the keys, and of the chosen entities anywhere else
  (`delete_pressed_among_the_files_asks_of_the_file_and_leaves_the_entities_alone`).
- **A file or a folder is deleted by its menu or by Delete** (`deleting.rs`), never without being asked (`Dialog::Delete`). The dialog says who names it, by file, line and
  entity, from the check of the whole project (*What is broken* below) and from the open scene as it stands unsaved
  (`what_the_open_scene_names_and_has_not_saved_is_said_too`), and cannot be answered before that is known. *Show them* lists them in
  the Findings pane and deletes nothing. Clips made of a model go along with it (`clips_made_of_a_model_go_along_with_it`). The scene that is open, a file
  with changes not saved and what lies among the sources and not in the project are refused.
- **What is deleted goes into the trash of the desktop** (`trash.rs`), that of the person's home or of the volume it lies on, with where it was, so a file manager puts it back;
  undo does not, and where there is no trash to be made it stays and that is said
  (`who_names_a_file_is_said_before_it_goes_and_it_goes_into_the_trash_once_that_is_answered`).
- **What is carried is carried as from a row**: a tile gives its `Load`, a folder tile and every step of the path take a
  drop into that folder, a file tile beside it and the room below into the folder shown. Held over a folder tile or a
  step of the path for `OPENS_AFTER`, a drag opens it, so a file is carried anywhere in one gesture.
- What kinds are shown is a menu in the head (`KIND_SHOWN`), all of them at first. The head is one row, two or three where the pane is narrow.
- **A scene shows the picture the hub keeps of it** (`picture_of_a_scene`), taken of the view as it was last saved or left, and its icon until there is one.
- **A tile of a picture shows the picture, one of a model the model, one of a video a still of it and one of a sky the sky** (`Pictured`, `pictured.rs`): fitted inside its
  well by its longer side, never stretched, on the sunk `INPUT` as the quiet backdrop, the well's corners round and the
  picture on whole pixels. A material is a ball that wears it (`materials.md`). Sounds, scripts, effects and fonts keep their icons, and so does every row of the list. A tile shows its
  icon until its picture is ready, and keeps it where the file cannot be shown, its hint saying why (`Unpictured`)
  (`a_picture_shows_its_icon_until_it_is_ready_and_then_itself_and_a_broken_one_keeps_its_icon`).
- **No frame waits for a picture.** A picture is read, decoded and shrunk to `MOST_TEXELS_ACROSS` on a thread of its own,
  under `MOST_BYTES_OF_A_PICTURE`; a model is drawn on another that holds the runtime's `Portraits` (`scene.md`), lent
  the device the frame is drawn with. Each does the newest asked first, so what was scrolled to comes before what was
  scrolled past, and only the tiles that are drawn ask. The frame takes what came and hands it to egui as a texture.
- **A video's still is some way in** (`of_a_film` of the runtime's `Portraits`, on the thread that draws models): a
  quarter of the way, `MOST_SECONDS_PASSED_OVER` at most, so it is not the black a film opens with, and the first where
  none comes from there. It is decoded as the video is played, under the same caps (`video.md`), waited for
  `LONGEST_WAIT_FOR_A_STILL` and no longer, shown as SDR through the display mapping a cutscene goes through, and not
  kept on disk (`the_still_a_video_is_shown_by_is_one_some_way_in_as_the_film_is_shown`,
  `a_video_is_shown_by_a_still_of_it_and_a_broken_one_keeps_its_icon`).
- **A sky is shown at an exposure of its own**, drawn small and kept as its portrait (`asset.md`) on the thread pictures are read on. It fills
  its well as a scene does, by its middle, since a sky is twice as wide as high
  (`a_sky_is_shown_on_its_tile_without_being_cooked_and_a_torn_one_keeps_its_icon`).
- **What is shown is held by path within `MOST_BYTES_SHOWN`**: past it, those least lately shown go first, never one shown
  in the frame before (`pictures_least_lately_shown_go_first_once_their_bytes_pass_the_budget`), and one shown again is
  asked for again. A file shown is looked at again at most every `SECONDS_BEFORE_IT_IS_LOOKED_AT_AGAIN`, a model with the
  files it links to, and asked for anew once any was written since; the picture before stays until the new one comes.
- **A model is drawn once and kept beside the library** as its portrait (`asset.md`), read back on every later open,
  so a folder of models drawn before shows at once
  (`a_model_is_drawn_once_kept_beside_the_library_read_back_on_the_next_open_and_drawn_again_once_changed`). As the pane
  goes the thread that draws is given up and waited for, as a stage's models are, so the device is never let go under a
  frame it is filming.
- `--picture` waits for the pictures its tiles asked for, `LONGEST_WAITED_FOR_PICTURES` at most, so a picture of the pane
  shows them.

## Dragging and dropping

Whatever is carried across the editor, from a pane or from another program, is one `Load` (`dragging.rs`): a file or a
folder of the Files pane, entities of the tree, a pack, or files from elsewhere.

- **egui carries what starts inside, the editor's own `Dragging` says what it would do.** A row sets the `Load` as egui's
  `DragAndDrop` payload when its drag starts, so egui keeps it, gives it up on Escape and lets it go on release. Files
  from another program never reach egui (below), and the inspector aims through a shared bench, so each frame
  `Dragging::begins` gathers either into one place under the pointer, every surface asks `Dragging::over` its own rect and
  `Dragging::aims` with what it would do (`Would`), and `Dragging::ends` draws the ghost and the hint above all. The first
  surface to aim in a frame has it; a drop is taken by the one that aimed.
- **What is seen**: the ghost beside the pointer with the icon and name of what is carried and how many more, the target
  outlined in `ACCENT` or a line between rows, and one line under the ghost saying what letting go does (`Does`), as
  *Place as a child of lamp*, *Set At*, *Move to props/*. A target that will not take it is dimmed and the line says why in
  `WARNING` (`Refused`); letting go there does nothing. Files from elsewhere show the icon and name of the first and how
  many more as soon as the platform names them (`FilesNamed`, `platform.md`), and *Files from elsewhere* until then, when
  every surface that takes files at all says that it would; once named, one is refused where none of them would be taken
  (`files_of_no_kind_are_refused_by_every_surface_as_soon_as_they_are_named`), and one let go before that is refused in the
  messages (`where_dropped`). Both stay whole inside the window at every size the pictures are taken at
  (`a_drag_in_flight_shows_its_ghost_and_hint_whole_in_every_window`,
  `files_carried_in_from_another_program_show_a_ghost_and_their_hint_whole_in_every_window`).
- **Escape gives the drag up and nothing changes** (`escape_gives_a_drag_up_and_nothing_changes`). **A drop is one deed**, undone whole.
- **The view** places a file where it is dropped, with the ring (below); a picture dropped on a surface is a decal on it
  (`decals.md`), on nothing a part of the interface, and a material is worn by what it is dropped on, in the
  view and on a row (`materials.md`). A sky stands nowhere, so none of the ring: let go anywhere over the view it is the
  `picture` of the scene's `[sky]`, as it is by a double click, Enter or *Set as the sky* in the Files pane (`sets_the_sky`,
  `a_sky_among_the_files_is_the_sky_by_its_menu_a_double_click_a_key_and_a_drag_each_one_deed`). It is one deed, which makes a `[sky]`
  where there is none and leaves what else one says
  (`the_rest_of_what_a_scene_says_of_its_sky_is_left_and_the_sky_it_has_is_no_deed`); the tree refuses it and says where to let it go. **A row of the tree** takes a file as a child and
  entities hang from it; a video so placed stands as a sheet where it is put and does not fill the screen
  (`a_video_dragged_onto_a_field_of_a_video_sets_it_and_onto_a_row_is_placed_as_a_sheet`); its top and bottom quarter take them right above or below it, under the same parent, with a line between the
  rows where they will stand (`a_row_dropped_between_two_rows_stands_where_the_line_was_drawn`). Onto a row they stand by
  their ids. The scene's row takes them to the root, by their ids, and what lies below the rows to the end of it. Where nothing would
  change the hint says so. **Alt+Up and Alt+Down**, and *Move up* and *Move down* of the menu, take what is chosen one sibling on
  under the parent it has, each parent's apart
  (`what_is_chosen_goes_up_and_down_among_its_siblings_by_the_keys`). What a search finds stays in the order of ids. Entities keep where they stand in the world, or with Shift
  their place as written; several chosen go together, a row not chosen goes alone and the choice stays as it was. One
  hung from itself or from what hangs from it is refused by name
  (`a_drop_that_would_hang_an_entity_from_what_hangs_from_it_is_refused_and_changes_nothing`). A closed row held over
  opens after `OPENS_AFTER`, and the list scrolls near its edges by `POINTS_A_SECOND_IT_SCROLLS`.
- **The inspector** takes a file on a field that names one of its kind (`names_a_file`: sounds, scripts, videos, models, materials, effects, the font of
  words, and the pictures of terrain, ground, strewn, picture, sprite and tilemap parts,
  `a_picture_dragged_onto_a_field_of_a_sprite_or_a_tilemap_sets_it_and_one_of_another_kind_is_refused`)
  and refuses one of another kind by the kind it takes. A font is for a field alone: the view and the tree refuse it, since
  it is nothing that stands in a scene (`stands_in_a_scene`,
  `a_font_dragged_onto_the_font_of_words_sets_it_and_is_refused_where_nothing_wears_it`). The inspector takes one entity on a field that names an entity, and on the Parent
  row of the heading, which hangs what is chosen from it and is shown for an entity at the root too, empty
  (`an_entity_dragged_onto_the_parent_row_of_an_entity_at_the_root_hangs_it_from_that_one`).
- **The Files pane** (*The Files pane* above): a file or folder dropped on a folder, a step of its path, or beside a file in
  it, is moved there (`Shelves::moving`): every name of it in the document follows in the same deed, and undo moves it
  back (`moves_what_was_undone`). A move is refused, saying which, where another scene, script or `project.toml` names it,
  where an entity is placed from it or a picture of it is painted unsaved, where the name is taken, into itself, or for
  the scene that is open. Entities dropped there are made a prefab in that folder, in the folder shown below the tiles, or in `scenes/` where
  that is the top, and it stands in for them (*The document* above); files from elsewhere are copied into that folder.
- **A pack** dragged from the library onto *In the project* of the Packs pane is added, as its button does.

### Files from another program

A file carried over the window from a file manager is taken by the view, the tree, the Files pane and a field that names
a file (`bringing.rs`).

- **egui is not told of them.** What it has for this names files and no place, and a pointer moved for it would light up
  everything on the way. `Carried` holds where they are in points, `Dragging` takes them from there, and a surface is under
  them where nothing lies on its rect (`is_under`). One dropped on a row is placed under it, on a folder copied into it.
- **Over the view the renderer is asked every frame what is there**, and a ring lies on it where the file would stand
  (`what_is_carried_over_the_view_is_shown_where_it_would_stand_until_it_is_gone`). Once dropped it is asked for that
  pixel alone, so a copy that takes long stands where it was dropped though the eye has moved on since
  (`a_model_dropped_in_the_view_stands_where_it_was_dropped_and_its_file_is_in_the_project`). It is placed as one from
  the Files pane is, each in a deed of its own, and not while something is dragged.
- **A file the scene can name already is named where it is**, beside the scene, in the project or among the sources. Any
  other is copied into the folder it was dropped on, or into the project by its kind, into `models/`, `sounds/`, `pictures/`, `scripts/`, `shaders/`, `videos/`, `fonts/` or `skies/`
  (`a_file_from_elsewhere_is_copied_by_its_kind_and_never_over_another`): one of the same bytes is used as it is, and one
  of the same name and other bytes gets a number, as does one that another beside the scene would hide.
- **A model that links to files gets a folder of its own** with all of them, so its links are whole and two documents that
  each have a `scene.bin` do not meet. A link that leads out of its folder, through a symbolic link as well, refuses the model
  (`a_link_that_leads_out_of_its_folder_refuses_the_model`).
- **What is not taken says why** (`NotTaken`): folders, symbolic links, what is of no kind, a scene from elsewhere, whose own
  files would stay behind, anything new where there is no project or in an exported game.
- **Copies are written through `write_through`, a mebibyte at a time, by one thread** (`Bringer`), so two files never choose
  the same name, the document last, so it is never there without what it links to. One that fails takes away what it
  wrote and the folders it made for it, and so does one given up as another scene is opened or the editor is left. Only
  folders that were not there before are taken, and only empty ones, so one somebody has put something in since stays
  (`Missing`; `a_copy_given_up_takes_the_folders_it_made_and_leaves_those_that_were_there`). The status bar says how far it is
  (`what_is_copied_is_told_in_the_status_bar_and_leaves_the_rest_of_it_whole`).
- **An undo takes the entity away and leaves the file**, as it would one that was there before.

## Shaping a terrain

The Shape tool works on the terrain that is chosen, or the one a chosen `ground` or `strewn` hangs from
(`shaping.rs`, `panels/shaping.rs`; how the ground follows is `terrain.md`).

- **Brushes raise, lower, smooth and flatten the heights, paint or unpaint where the chosen cover lies or plant
  grows, and pierce the ground or mend it.** Digits choose them, brackets and Ctrl with the wheel size them, Shift with either sets the strength; Ctrl held turns a
  brush round and Shift smooths. The wheel alone still moves the eye. What leads a brush without a pointer is in
  `editor-aloud.md`, for tiles too.
- **A pen presses the brush**: harder is stronger, or wider, or neither, as chosen in the bar (`ByPressing`), where the choice is shown once a pen
  has been near (`how_hard_a_pen_is_pressed_is_the_strength_of_a_brush_or_its_size_as_one_chooses`). Its eraser turns the brush round, on tiles
  too. `Face` tells the panes of it beside egui's own events (`AtHand`), as egui knows of no pen.
- **The pointer meets the ground itself** (`Ground::met_by`), not what is drawn at the pixel: it is answered in the same
  frame, plants and water do not stop it, and a test needs no window. The ring lies on the heights.
- **A press and its drag are one deed, Escape takes it back**, and what another program wrote waits until it ends.
  Raising goes by the width of the brush, a share of it a second, so a wide brush is not a weak one.
- **A cover or a plant with no `painted` picture gets one with the first stroke, in the same deed**
  (`what_is_painted_for_the_first_time_gets_a_picture_of_its_own_in_the_same_step`): as many samples as the heights, beside
  them, called after both. **It begins black when the stroke paints and white when it unpaints.** Without a picture the
  thing is already everywhere it may be, so on white a first stroke of paint would do nothing, and on black a first one
  that takes away would take all. The bar says so before the stroke.
- **A pierced hole is what the ring went over**, at once: Strength and Softness are greyed for `Sculpt::Pierce` and `Sculpt::Mend`, Control turns one into the
  other and Shift does nothing. They work on the terrain's `holes`, whichever of its covers is chosen; the first stroke of a
  terrain without any makes the picture beside its heights and names it in the scene, in the same deed
  (`a_hole_is_opened_undone_redone_saved_and_closed_again_by_a_brush`). The brush goes over a hole as if the ground were whole.
- **What cannot be shaped says why** (`Cannot`) in the bar, and a click still chooses: no terrain, the lowest cover, which
  lies everywhere, one more than can lie on it, a picture inside an exported game, mending what has no holes.

## Painting tiles

The Shape tool works on the tilemap that is chosen as it does on a terrain (`tiling.rs`, `panels/tiling.rs`; the map
itself is `2d.md`).

- **Five tools** (`Lay`), chosen by the digits as brushes are: a pencil, an eraser, a rectangle, a bucket and a picker.
  Ctrl held turns the pencil, the rectangle and the bucket into erasing, as it turns a brush round. Alt and a click
  picks the tile under the pointer whichever tool is held: Alt with a drag pans the flat view, and a click does not.
- **What is painted is a `Stamp`**: one tile, or a rectangle chosen by a drag over the palette or taken from the map by
  the picker, at most `MOST_ACROSS_A_STAMP` a side. One taken from the map keeps its empty cells and lays them as dots,
  so it lands as it was taken. A stroke lays it in steps of its own size from where it was pressed, so a stamp dragged
  repeats without overlapping itself; the rectangle repeats it from its first corner and the bucket from where it was
  clicked. Every cell a drag crosses between two frames is painted, not only those it was seen over
  (`a_stroke_paints_every_tile_it_crosses_and_is_undone_as_one`).
- **The bucket fills the tiles alike that touch where it is clicked**, along rows and columns, and stops at any other
  tile and at the edges of the map, which it never grows
  (`a_bucket_fills_what_is_alike_up_to_other_tiles_and_the_edges_and_a_rectangle_fills_its_own`).
- **Or it is a kind of tile** (`Brush`), chosen in the row above the palette: every tool lays it, each tile chosen by what lies
  beside it and its neighbours with it (*Kinds of tile* in `2d.md`), and the bucket fills what is alike by kind, not by number
  (`a_kind_is_laid_by_every_tool_and_what_lies_beside_it_follows`). Choosing a tile in the palette goes back to laying tiles as
  they are.
- **Kinds are made and marked there** (`panels/tiling/kinds.rs`): one is added in a layout a set is drawn in, from the tile
  chosen on, or empty, to be marked by hand; the one in hand is renamed and taken out beside it. While its sides are marked, each
  tile of the palette is nine squares, the middle one saying it is of the kind and the rest the sides it joins on, lit where they
  are marked, and beside it each other kind is a chip that says whether the one in hand joins it
  (`a_kind_is_said_to_join_another_while_its_sides_are_marked_and_undone_as_one_deed`); a drag marks or clears all it crosses as one deed
  (`a_kind_added_and_marked_in_the_palette_chooses_each_tile_by_what_lies_beside_it`).
- **Every tile of the palette shows how it feels** (`panels/tiling/feels.rs`): the line of a slope, a ceiling or a platform, the
  rungs of a ladder, a ring in the corner of what is open, and nothing on what is whole. While feels are laid the solid of each
  is filled over its picture instead.
- **A feel is laid by a click or a drag over the palette** (`Marks::Feels`), chosen in a row of its own: `open`, `whole`, `platform`,
  `ladder` and the slopes and ceilings of a whole tile and of the two halves of a gentle one, both ways. One drag is one deed,
  the text stays what is stored, and heights between are written in the inspector and kept
  (`a_feel_laid_by_a_click_or_a_drag_over_the_palette_is_written_as_text_and_undone_as_one`). **Text that makes no sense is said in
  the bar and no click touches it** (`how_tiles_feel_that_makes_no_sense_is_said_and_never_thrown_away_by_a_click`); a kind it
  names that is gone is said there too, and clicks go on around it
  (`a_kind_that_is_gone_is_said_in_the_bar_and_only_its_name_is_passed_over`).
- **Renaming a kind and taking one out keep how its tiles feel in the same deed** (`Says::followed_by`, *How tiles feel* in `2d.md`;
  `a_kind_renamed_or_taken_out_in_the_palette_leaves_every_tile_feeling_as_it_did_in_one_deed`). Where the text could not say
  it, as two feels for one kind, neither is written and the bar says why.
- **The pointer meets the tilemap's own plane** (`cell_under`), not what is drawn at the pixel, so it is answered in the
  same frame and a test needs no window. A stroke keeps the standing it began with, so a map that grows up or left under
  it is not met a frame late where its place has moved. The cells it would lay are outlined in `ACCENT`, the map's
  bounds faintly.
- **A press and its drag are one deed, Escape takes it back**, as a brush's: each frame that changes something writes
  `tiles`, and the place where the map grew up or left, under the stroke's `Hand`; a rectangle starts again each frame
  from the map as the stroke found it. The picker writes nothing and gives the pencil back when it is let go.
- **The palette lies in the bar of brushes**, as the terrain's sizes do, rather than in a pane or under the part in the
  inspector: it is wanted only while the tool is in hand and beside the map it paints, and the bar already floats,
  keeps its clicks from the view and fits every window. It shows the set in its own columns and rows, so a rectangle of
  it is chosen by a drag, each tile `TILE_SHOWN` points with its picture on a sunk well, scrolled past
  `SHARE_OF_THE_VIEW_A_PALETTE_TAKES` of the view's height or past its width. What is chosen is `CHOSEN` and outlined
  in `ACCENT`, and each tile is named for tests by its number, as *Tile 5*
  (`the_palette_shows_the_tiles_of_the_set_and_nothing_said_is_cut_short_in_any_window_at_any_scale`).
- **Its pictures are cut from the tileset's file**, read once for its path, the time it was written, `pixels` and
  `nearest`, shrunk to at most `MOST_TEXELS_ACROSS_A_SET` and handed to egui as one texture, each tile drawn by its share
  of it and read nearest where the map is. What the renderer holds is compressed for the device, as is the library's
  cooked copy, so neither is read back. A set that is not there or cannot be read says so in the bar, and painting with
  what is picked goes on.
- **What cannot be painted says why** (`Cannot`): tiles that cannot be read, more of them than `MOST_TILES`, a map not
  yet standing in the world.
- `--shapes pencil`, or erase, rectangle, fill or pick, holds a tile tool over the middle of the view in `--picture`, with
  `--selects` naming the tilemap.

## The panels

- **The inspector knows no part by name** but for which of its fields name a file and of what kind (`names_a_file`), the
  icon on its band (`of_part`), what a model wears (`materials.md`), and what `Moves`
  knows of a model, its clips, joints and variants, which are offered by name: it is drawn from the `Registry`'s `Field`s and their `Kind`s, so a part a game declares is edited like any other. What
  a part holds beyond its fields, as a script's variables, is drawn by the kind of the value. What the script
  itself declares and the scene leaves to it is there too, dimmed, as the script has it (`Offered`), and
  what the scene says that no script of it declares is in the colour of a warning. With
  several entities chosen it shows what they share and changes all of them; a label takes that colour where
  they differ. What an effect offers has rows below its part too, given by entities hung from it, and the band of `particles` makes an effect of them (`effects.md`).
- **A field of several files is a row a file and one more, empty** (`Kind::Files`, `inspector/any_of.rs`): each takes a file typed, chosen from its menu or dropped as a field of one does, and the empty
  one adds. Several dropped at once are all named, the first in the row they were dropped on
  (`files_dropped_on_the_file_of_a_sound_are_all_named_and_one_past_the_last_is_added`). The button at a row's end takes that file out, and Tab comes to it
  (`a_file_of_several_is_typed_and_taken_out_by_keys_and_each_row_has_a_name`) A field of several
  entities (`Kind::Entities`) is laid out the same, each row offering the entities of the scene.
- **A field a style gives is shown as the style has it**, dimmed, with a button beside its name that says which style and goes to it
  (`worn.rs`). Changed there it is said by the wearer, whose button then leaves it to the style again
  (`a_field_a_style_gives_is_shown_as_the_styles_and_one_said_here_is_left_to_it_by_a_button`). A field that may be nothing has
  its box beside the button, which says nothing over the style
  (`a_field_a_style_gives_is_said_to_be_nothing_by_its_box_and_one_no_style_gives_is_left_unsaid`). Styles are walked by the same
  `Styles::worn` the game goes by, over the scene as written, for one wearer chosen alone; what is missing is said under
  `wears`.
- **A key says beneath itself what it says** in the language the view is looked at in, with the values beside it, and in the
  colour of a warning when no table has it or only another language does
  (`the_inspector_shows_what_a_key_says_in_the_language_the_view_is_looked_at_in`). Which fields are keys, `is_a_key` says.
  egui has no letters of most scripts and does not run right to left, so words it cannot write are inked by the game's own
  shaping and fonts (`Stage::inks`) and shown as a picture (`Speaking`). While a key is typed the keys of the tables are
  offered under it with what they say, taken by a press or by the arrows and Enter (`panels/spoken.rs`,
  `keys_are_offered_as_one_types_and_taken_by_a_press_or_by_the_keyboard`).
- **The view speaks the language chosen under Display**, that of the project unless said; it is the bench's and not the
  scene's, holds while the game plays too, and no person's setting changes with it. What a table lacks beside the others is said among
  the messages as it is read (`Tells`, `keys_missing_in_a_language_are_listed_among_the_messages`), which a game played
  alone keeps to itself, and counted beside the language in that menu, the first of it under the pointer. After the languages of the project come the two made-up ones
  (`interface.md`, `a_made_up_language_is_offered_after_those_there_are_and_shows_what_is_in_no_table`). A table is edited as a file, and is no scene among them (`is_a_table_of_words`).
- **A field that names a sound or a video says beneath itself which languages lie beside it**, and which of those the project has voices in do not (`OfAVoice`, `Files::voices_of`), as the Files pane says
  of the file under the pointer and to a screen reader (`the_inspector_and_the_files_say_what_languages_lie_beside_a_voice`). A file that is the voice of another says of which. It is worked out as the files
  are listed, off the frame. *Voices* under Display has the view heard in one of them, that of the words unless said
  (`the_view_is_heard_in_a_language_of_its_own_and_offers_those_there_are`). The Timeline lays a cue out by the voice the view is heard in, whose length may not be that of the file named (`cutscenes.md`).
- **While a game plays, what it has made of a thing stands beside what the scene says** (`Beside`), in `SUCCESS`, each with
  a Keep: a field, a variable of a script as it runs, a part, all of the entity, and what the game made
  that the scene does not have. Three numbers go on below where the pane is narrow, never cut
  (`what_the_game_has_is_whole_in_the_narrowest_window`). Keeping is a deed of the document, undone while it plays too
  (`what_a_game_made_of_a_field_is_shown_beside_the_scene_and_kept_by_a_deed`), and neither changes the game, which has it so already
  (`what_is_kept_from_the_game_stays_in_the_game_as_that_is_undone`). Nothing is kept by itself. Only what is chosen is read of the
  world (`held_in_the_game`), and what the game made is looked for a slice a frame, with nothing chosen.
- **A place is kept as it was authored**, the `Place` and never the `Standing`, and tidied, so a body that trembles
  has not changed. It says where a thing is from its parent, so it is not kept alone where the game hung the thing from
  another, nor at all where the scene has no such parent or a joint holds it
  (`what_a_game_holds_is_kept_tidied_and_never_under_a_parent_the_scene_does_not_have`). What the game made is kept as a
  paste is, standing where it stood and hung from nothing. A game that went to another scene has nothing to keep.
- **What a game made without an id is kept as what it called is** (`MadeInTheGame`), told by its name or its parts and where it
  stands, those with an id before it. What has no `Place` and what goes by itself (`goes_after`, a sound till it is heard) is no such
  thing, and what hangs from another the game made comes along with it. Looking gives nothing in the game's world an id, or a game would
  go otherwise for being looked at: until it is kept it is told apart by an id of the editor's alone (`told_apart_by`), and in the scene
  it is called by the first part it has. It is not listed again while what was kept of it is in the scene
  (`what_a_game_made_without_an_id_is_kept_with_all_below_it_and_shown_no_more`).
- **A motion is played where it stands** under its part, without a game: `Preview` is the editor's alone,
  is not written to the document, and is over when something else is chosen
  (`a_motion_is_seen_at_any_moment_without_a_word_of_the_scene_changing`). A layer is looked at by its own motion over the
  others, and a mark by the clip it marks, whichever the figure is written with; `MARKS_THIS_MOMENT` under a mark sets it
  to the moment shown, in one deed
  (`a_layer_is_looked_at_by_its_own_clip_and_a_mark_by_its_own_and_put_where_that_is_held`).
- **Particles play while they are chosen**, or while what they hang from is, and stand as they begin otherwise
  (`lets_particles_go`, `particles.md`).
- **A part is read from the top down**: its band is its icon, its name and what acts on it, then its fields in the groups `part!` arranges
  them in (`scene.md`), each under a small title that folds it; a group that is folded at first stands open where a field
  in it is set (`a_group_of_fields_is_folded_and_stands_open_where_one_of_them_is_set`). What a scene seldom sets is so
  one press away and never in the way. Place, then the sky, come before the other parts (`COME_FIRST`).
- **What is set is told apart from what is not**: the label of a field the scene says is `TEXT`, of one left to its usual value `QUIET`, and a button seen as the
  row is pointed at puts it back to what it is unset, in one deed (`a_field_set_is_put_back_to_what_it_is_unset_in_one_deed`). A
  label's hint is the line `part!` has for the field.
- **Properties stand in two columns that do not move** between entities or kinds of value
  (`labels_and_values_begin_where_they_began_whichever_entity_is_chosen`): the label, then the value, a number
  without digits it does not need, its unit dim after it. What acts on a row (a tick that sets it, a file's menu, back to the script or the
  style) stands at the row's end, so a label has its whole column and each that a part declares is whole in the narrowest window
  (`every_label_of_every_part_is_whole_in_the_narrowest_window`). A number whose range is usual or its only one is filled up to where
  it stands from its zero, which is marked where it lies within (`number_between`); typing goes past what is usual, to what the kind allows.
- **A text of several lines is shown as lines** (`lines`): a grid of tiles or a sheet of clips in the code face, unwrapped so its columns
  stand under one another, scrolled past six, and Enter in it adds one
  (`a_text_of_several_lines_is_shown_and_typed_in_as_lines`). A text of one line becomes one by Shift+Enter, at the caret, in the
  fields read line by line or shown as they are written (`may_be_of_lines`), whose hint says so; any other takes no second line
  (`a_second_line_is_begun_where_the_caret_stands_in_a_text_that_may_be_of_lines`).
- **"Add part" is searched as it opens**, by what a part is called and what it is for, and Enter adds the first
  (`a_part_is_found_by_what_it_does_and_added_by_enter`).
- **A colour field is one control**, sunk as a number is: a swatch at its left, the three channels after it, and the
  picker opens from a press anywhere along it
  (`a_colour_field_is_one_control_that_opens_its_picker_from_anywhere_along_it`).
- **A colour is picked in the editor's own picker** (`picker.rs`), since egui's reaches BT.709 alone. Its strip and square are
  hue, saturation and value of the working primaries along the sRGB curve (`colour.rs`): what a colour field may hold is
  the cube of those primaries, so every point of the square is a colour it takes and none it takes is missing, where the
  edge of a perceptual space would run across the square and bend with the hue; the curve keeps the steps even enough to
  the eye. The numbers are the field's own, linear, as the scene writes them.
  - A solid line parts what BT.709 holds from the rest and a dashed one what the display does, left out where they are one.
    The display is what the window's pixels are described as (`Around`'s `display`), as bright as its headroom; a picture
    of the editor has none and is taken for BT.709. Near black the lines run out to the side, since nothing is told
    apart there.
  - Opening, reading and tabbing through it changes no digit, nor does leaving one of its numbers as it was shown
    (`a_colour_past_bt709_is_opened_read_and_closed_without_a_digit_of_it_changing`). What is dragged is kept to four.
  - A drag is one deed. Escape takes it back, or gives up a number being typed, and only the next one closes the picker
    (`escape_takes_a_drag_in_the_picker_back_first_and_closes_it_after`). The hue is kept through grey and black while it
    is open.
- **A text is taken when it is finished**, not letter by letter, or each letter of a file's name would
  send the stage looking for it.
- **What a frame costs is what the device took over each pass** (`Costs`), handed on by the session as the
  renderer measured it (`Around`'s `timed`, the same `capture --times` prints), and above them as large figures the frame as a whole,
  how many meshes were drawn, outside the view and hidden, and under the pointer how many clusters and triangles that came to (`Around`'s `culled`). Passes of one name are one
  cost, in the order they run, each averaged over the last frames, and one that no longer runs fades and goes. What other eyes were drawn in the frame
  are one cost together, `other eyes` (`Eyes::took`).
  A picture has no session to time, so with the pane in front `--picture` films a few frames as played first,
  and so it does for the graph.
- **How many rays each traced pixel cast is told beside it**, as a figure of its own: the mean, the most and
  the total, each averaged over the last frames while they come, and gone once they stop (`Costs`, `Cast`). The renderer
  counts them (`render.md`) only while the pane is in front, as the graph is asked for, so nothing is spent otherwise
  (`the_rays_each_pixel_cast_are_asked_for_only_while_the_costs_are_seen_and_told_beside_the_frame`). `--picture` counts
  them for the Costs pane as it films the frames it times. They are the frame's own count; the picture of rays (the
  `Rays` aspect of the view) is a mean over the last few frames, so it reads steadily where the pane's numbers read each frame
  (`render.md`).
- **What a frame's graph did is told by the `Graph` pane** from the `Account` the renderer hands over (`render.md`), which is
  asked for only while the pane is seen, so it costs a frame nothing otherwise
  (`the_graph_of_a_frame_is_asked_for_only_while_its_pane_is_seen_and_told_whole`). Passes stand in the order they ran
  with the time of each, averaged while the same passes run, and after them what was dropped and why; one unfolds into what it
  reads and writes and what each waits for. Pictures and buffers stand by when they are first used, each on a lane as
  long as the frame: its life, where it is written and read, and the others that lie in its memory.
- **A picture clicked in that pane is seen in the viewport as it was right after its pass** (`peeks_at`): a pass shows the
  first it writes, what it touches shows the version it touched, a row of *Pictures* the last one written. It is kept as
  its `Spot`, so it stays chosen from frame to frame, is named in the pane's head with a way back to the world, in the
  colour of a warning where no pass writes it any more, and the world is seen again while the pane is hidden
  (`a_picture_chosen_in_the_graph_is_peeked_at_until_it_is_let_go_or_its_pane_is_left`). Buffers and what was dropped
  have nothing to show, and neither has what an earlier frame left.
- **What is broken over the whole project is the Findings pane** (`panels/findings.rs`), brought up by *Check project*, by its name, by *What names it* of a file and from the dialog
  that deletes. It is laid out in no workspace, since it is looked at now and then, and is shown in the one that is in front, among the tabs messages are in
  (`a_pane_laid_out_nowhere_is_shown_in_the_workspace_one_is_in`).
  - Broken first, then what nothing names, then what is larger than it need be, each sort with a count that hides it. A row goes to the line of a script, to the
    entity, opening its scene first where it is another, or to the file (`what_is_broken_over_a_project_is_listed_and_a_click_goes_to_what_says_it`). Nothing there deletes or mends.
  - **It is worked out by `Uses::of` (`scene.md`) on a thread of its own** (`checking.rs`), and only while the pane or the dialog asks for it: a frame only looks whether it
    has come. What it was worked out of is kept beside it (`AsItStands`), so it is asked for anew once a file came, went or was written, and what was found before is shown meanwhile
    (`findings_follow_what_is_mended`). It reads what is saved.
- **What git says of the project is the Git pane** (`git.md`), and a changed file is marked by its letter wherever it is
  named.
- Errors of a panel, and whatever is logged, go to the messages pane (`log.rs`, `panels/messages.rs`); only a window or a
  renderer that failed ends the editor. Errors, warnings and notices each have an icon and a count that hides them, the rest is
  searched, and a row copies itself (`messages_are_told_apart_by_what_they_are_sought_and_copied`).
- **A crash of the editor is written down as a game's is** (`scene.md`, *Crashes*), in `crashes/laurus-editor`, and
  the next start says where in one line of the messages pane, with no dialog
  (`a_crash_of_the_editor_is_written_beside_the_saves_and_told_as_it_starts_again`).

## The Scripts pane

A script is written in a pane of its own (`Writing`, over `Scripts` on the bench), at the right of the view, so the scene
it acts on is seen while it is written. It opens from the Files pane (right-click, Open), from the band of an
entity's script part in the inspector (`OPENS_THE_SCRIPT`), from `--script file.rhai` and by `opens_a_script`, found
beside the scene, in the project or among the sources and never outside them (`script_at`).

- **The pane takes room only while it is open** (`is_open`, `WhereWritten::settles`): opening a script shows it, closing the
  last one gives the view its room back, and *Scripts beside the view* in the Edit menu shows it with no script open,
  for the reference, or puts it away with its scripts kept
  (`a_script_opens_beside_the_view_and_the_view_has_the_room_back_once_it_is_closed`). Where a person has dragged it
  among the tabs of other panes it is a tab like them and always there.
- **Where a window is too narrow for both** (`LEAST_FOR_BOTH`) it is a tab of the view until there is room, and the
  arrangement kept still has it beside
  (`scripts_with_no_room_beside_the_view_are_a_tab_of_it_until_there_is_and_are_kept_beside_it`). The reference stands
  beside the text, and under it in a pane narrower than `NARROWEST_FOR_BOTH_ACROSS`.
- **A script is a `Tab`, not a deed of the document**: each keeps its own undo, a gesture at a time
  (`a_tab_undoes_a_gesture_at_a_time_and_its_faults_follow_the_text`), with the pane's own keys for it, so Ctrl+Z
  in a script never undoes the scene. One over `MOST_BYTES` is refused. Its name carries a dot while it is unsaved.
- **Ctrl+S saves the script while one is typed in**, and the scene otherwise. It is written as every file is
  (`write_whole`), and a script that will not write stays unsaved and says why. Closing a tab, closing the scene and
  leaving ask first about every unsaved script (`ScriptsUnsaved`), Save or Discard then going on
  (`work_unsaved_in_a_script_is_asked_about_before_it_is_closed_or_left`).
- **What is saved is played at once**: the editor reloads nothing itself. The stage follows the file as any file
  is, sees it written again within a quarter second and takes it up as `script.md` says (*Files*), so a game played
  in the editor goes on with the new text
  (`a_script_saved_is_written_through_a_rename_and_taken_up_by_the_game_played`).
- **Everything the pane knows of a script comes from `Scripting`** through `laurus-script`, which names no rhai type,
  so it never disagrees with what runs. A text is lexed once (`Lexed`) for its colours and for everything asked of it in
  the frame (`Read`), and lexed again when it changes.
- **Completions** (`offered`, in `laurus-script`, since the console of a game offers the same, `making.md`): after a dot the members of what is before it and the verbs that take it, as far as it can be told (`me`, `this`,
  what a verb gives, a hook's parameter, a variable by its first value, a part, an item of a list); after `fn` at the
  top the hooks not yet written, whole; inside a part's table its fields; elsewhere the verbs, the functions the script
  reaches and the variables it sees, and at the top the hooks. Up and Down choose, Enter or Tab take, Escape closes; nothing
  is offered inside a text or a remark.
- **A function of a file a script uses is offered, hinted, said and gone to as its own are** (`functions_reached`), and says
  whose it is. Which those are is worked out as `script.md` says a play does (`Reached`): from the script outwards, each file
  once however they use each other, hooks left out, no more than `MOST_TAKEN`; of one name and as many arguments the
  script's own, then the file named first; and a call is matched to the one that takes as many as it is given
  (`a_function_of_a_file_used_is_offered_hinted_told_and_gone_to_through_a_ring_of_files`,
  `a_function_of_the_same_name_in_both_is_the_scripts_own_where_it_takes_as_many`). A file open in a tab counts as it is
  typed there, saved or not.
- **One called by a dot, `me.goes_to(1)`, is offered, hinted, said and gone to as well**: after a dot stand those whose body says
  `this` (`is_of_what_it_is_called_on`), where what is before the dot is an entity or cannot be told; and as in a play one that takes as many as
  are given comes before a member of that name (`function_called_on_what_is_before`,
  `a_function_called_by_a_dot_is_offered_hinted_told_and_gone_to_as_one_called_without`).
- **So is a verb of the engine** (`verbs_by_a_dot`): one whose first argument takes what stands before the dot, offered and
  hinted without that argument, and said and gone to (its entry in the reference) as one called without a dot. It comes
  after what a play takes first: a method of that name, and a function of a script taking as many as are left. What
  cannot be told stands for an entity, and is offered verbs only once a letter is typed, or a number would list them all
  (`a_verb_of_the_engine_called_by_a_dot_is_offered_hinted_told_and_gone_to`,
  `a_verb_is_offered_by_a_dot_only_where_its_first_argument_is_what_stands_before_it`). What a verb called so gives is
  what follows it in the same way.
- **A script of a pack is read and never written**, since what a pack holds is the same for everyone who has it: its tab takes no
  typing, says whose it is and offers *Copy into the project*, which writes it among the `scripts/` under a name that is free and
  opens that, while what names the pack's goes on with the pack's (`copied_into`,
  `a_script_of_a_pack_is_read_and_never_written_and_a_copy_in_the_project_is_edited`).
- **Files are looked at on a thread of their own** (`Shelf`), twice a second and at once when another is asked for, never in
  the frame: those used, by the name a script says, and those open. What is told is a whole file or that there is none, so
  one written again, gone or back is taken up as it is
  (`a_file_used_is_followed_as_it_is_written_goes_and_comes_and_as_it_is_typed_in_a_tab`).
- **A script open follows its file** (`hears_of_its_file`): one not edited takes the new text as a step that can be undone;
  one edited keeps what was typed and the messages say that saving writes over the other; one whose file went is unsaved
  until it is saved again
  (`a_script_open_follows_its_file_until_it_is_edited_and_is_unsaved_once_that_is_gone`). A look begun before the last save
  is passed over (`what_was_read_before_a_script_was_last_saved_does_not_undo_it`).
- **A verb's arguments are hinted as they are typed** (`hint_at`): the first form of it that takes as many as are
  written, what it gives and what it does, the argument at the caret underlined. **Pointing at a verb, a hook or a member says it** (`told_at`): its forms, what it does, takes and
  gives, and its example coloured.
- **Faults are found without running anything**, a moment after typing stops (`WAITS`), in the frame for a script
  shorter than `LARGE` and on a thread of its own above it (`Checking`), its answer taken only if the text is still the
  one it was asked of (`a_large_script_is_checked_on_a_thread_of_its_own`). Each is underlined where it is, its span
  following the text as it is edited until it is checked again, and listed under the text; a click goes there.
  A `use` of a file that is not there, or that itself uses one that is not, is among them (`Lacking`).
- **What the running game finds wrong stands on its line beside those** (`Flaw`), in the tab of the file it is written in,
  used or not, with the hook and the entities it went wrong for. It was found in the text saved, so its place is sought
  there and carried over to what has been typed since
  (`what_the_game_found_in_the_text_saved_is_shown_where_that_stands_in_the_text_typed_since`); what has no line, as a budget
  run out, stands on the name of its hook. It outlives the play, so that it can be mended, until its file is saved or the
  scene is played again
  (`what_the_game_finds_wrong_is_shown_on_its_line_in_the_file_it_is_written_in_until_that_is_saved`).
- **F12 or Ctrl+click goes to a definition** (`goes_from`): a function or a variable of the file is selected there,
  seen from where it is used; a function of a file used is selected in a tab of that file; a verb, hook, handle or part opens its entry in the reference beside the text, drawn from
  `Scripting` as `laurus scripting --reference` is, searchable, the entry marked and scrolled to
  (`a_name_defined_in_the_file_is_gone_to_and_one_the_engine_knows_opens_its_reference`). Ctrl+F finds in the text.
- **A text of Slang that works out a material is written here too** (`Tongue`, `materials.md`): a tab like any other in what it keeps, asks and
  follows, and in its colours, its search and its reference, which is then of the vocabulary and the values the project shares (`scripts/slang.rs`). That table is written by hand and held to
  the vocabulary's own text (`everything_the_vocabulary_offers_is_told_and_nothing_it_does_not`), so a word added there is told
  here or a test fails. Its faults are the compiler's own, asked for on a thread of its own with what other tabs hold unsaved. It has no marks, and neither hints of
  arguments nor going to a definition in the text.
- Tab indents by four spaces and Enter keeps the indent of its line. The pane holds the look of the rest
  (`nothing_said_in_the_scripts_pane_is_cut_short_in_any_window_at_any_scale`).

## Marks and standing still

A line of a script is marked to stop at, and a game played here stands still there (`script.md`, *Standing still at a mark*). It can be a
line of a script of a pack too.

- **A mark is a dot in the margin**, set and taken away by a click beside the line or F9 at the caret; the line must run, or the next one of its function
  that does is marked, and where none does the messages say so
  (`a_line_is_marked_by_the_pointer_in_the_margin_where_something_runs_and_nowhere_else`). A mark that asks something first has a hole in it, one whose condition is wrong is in
  `WARNING`.
- **What a mark asks first is typed under the text** while the caret is on its line, or after Shift+F9. It counts once it is left or
  Enter is pressed, so a game never stops at half of it, and Escape there gives up what was typed and not the game
  (`what_a_mark_asks_first_is_typed_holds_the_game_to_one_entity_and_is_said_where_it_makes_no_sense`). What is wrong with it stands among the faults.
- **A mark follows its line** (`lines_led`): the lines of two texts are matched as a diff does, so it holds for a letter typed, a line
  above and a whole file written by something else, and it goes only with its line. The same leads a mark to the text the game runs (`text_played_of`), which is not
  the text typed since; a line the game has not got yet stops nothing until it is saved.
- **Marks are this person's**: in `editor.toml` by the script's path, never in the project
  (`marks_are_kept_between_sessions_as_the_file_has_their_lines_and_are_not_written_in_the_project`).
- **Where it stands** (`Stood`): the script of that line comes to the front with the line banded, above the text are the hook, whose it is and the four ways to go
  on, and under it the calls and what is held, beside each other or over one another as there is room (`panels/scripts/standing.rs`). Another call shows its line
  and what it holds. The focus stays where it was, so what is held can be watched from step to step.
- **The game gives the keys back as it stands** and has them again once it runs on, if it had them
  (`a_key_held_as_the_game_stood_still_is_let_go_and_the_game_has_the_keys_again_as_it_runs_on`). What the game wishes for (another scene, a save) waits until then.
- F10 goes to the next line, F11 into the call, Shift+F11 out of it. Escape and the Stop button stop the game. All are commands of the
  palette and stand in `HELD`.

## The keys of a project

- **The project's settings show every action its game asks for and edit `bindings`** (`OfTheProject`): what scripts
  ask for first, then the engine's, each rebound, given another key, reset or, where it is the project's own, removed.
  A binding is one chip: a press binds it anew, its cross takes it away. An action the project sets is heavier than one left to the engine, and a key two actions share is in `WARNING`.
- **`laurus-input` reads and writes them, the editor never does** (`Making`, filled by `making_of`): the dialog
  shows what a play would hear, and only what differs from the engine is written, side by side of a pair.
- What is written as nothing the game asks for makes a play leave out every key of the project, so it is said there
  with a way to take it out (`what_is_bound_to_nothing_is_told_and_can_be_taken_away`).
- While a key is listened for it reaches neither the editor nor the game, and Escape ends the listening, not the
  dialog. `project.toml` is written by Save alone and is no deed of the scene's (its packs are, *Packs*), so it is taken back by
  leaving the dialog (`the_keys_of_a_project_are_shown_bound_added_and_taken_away`). Saving calls `reload_bindings` in the
  same frame, so Controls follows additions, resets and removals even before playing.

## The language of a project

- **The project's settings choose the language a game is made in and a font for each script** (`Lettering`): the languages are those of
  the Settings, a script is offered as one of them is written in it (`scripts_written_in`), those Inter has no letters of
  first, and a font is one of the files of the project's folder. What the project names and nobody has is shown as it is written, in `WARNING`
  (`a_language_and_a_font_a_project_cannot_have_are_shown_as_they_are_written`). A script none of the languages takes is named in the file.
  The font of the subtitles (`video.md`) is chosen beneath them, or left to be the engine's.
- Written by Save as the keys are, and the open scene speaks the language at once, whether it plays or not
  (`the_language_and_the_fonts_of_a_project_are_chosen_in_its_settings_and_spoken_at_once`).

## Packs

- **The Packs pane lists the packs of the project and of the person's library** (`panels/packs.rs`): those the project
  uses in their order, those it keeps and does not use, then the library's, but for one of a name the project has. One
  chosen shows beside the list, or under it in a narrow pane, its picture, what it holds by kind, where it came from and under what licences, from its manifest and
  its index, and offers to be added or taken out.
- **Adding and taking out are deeds of the document** (`uses_packs`): a pack added is kept in the project first, and the
  deed holds the packs used before and after, so undo and redo put either back. What the packs became is written to
  `project.toml` at once and laid in the same frame (`take_the_packs_if_changed`), since the stage and an export read
  them from there (`a_pack_is_added_to_the_project_and_taken_out_again_as_deeds_that_are_undone`). Undo leaves the
  file kept, as it leaves a file brought. A model of a pack taken out stays in the world being edited until the scene is opened
  again, as one whose file went does (*Files written again* in `scene.md`); what is opened anew finds it missing.
- **A pack that cannot be linked is copied by the thread that brings files in** (`begins_a_pack`), with its share in the
  status bar as a file's is, and becomes a deed when its copy is there
  (`a_pack_that_must_be_copied_is_added_once_its_copy_is_there_and_no_frame_waits_for_it`). Until then the pane says so in
  place of its button, asking again does nothing, and opening another scene or closing the editor stops it.
- **One whose maker gives it no picture shows some of what it holds**: four of its models, or of its pictures where it has no
  model, spread over its files, as their tiles in the Files pane show them and through the same `Pictured`
  (`a_pack_without_a_picture_of_its_own_shows_some_of_the_models_it_holds`). They are drawn when the pack is chosen and never put
  into it, so a pack made before has them too.
- **The Files pane lists what packs hold where they are read** (`the_files_of_a_pack_laid_in_a_folder_are_listed_where_they_are_read`),
  so a model of a pack is placed as one of the project is.

## Free assets

The Free assets pane (`panels/free.rs`) looks through what Poly Haven and ambientCG give away and brings what is picked into the
project (`fetch.md`). It draws its tiles as the Files pane does (`Tile`), and what is in the project already is a `Load` of a file
as one from there is.

## Graphs of motion

The Motion pane (`panels/motion.rs`) edits the graph of the model chosen, or of the model above a state, way, gait or
value chosen; it stands below the view in the workspace that animates.

- **What it shows is read from the document, never from the world** (`Chart`, `graphing.rs`, which names no egui): the
  states, ways, values, spaces and gaits under the model, by graph. A state that plays a graph or a space opens it on a
  double click, and the head is the path to it, each step a way back (`Opened`, `path_to`).
- **Every edit is one deed of the document** through the free functions of `graphing.rs`: a state made, renamed (its
  ways follow), moved, deleted with its ways, begun with, where a state a hand wrote without a name
  has no ways, a way that names none being one from any state
  (`a_state_without_a_name_is_named_and_deleted_and_ways_from_any_state_stay_as_they_were`); a way drawn from a state's edge to another, changed, deleted;
  a sample added, dragged, removed (`each_edit_of_a_graph_is_one_deed_that_undo_takes_back_and_redo_does_again`).
  A drag is one deed when it is let go. A name is checked as it is typed (`Misnamed`).
- **Where a box stands is the state's `x` and `y`**, so a layout is kept by a save. A state without them is laid on a
  grid by its order, and keeps where it is put once moved
  (`a_graph_written_before_its_boxes_had_places_keeps_them_once_moved`).
- **A graph is framed to the canvas it has**, on open and each time the canvas is resized, at the zoom that fits it between
  `READABLE_ZOOM` and `MOST_FITTED_ZOOM`, so a few states are neither small in a tall pane nor absurdly large. A pan or a
  zoom by the person ends the following: a resize leaves what they set until the button *Fit it in the view* frames it
  again (`a_graph_follows_the_canvas_as_it_is_resized_until_the_person_zooms`).
- **A condition is read as it is typed** (`fault_in`): the clause that cannot be read is underlined and what is wrong
  with it said below, and it is not written until it reads; what is written is the condition as `Condition` writes it
  (`a_condition_with_a_fault_is_refused_and_the_fault_is_found_where_it_is`).
- **A space is drawn as its plane**, or its line where it has no `y`: the samples as points named by their clips, the
  triangles the runtime shares by (`triangles_between`), and where the posture stands. A sample is dragged for its `x`
  and `y`, tidied to the span the drag began in.
- **A repertoire says what it chose and why** (`panels/motion/matched.rs`, `motion.md`): opened from a state that plays it or
  as what the motion plays, while a game plays or values are tried it shows the clip and where in it, what each thing it
  weighs costs now, and over that a bar of what the moment it left cost
  (`the_pane_says_which_clip_a_repertoire_chose_and_what_each_thing_it_weighs_cost`). Chosen, its weights are beside, each
  change one deed. Tried by hand it goes by `along` and `across`; `scenes/roams.toml` with `--pane motion --selects legs --plays`
  shows it.
- **Values are tried by hand without a word of the scene changing**: with Try on, each `value` is a slider, a switch or a
  Fire, and a click on the plane sets the space's two; the stage is handed them (`tries_on`, `Stage::tries`) and the
  model goes on alone in the edited world, as a game would play it (`GoesOnAlone`). Trying stops when the pane is hidden,
  a game plays or another model is chosen, and what was tried is put back as the document has it
  (`a_value_tried_moves_the_model_as_a_game_would_and_leaves_the_scene_as_it_was`).
- **While a game plays, the pane is live** (`graph_of`): the state it is in is outlined in `SUCCESS`, a way still easing
  carries a dot along it, the point moves on the plane, and the values are read as the game has them and not given
  (`the_pane_follows_the_state_a_game_switches_to_while_it_plays`).
- **No node-graph crate**: those draw pins and wires for data flowing, not states with conditions on their ways, carry a
  look of their own against *The look*, and are tied to one egui; the boxes and arrows are the painter's.
- `scenes/figure.toml` is a graph with a graph within it and a space of four gaits, to look at it with
  `--pane motion --selects sets-off`, `--selects steps` or `--plays`.
- **There is one canvas for states and what leads between them** (`panels/canvas.rs`): it is told boxes and lines (`Boxed`,
  `Line`), what to call them (`Words`), which is chosen and which one is in, and answers with what was `Asked`, never touching the
  document. The Motion pane and the Mind pane both draw by it, with the rows beside it in `panels/canvas/side.rs`, so neither has
  a box, a wire or a condition field of its own.
- **Nodes with sockets are drawn on the same canvas by `panels/canvas/wired.rs`**: how it is moved, zoomed, framed, gone through and moved in by keys is the one `Canvas` of both, and
  only the boxes, sockets, wires, grid and map are its own. The Nodes pane uses it, for materials (`materials.md`, *On the canvas*) and for effects (`effects.md`, *On the canvas*). A word there is never cut sideways: it
  shrinks no further than can be read and is left out where the zoom has no room for it
  (`the_nodes_are_drawn_in_every_window_with_nothing_cut_short`).

## Graphs of minds

The Mind pane (`panels/mind.rs`) edits the mind (`minds.md`) of the character chosen, or of the one above a state or turn chosen, on the
canvas of motion's graphs; it stands beside Motion in the workspace that animates.

- **What it shows is the document's** (`Chart`, `minding.rs`, which names no egui): the `intent`s under the character as boxes that say
  what each does, its `turn`s as arrows, and each `then` as an arrow too, saying when it is gone along. That one is no thing of its own,
  so it is changed at its state and not chosen or deleted by itself.
- **Every edit is one deed** through the functions of `minding.rs`: a state made, renamed (its turns, every `then` to it and a `mind` written to
  be in it follow), moved, begun with, deleted with its turns and every `then` to it; a turn drawn, changed, deleted
  (`each_edit_of_a_mind_is_one_deed_that_undo_takes_back_and_redo_does_again`,
  `a_state_of_a_mind_made_named_moved_joined_and_deleted_is_a_deed_each_that_is_undone`). A character that walks and has no mind
  is given one with a state to begin in, in one deed (`a_walker_is_given_a_mind_in_the_pane_and_one_undo_takes_it_away`).
- **While a game plays the pane is live** (`Stage::mind_of`): the state it is in is outlined in `SUCCESS`, a dot runs along the turn that brought it there,
  and beside stand how long it has been in it, what it came by, and what it sees, hears and last did
  (`the_pane_and_the_view_follow_a_mind_while_a_game_plays`).
- **A mind is tried by hand without a game** (`Tried`): one says what it sees, hears, is told and has done, a double click puts it in a state, and
  the same `States` a game asks says where it turns. Neither the scene nor the edited world is touched, so nobody walks, and it is over when
  another is chosen or a game plays
  (`a_mind_tried_by_hand_walks_its_graph_and_leaves_the_scene_and_the_world_as_they_were`).
- **What a chosen mind senses is drawn in the view**, while editing and while a game plays (`panels/senses.rs`): how far and how wide it sees from its eyes, how
  far it hears as a fainter ring, a line in `SUCCESS` to whom it senses now, and marks where it last saw or heard one and where it goes. `senses.rs` makes the
  lines, with no egui (`what_a_mind_sees_is_drawn_as_far_and_as_wide_as_it_sees_and_what_it_hears_all_round`), and they are cut by depth as a solid's are.
- `scenes/watch.toml` has one mind laid out and one left to its order: `--pane mind --selects guard`, `--selects patrol --plays`.

## The timeline of a cutscene

The Timeline pane (`panels/timeline.rs`) lays out, plays and edits a cutscene (`cutscenes.md`). Its ruler is the profiler's:
`Scale` and what zooms and moves it are in `along.rs`, which both draw by.

## Clips made of others

The Clips pane (`panels/clips.rs`) makes, cuts and keys clips of a model, and the view poses its joints meanwhile: *The Clips pane* and *Posing in the
view* in `motion.md`. `--pane clips --selects <a figure>` shows it, with `--clicks` on its ruler to stand at a moment.

## Without a pointer or without sight

Every pane is gone through by keys and told to a screen reader (`editor-aloud.md`). A new pane gives its rows and what it
paints a name and a way by keys, or a test there fails.

## Testing and looking

- `editor/tests.rs` drives the whole editor through `oversees` with platform events and a stage, and no
  window: clicks, drags, shortcuts, playing, what is asked before unsaved work is lost.
- **A test asks for its device through `a_device`**, which gives none where `LAURUS_GPU` is `skip`, and the
  test returns. `Driven::new` and the other ways to make one pass the none on, so a test begins
  `let Some(mut driven) = Driven::new("name") else { return };`. A hosted runner has no GPU, so a test that
  opened one itself would fail there; `no_test_of_the_editor_opens_a_device_but_through_the_one_that_asks_for_skip` holds it.
  The program itself opens one for `--picture` and for the pictures an agent asks for (`mcp.md`), and nowhere else.
- **A test reads what was drawn**: `Face` keeps every word of the last frame with where it was laid out (`said`), the
  names of what has no words among them, and the words a clip rect cut sideways (`cut_short`).
  `editor/tests/looks.rs` holds the look to its rules with them, at every window and scale it promises.
- `laurus-editor <scene> --picture file.png [--size WxH] [--scale times] [--selects entity] [--shapes brush] [--pane name]
  [--peeks pass.picture] [--picks part.colour] [--script file.rhai] [--plays] [--joined count] [--project] [--hub] [--crashed]
  [--pad name] [--language code] [--voices code] [--workspace name] [--views count] [--finds text]` draws it into a file, with several entities selected where
  `--selects` is said more than once and a material open in the inspector where it names the file of one, with a brush held over the middle of the view, a pane brought to the
  front, a script open in its pane, a picture of the graph chosen in its pane, the picker open over a colour of what is selected, the scene played for a second first, by as many who join it as well, in a language of its tables,
  in a workspace, with the palette open over it and a text sought,
  the project's settings open over it, the question after a crash (`stopped_before`) or the hub instead of the scene, a pad of a
  name plugged in that the system does not know, with what this person's editor remembers read and never written (`recalling`),
  at as many pixels a point as a display would ask for.
  Every change to how it looks is looked at this way, drawn as a window that draws its own title bar.
- **A state no flag names is reached as a person reaches it** (`Does`): `--clicks X,Y`, `--holds X,Y`, `--points X,Y`,
  `--menus X,Y`, `--carries file@X,Y`, `--drops file@X,Y`, `--presses key`, with those held before it as in `Control+KeyS`, and `--types text` are done in the order they are written, places in pixels of the picture.
  What is pressed there is done: *Save* writes the scene, so a picture that saves is taken of a copy. A click opens
  a menu or a dialog, a hold shows what is pressed or dragged, pointing waits until a hint has come, `--menus` presses the right button,
  `--carries` holds a file from another program there and `--drops` lets it go, which copies it into the project. The renderer
  is not asked what lies under it, so over the view it stands on the ground and a material is told that nothing there wears one. A file of some gigabytes shows
  the line that says how far a copy is, Tab shows what the keyboard is at.
