---
paths:
  - "crates/laurus-git/**"
  - "crates/laurus-editor/src/versions.rs"
  - "crates/laurus-editor/src/hub/history.rs"
  - "crates/laurus-editor/src/panels/git.rs"
  - "crates/laurus-editor/src/editor/tests/git.rs"
---

# Git

A project is kept in git, and the editor reads and writes it through `laurus-git`, which is gitoxide (`gix`) behind a
seam of our own words: a `Repository` opened around a project's folder, what is changed in it (`Change`, its `Kind`), a
`Diff` of a file, commits, branches, pulling and pushing. It knows nothing of scenes or of the editor, and the editor
alone reaches it, so a game carries none of it.

## The repository

- **A project is a folder in a repository, not always its root**: `Repository::open` walks up from the folder to the
  first `.git` and is nothing where there is none, which the pane says with a way to make one (`Repository::made`).
  `changes` tells only what lies under the project's folder
  (`a_project_inside_a_repository_is_told_only_its_own_changes`); a commit, a switch and a pull act on the whole
  repository, as git would.
- **What changed is one list of four kinds** (`Kind`): added, modified, deleted against the last commit, whether it is
  in the index or not, and untracked. What `.gitignore` names is no change. Renames are not looked for: a moved file is
  one deleted and one added.
- **A file is named as git names it**, by its path from the root with `/` between, and every name read from git is held
  to stay inside the root before it is written (`stays_inside`): no `..`, no `.git`, no link on the way.

## Committing

- **A commit takes whole files, chosen, and leaves the rest** as they are, in the index too
  (`a_commit_takes_the_files_chosen_as_its_author_is_configured_and_leaves_the_rest`): the tree of the last commit is
  edited with each chosen file's bytes as they are on disk, or without it where it was deleted, and the index is told
  the same with the file's stat, so git sees it as committed. Bytes are taken raw: no filters and no line endings
  turned. Nothing chosen, no message or nothing changed in what was chosen is refused.
- **The author and committer are the person's**, read by gix from their git configuration and its environment. Where
  neither is set the commit is refused (`NoAuthor`), never made under a name of the engine's: the engine writes no name,
  address or other mark of its own into a commit, a request or a file.

## Moving the working files

A switch, a pull and a merge write the files of one tree over another's (`moving.rs`).

- **What is not committed is never written over.** A switch, a pull or a merge with any tracked file changed is refused and
  says how many (`Uncommitted`); a file git does not track that the other tree would write is refused by name
  (`WouldWriteOver`). Making a branch is not refused: it is made at the head and switched to, and the changes come
  along, since no file moves.
- **Each file is written as the editor writes any**, through a file beside it, a sync and a rename
  (`written_through`), with its executable bit, and a link as a link. A folder left empty is taken away. The index is
  then the new tree, keeping the stat of every file that did not move.
- **The index is read from its file each time** (`index`), never from gix's shared copy: that one is renewed by the file's
  time alone, and two writes within the clock's grain leave it stale. What changed is looked at through the same fresh
  read.

## Merging

- **A merge is gix's** (`merge_commits`, the `merge` feature): our tree, theirs and the base they share are merged by
  its own three-way merge, renames and all, under the person's merge configuration. `merge_branch` merges a branch into
  the one the head is on, and a pull merges what it fetched the same way (`merges`).
- **What it comes to is one of four** (`Merged`): up to date where ours has theirs already; a fast-forward where theirs
  has ours, as a pull always did; a commit of two parents where nothing conflicts, its message git's own
  (`Merge branch 'name'`, and of the remote too for a pull) and its author the person's (`NoAuthor` otherwise, asked before
  anything is written); or a merge left underway with the files in conflict.
- **A clean merge is written in the order that loses nothing**: the commit object first, then the working files moved
  as a switch moves them (and refused as one is), then the branch moved to the commit only if it is still where it was.
- **A merge underway is recorded as git records one**, so the command line agrees with the pane: `MERGE_HEAD` holds
  their commit, `MERGE_MSG` the message, the index holds each file in conflict as its base, ours and theirs (stages
  1 to 3) and the working file is the merge with git's markers in it. `Repository::merging` reads it back (`Merging`):
  their commit, the message and the files still in conflict, across the whole repository and not only the project's
  folder, since they all hold the finish up.
- **While a merge is underway** another merge, a pull, a switch and a commit are refused (`MergeUnderway`). Each side
  of a file in conflict is read with `sides_of` (`Sides`).
- **A file is settled one of three ways** (`Side`, `settle`): ours or theirs, written from its stage in the index (or
  taken away where that side deleted it), or as it is now on disk, where the person edited the markers away. The index
  then holds that one file, its stat with it, and it is in conflict no more.
- **Finishing commits what the index holds** (`finish_merge`), with the head and their commit as parents and the message
  typed or else git's, and is refused while any file is still in conflict (`Unsettled`). A file changed on disk and not
  settled stays a change, as with git.
- **Aborting puts back what the merge touched** (`abort_merge`): every file whose index entry differs from the head's, or
  is in conflict, is written as the head has it or taken away, and the index is the head's again. A file the merge
  did not touch is left as it is, edited or not.
- **A scene in conflict is settled as a whole file.** Scenes are text, so git's markers land in them as in any file and
  the person takes ours, theirs, or edits them by hand; settling a scene entity by entity is not built.

## Remotes

- **A pull merges what it fetched** (`Merged`): it fetches the branch's remote, the one its configuration names or the
  only one there is, and fast-forwards where the remote has all of ours, or merges where both have moved, as
  `git pull` does, leaving any conflict underway in the pane. A push sends the commits the remote lacks and is refused
  where the remote has some we lack (`BehindTheRemote`) or where it says no (`Refusal`).
- **gix fetches but does not push**, so `push` speaks receive-pack itself over gix's transport: the handshake, one
  command, a pack written by `gix-pack` of what the remote's tip does not reach, and the remote's report read line by
  line. It asks for nothing else of the protocol.
- **Over `file`, `ssh`, `git`, `http` and `https`** (`UnreachableScheme` for the rest, as `ext::`). `ssh` is the
  system's own program, so the person's agent and keys are used as they are; a local remote runs git's own
  `git-upload-pack` and `git-receive-pack`. HTTP and HTTPS are gix's smart-HTTP transport through `reqwest` and
  `rustls` (`dependencies.md`), a push included: receive-pack's commands and pack go as one request's body and its
  report comes back as the answer, so `push` speaks the same lines over it, the transport configured from the person's
  `http` settings first (`transport_options`). How far a branch is from its remote is read from the refs already
  here, so a remote is followed in the pane and on the hub without being reached.
- **TLS is rustls with ring**, installed as the process's provider the first time an HTTP remote is reached
  (`speaks_tls`), since `reqwest` is built without one of its own and builds its client with TLS even for plain HTTP.
  Certificates are checked against the system's own roots. rustls marks ring's provider deprecated for lacking
  post-quantum key exchange; it is kept on purpose (`dependencies.md`).
- **Credentials are asked of the person's configured helpers**, for a fetch as for a push (`answers_for`), and a prompt
  on the terminal is never shown: where no `core.askPass` is set, prompting is off. gix sends no credentials over plain
  HTTP.
- **What a pull or a push is doing is shown as it goes** (`Progress`, read by `steps`), and a failure says which step and
  what git said (`Doing`, `Refusal`).

## In the editor

- **Git runs on a thread of its own** (`Versions`), opened when a project is, so no frame waits on a disk or a network.
  The editor asks (`Deed`) and hears back each frame what was done (`Done`) or why not, which the messages pane says. A
  picture asks it to answer at once (`answers_git_at_once`), so what is drawn is what git says.
- **The hub reads git for its cards by a thread of its own** (`Histories`), apart from a project's `Versions`, since
  no project is open there: the branch, the changes under the folder, how far from the upstream, and the latest
  commits, through `Repository::looked` and `Repository::history` (`editor.md`, *The hub*).
- **What changed is looked at again** when a project is opened, a save is finished, a file is written by another
  program, the window is focused, after every deed, from the pane's button, and every `LOOKS_EVERY` while the pane is
  seen.
- **The Git pane** (`Pane::Git`, beside Files) has the branch to switch to or make, Pull and Push with how far apart
  the branch and its remote are, and two views: the changes, each ticked to be committed, with a message and Commit; and
  the history, newest first and at most `MOST_COMMITS`, a commit unfolding into what it changed. A file clicked in
  either shows its diff beside the list: lines taken out in `WRONG`, put in in `SUCCESS`, those around them quiet, each
  hunk headed by where it begins. What is not text is told by its sizes.
- **Merge** beside the branch lists the other branches to merge into this one. While a merge is underway the changes
  view is the merge's instead: their commit and message, each file in conflict marked C in `WRONG` with Ours, Theirs
  and As edited on its row, and clicked, the diff of ours (`-`) against theirs (`+`); then a message, Finish the merge
  (once nothing is in conflict) and Abort the merge.
- **A changed file is marked by one letter** (`letter_of`) on its row of Files, after the scene's name in the bar and on
  the pane's rows: A in `SUCCESS`, M in `WARNING`, D in `WRONG`, U quiet, each saying what it means in its hint.
- **Commit, a switch, a pull, a merge, a settle and an abort ask first about unsaved work**, as leaving does, since
  what they act on is what is on disk.

## Tests

`laurus-git`'s are its `suite`, each against a repository made in `CARGO_TARGET_TMPDIR` with a made-up author in its
own configuration, and a bare one beside it as the remote, so nothing reaches the network
(`what_is_pushed_from_one_is_pulled_into_another_by_a_fast_forward`,
`a_pull_that_cannot_fast_forward_merges_and_the_merge_is_then_pushed`). Merges are held branch against branch in one
repository, each settle, the finish and the abort, and against what `git` itself then says
(`a_conflicting_merge_names_each_file_shows_each_side_and_is_known_to_git`). HTTP is held against git's own
`git http-backend`, run for each request by a small server the test serves on `127.0.0.1` (`Served`)
(`what_is_pushed_over_http_is_pulled_over_it_and_merged_where_both_moved`), and HTTPS by a remote on a port nothing
listens on, which fails at the greeting and not before. The editor's drive the pane
(`what_changed_since_the_last_commit_is_shown_marked_and_committed_from_the_git_pane`,
`a_merge_in_conflict_is_shown_settled_and_finished_from_the_git_pane`). What comes from outside is
given broken input in `fuzzed.rs`: two files of any bytes diffed, each given back whole around what changed, and any
report a remote makes of a push. The bytes a commit takes are only copied, and a merge's message is any letters.
