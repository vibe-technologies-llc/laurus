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

A switch and a pull write the files of one tree over another's (`moving.rs`).

- **What is not committed is never written over.** A switch or a pull with any tracked file changed is refused and
  says how many (`Uncommitted`); a file git does not track that the other tree would write is refused by name
  (`WouldWriteOver`). Making a branch is not refused: it is made at the head and switched to, and the changes come
  along, since no file moves.
- **Each file is written as the editor writes any**, through a file beside it, a sync and a rename
  (`written_through`), with its executable bit, and a link as a link. A folder left empty is taken away. The index is
  then the new tree, keeping the stat of every file that did not move.

## Remotes

- **A pull only fast-forwards** (`Pulled`): it fetches the branch's remote, the one its configuration names or the only
  one there is, and moves the branch and the working files to what came where the remote has all of ours. Where both
  have commits the other lacks it is refused with how many each has (`Diverged`); merging is not built. A push sends the
  commits the remote lacks and is refused where the remote has some we lack (`BehindTheRemote`) or where it says no
  (`Refusal`).
- **gix fetches but does not push**, so `push` speaks receive-pack itself over gix's transport: the handshake, one
  command, a pack written by `gix-pack` of what the remote's tip does not reach, and the remote's report read line by
  line. It asks for nothing else of the protocol.
- **Over `file`, `ssh` and `git` alone** (`UnreachableScheme` otherwise). `ssh` is the system's own program, so the
  person's agent and keys are used as they are; a local remote runs git's own `git-upload-pack` and
  `git-receive-pack`. How far a branch is from its remote is read from the refs already here, so a remote over
  any scheme, HTTPS too, is followed in the pane and on the hub and only a pull or a push is refused
  (`a_remote_over_https_is_followed_from_what_is_here_but_not_reached_until_it_is_built`). HTTPS is not built: gix reaches it through `reqwest` and `rustls`, whose providers that are
  released build C or assembly (`dependencies.md`), and it waits on one in pure Rust. Credentials are asked of the
  person's configured helpers, and a prompt on the terminal is never shown.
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
- **A changed file is marked by one letter** (`letter_of`) on its row of Files, after the scene's name in the bar and on
  the pane's rows: A in `SUCCESS`, M in `WARNING`, D in `WRONG`, U quiet, each saying what it means in its hint.
- **Commit, a switch and a pull ask first about unsaved work**, as leaving does, since what they act on is what is on
  disk.

## Tests

`laurus-git`'s are its `suite`, each against a repository made in `CARGO_TARGET_TMPDIR` with a made-up author in its
own configuration, and a bare one beside it as the remote, so nothing reaches the network
(`what_is_pushed_from_one_is_pulled_into_another_by_a_fast_forward`,
`a_pull_that_cannot_fast_forward_is_refused_and_so_is_the_push`). The editor's drive the pane
(`what_changed_since_the_last_commit_is_shown_marked_and_committed_from_the_git_pane`). What comes from outside is
given broken input in `fuzzed.rs`: two files of any bytes diffed, each given back whole around what changed, and any
report a remote makes of a push. The bytes a commit takes are only copied.
