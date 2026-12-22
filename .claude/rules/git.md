---
paths:
  - "crates/laurus-git/**"
  - "crates/laurus-scene/src/merge.rs"
  - "crates/laurus-scene/src/merge/**"
  - "crates/laurus-editor/src/versions.rs"
  - "crates/laurus-editor/src/versions/**"
  - "crates/laurus-editor/src/hub/history.rs"
  - "crates/laurus-editor/src/panels/conflicts.rs"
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
  the same with the file's stat, so git sees it as committed. Bytes are taken raw, but for what Git LFS keeps (*Large
  files*): no other filter and no line endings turned. Nothing chosen, no message or nothing changed in what was chosen is refused.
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
  then holds that one file, its stat with it, and it is in conflict no more. `settle_as` settles it as bytes of the
  caller's, written as any file is and then taken as it is on disk
  (`a_conflict_settled_as_text_of_neither_side_is_written_and_finished_with_it`): how the editor hands back a scene it
  merged, since `laurus-git` knows nothing of scenes.
- **Finishing commits what the index holds** (`finish_merge`), with the head and their commit as parents and the message
  typed or else git's, and is refused while any file is still in conflict (`Unsettled`). A file changed on disk and not
  settled stays a change, as with git.
- **Aborting puts back what the merge touched** (`abort_merge`): every file whose index entry differs from the head's, or
  is in conflict, is written as the head has it or taken away, and the index is the head's again. A file the merge
  did not touch is left as it is, edited or not.

## Large files

What `.gitattributes` gives to `filter=lfs` is in git as a pointer, some hundred bytes naming a file by its SHA-256 and
its length, and the file itself lies in `.git/lfs/objects`. `laurus-git` reads and writes them as `git-lfs` does, in the
same places and the same bytes, so the two serve one repository; it needs none installed and runs none: whatever
`filter.lfs` the person's configuration names is left out of the one a `Repository` holds
(`another_program_configured_to_carry_large_files_is_never_run`). No other filter is honoured.

- **Whether a file is large is what the attributes say** (`Marks`): those on disk for what is looked at and committed,
  those of the tree moved to for a switch, a pull and a merge, since they are what that tree was written under.
- **A pointer is read strictly and written one way** (`Pointer`, `Broken`), within `BYTES_NO_POINTER_REACHES`. A broken
  one is refused a commit and told in the pane, as one with a merge's markers in it.
- **How a large file stands is judged by us, not by gix** (`standing_of`): gix is handed an index that calls each up to
  date, and we compare the file's stat, then its digest, with the pointer. A digest is kept by path and stat and a
  pointer by its blob (`sums`, `pointers`), so a look reads a file once and not each time. A file committed whole
  before its kind was tracked is a change, which the next commit makes a pointer of, but not one a switch would lose
  (`changes_that_would_be_lost`), or a branch could not be left until every such file was committed.
- **A commit copies the file into `.git/lfs` as it reckons its digest**, a piece at a time, and commits the pointer. It is
  refused where the attributes that make the file large are not in the same commit (`NotTrackedInTheCommit`), as others
  would be given the pointer for the file.
- **Large files are taken in and put in place on several threads** (`across`), since each is synced on its own and a disk
  takes many syncs at once in little more time than one: 5000 files of 20 kB are committed in 3.6 s and
  written back by a switch in 5.4 s, against 40 and 64 s one by one on the same busy machine
  (`how_long_thousands_of_large_files_take_to_commit_to_switch_to_and_to_look_at`). What is written to the index is written
  at once too, sorted a single time (`kept_in`).
- **What is put in place is whole**: an object lands through a file beside it, its length and digest held to the
  pointer's, a sync and a rename (`Incoming`), and one that comes to another digest when it is used is set aside
  in `.git/lfs/bad` and its file told as not here, to be fetched again. No large file is ever read whole into memory.
- **A file whose object is not here is left as its pointer and told** (`Missing`), never an error of the switch or the
  pull that wrote it: a project opens without it, and it comes when asked (`fetch_large_files`).
- **A conflict in a large file leaves ours whole in the working file** and no markers (`leaves_large_files_whole`), to be
  settled as any file, ours or theirs.
- **A pull fetches the commits, then the large files the merge will write, then merges** (`readies_a_merge`). Where some
  do not come it merges all the same and says which failure (`Pulled`), since the commits are here and the files can come
  later. The editor does the same before a switch
  and a merge of a branch (`readies_a_switch_to`, `readies_a_merge_of`), and goes on where it fails, as without a
  network. A push sends large files before the commits that name them and is refused where one is not here
  (`LackedHere`), so no remote ever has a commit whose files it lacks by our doing.

How they come and go (`Carrier`):

- **Where they are kept** (`Door`) is what git's configuration says (`lfs.pushurl`, `lfs.url` and those of the remote),
  then the project's `.lfsconfig`, then `/info/lfs` beside the remote's own address. A remote over `ssh` is asked by
  `git-lfs-authenticate`, run through the same ssh as git's, and a remote that is a folder has them copied into its own
  `lfs/objects`. `.lfsconfig` came with the project, so it is trusted with an address and no more, and never to go in the
  clear where the remote does not.
- **The batch protocol, `basic` transfers and SHA-256 alone**, `MOST_OBJECTS_ASKED_AT_ONCE` a question and
  `MOST_CARRIED_AT_ONCE` files at a time, over `reqwest` on a runtime of one thread. An answer is capped before it is
  read, must speak of what was asked in the size it was asked, and each file is cut off past its length (`batch.rs`).
- **Credentials go to the host they are for and to no other** (`Line`): what a helper gives is asked for once the
  host refuses, sent to that host, scheme and port alone, over HTTPS or to this machine, kept by the helper when it serves
  and forgotten when it does not. Headers an answer gives for a transfer go to the address it names and stay behind when
  that sends one on to another (`what_an_action_is_sent_with_stays_behind_when_it_is_sent_on_to_another_host`).
  Redirects are followed by us, a few and no more, and nothing goes to plain HTTP unless the remote itself is
  (`LeadsElsewhere`).
- **It can be stopped at any moment** (`Progress::stops`), and a host that says nothing for `LONGEST_SILENCE` is given
  up. What came whole stays, so a fetch begun again asks only for the rest.
- **A file that broke off is gone on with** from the byte it had come to
  (`a_large_file_that_broke_off_is_gone_on_with_from_where_it_was`): it lies in `.git/lfs/incomplete` under the name
  `git-lfs` gives it, so either goes on with the other's, held by a lock of the file while one writes it. What is there is
  digested first, and a host that gives no pieces, or a half that turns out not to be the file's, begins it anew by itself.
- **What `lfs.fetchexclude` names, or `lfs.fetchinclude` does not, is not fetched** (`Wanted`), said by git's configuration or
  the project's `.lfsconfig`, in patterns as `.gitignore`'s. It is told apart from what is missing (`left_out`).

What is no longer needed is freed when a person asks (`frees_large_files`, `sweeping.rs`), and `spare_large_files` says how
much it would be without touching anything:

- **Kept is whatever anything here still leads to**
  (`what_anything_here_still_leads_to_is_kept_however_old_it_is`): the trees of every local branch, of the head and the index of
  each worktree, of a merge underway and every stash, whole; those of every commit the remote does not have; those of every
  commit of the last ten days, and of where the head stood in them. An object that lies there for less than that stays too. The ten days
  are `git-lfs`'s own, 7 of `lfs.fetchrecentrefsdays` and 3 of `lfs.pruneoffsetdays`, and heeded as set.
- **One an older commit names is freed only where the remote says it has it**, asked by the batch protocol as if to fetch it;
  one it lacks is kept and counted (`kept_for_the_remote`). A remote that cannot be asked frees nothing. One that no commit names
  at all goes without asking.
- **Trees are walked, never compared**, each once (`Needs`), so that what a commit needs is exactly known and a long history
  costs only what changed in it. Halves, leftovers and what was set aside go once they are as old.

Locks (`locks.rs`) are Git LFS's, for models and pictures that nobody can merge:

- **A lock belongs to whom the host says** (`Owner`, `is_ours`): whose it is is told by `locks/verify`, which knows who asks, and
  no name of ours is compared. One who may only read is refused that and reads the plain list, where every lock is another's.
- **One of another's is never taken away unless that is said** (`unlock` with `by_force`): without it nothing is even asked of
  the host.
- **A push that changes what another has locked is refused** (`LockedAlready`) before any file is sent. It asks for locks only
  where the commits touch a large file, and goes on where the host will not say.
- **A host without locks answers 404 or 501, and a remote that is a folder has none**: `locks` is then nothing, and all goes as
  before (`a_host_or_a_folder_that_keeps_no_locks_is_worked_with_as_before`).
- **A file whose attributes say `lockable` is read-only until this person holds its lock** (`lockable.rs`), as `git-lfs`
  has it, unless either `GIT_LFS_SET_LOCKABLE_READONLY` or `lfs.setlockablereadonly` says otherwise: `git-lfs` makes them so
  only where both say yes, each being yes unsaid, so neither undoes a no of the other
  (`either_the_environment_or_the_configuration_leaves_lockable_files_writable_and_neither_undoes_the_other`). The environment is
  read once for the process (`Surroundings::of_this_process`), by the words `git-lfs` reads it by, and handed to a
  `Repository` as it is opened, `open_in` taking what a test says. It is made so after what writes the working files: a
  switch, a pull, a merge that leaves no conflict, its finishing and its abandoning, large files fetched into place, a
  commit (of the files committed), an unlock; a lock makes it writable
  (`a_lockable_file_is_read_only_until_it_is_locked_after_all_that_writes_it`). Only the write bits are changed, and the
  index is told the file's new stat where it knew the old one, so nothing reads as changed. What cannot be changed is
  only logged: the deed it followed has been done.
- **Opening a project minds them all** (`minds_every_lock`), for what a plain `git` checked out and left writable: asked of the
  versions' own thread after the first look and the history, so neither a frame nor the pane waits, and it says nothing
  (`opening_a_project_makes_what_wants_a_lock_read_only_and_says_nothing_of_it`). Attributes are matched against the index and only a file
  they name is looked at on the disk, and only one that differs is changed: of 100 000 files it takes 30 to 40 ms where none is
  lockable, 60 ms with a thousand to change, 0.2 s where all are and are right, and 1.8 s the one time all must be changed,
  where the look before it takes 0.2 to 0.3 s. A checkout made by another program while the project is open waits for the next
  deed of ours or the next opening.
- **A host with no locks, or none at all, leaves them read-only**, as `git-lfs` does: the attribute is the project's say,
  and whether the host keeps locks is not asked
  (`lockable_files_stay_writable_where_the_person_has_said_so_and_read_only_on_a_host_with_no_locks`).
- **Which locks are held is kept in `laurus/locks` of the repository's folder**, so a checkout asks nothing of the network:
  text with a version, `V1`. What cannot be read is taken as none, since the host says again. It is added to by a lock,
  taken from by an unlock, and made what the host says is ours whenever it is asked and tells whose each is, so one taken
  in another clone or by `git-lfs` is heard of then
  (`a_lock_taken_elsewhere_by_the_same_person_is_heard_of_and_lets_the_file_be_written`). `git-lfs`'s own record is not
  read, nor ours by it.
- **The editor refuses to save over a file that wants a lock** (`refuses_what_wants_a_lock`, `wants_a_lock`): a save puts a
  new file in the old one's place, which nothing would stop. The scene, its pictures, a script, the project's settings and
  the scenes an id is followed into say that they want a lock and stay unsaved
  (`a_save_of_a_file_that_wants_a_lock_is_refused_and_says_so`).

Rewriting history and transfers of another kind are not done.

## A scene in conflict

Git merges a scene as lines, so two people who changed two fields that stand beside one another are in conflict to it.
`laurus-scene` merges the same three versions as what they are (`Merge::of`, `merge.rs`), and only what is left is asked.

- **What is compared is the scene as written, folded** (`merge/compared.rs`): each side is read as any scene is, older
  headers and parts stepped first, and its values made plain, so a number written by hand and the same one saved by the
  editor are no difference. A field as it is unsaid is one unsaid, but in a change to a prefab, where saying it
  covers what the prefab has. The prefabs' own files are not read. Changes waiting in `Strays` are merged as the rest.
- **What one side alone changed is taken, and what both changed alike**, a field at a time (`Alone`, with who did it).
  `rewritten` shares the work on fields (`fields_that_differ`) and asks nobody: it is for what another
  program wrote (`scene.md`).
- **What both changed otherwise is a `Conflict`**: an entity or the scene as a whole, `Over` what of it, and how each
  side stands (`Stand`). It is a field, a name, a parent, an `order`, the prefab it is made from, or a part whole where one side
  took it away or the two halves together are refused by the part itself, as a script with too many variables.
- **An `order` goes with the parent it was given under**: where one side alone hung the entity elsewhere, or the parent is
  asked, its order is that side's or the answer's. Under a parent both agree on it is a question of its own, asked only where both
  moved the same entity to different places (`goes_with_its_parent`). Two who moved or added different ones are in no
  conflict, and two that come to one spot stand there by their ids.
- **An entity deleted on one side and changed on the other is one question with all that hung together and was deleted
  with it**, however much of it changed: kept, it needs what it hangs from. The other side having hung something new
  from what is deleted asks the same. Deleted, what hung from it goes back to what it hung from on the other side, or
  hangs from nothing, and is named in the message (`Settled`'s `let_go`). A prefab goes with every change in it.
- **Two entities added under one id are one question, whole**: nothing says that they are the same thing, and
  a mixture of two would be neither.
- **A ring is one question over every parent that makes it**: neither side has it, so taking either's parents for all
  of them breaks it. It is looked for among all the parents any answer could give (`rings`), so no two answers that are
  each allowed close one together. One through the insides of a prefab counts as if all in it hung from it.
- **What entities were once called is never asked about** (`CalledAnew::merged`): the lines of ours, then those theirs added, so a
  save from either side is told of the other's (`two_who_each_called_something_anew_keep_what_both_did_once_their_scenes_are_merged`).
- **A merge that would be no scene with every answer ours, or every one theirs, is none** (`Merge::of` refuses it), as two
  halves of a chain too deep together, and the file is settled whole. `Merge::settled` reads the scene it comes to as text again
  before it gives it, so what is written is known to open.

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
  `http` settings first. How far a branch is from its remote is read from the refs already
  here, so a remote is followed in the pane and on the hub without being reached.
- **Git's `http` settings are heeded for commits and large files alike** (`Settings`, `web.rs`): `proxy` and the remote's own,
  `sslCAInfo`, `sslCAPath`, `sslCert`, `sslKey`, `sslVerify` and `extraHeader`, each as said nearest to the address reached
  (`http.<url>.*`), from files the person owns alone and never from the project. `gix` reads some of them and its
  `reqwest` transport heeds none, nor one said of an address, so its client is built by us (`transport_options`,
  `configure_client`). Each host a large file is sent on to has a client of its own (`client_for`), so what is said of one host, a
  certificate not checked or one shown, holds for no other. Roots named replace the system's, as they do for git. A proxy
  that names a user and no password has it asked of the credential helpers. With none said, the environment's
  proxies are gone through, and never to this machine.
- **TLS is rustls with ring**, installed as the process's provider the first time an HTTP remote is reached
  (`speaks_tls`), since `reqwest` is built without one of its own and builds its client with TLS even for plain HTTP.
  Certificates are checked against the system's own roots. rustls marks ring's provider deprecated for lacking
  post-quantum key exchange; it is kept on purpose (`dependencies.md`).
- **Credentials are asked of the person's configured helpers**, for a fetch as for a push (`answers_for`), and a prompt
  on the terminal is never shown: where no `core.askPass` is set, prompting is off. gix sends no credentials over plain
  HTTP.
- **What a pull or a push is doing is shown as it goes** (`Progress`, read by `steps`), and a failure says which step and
  what git said (`Doing`, `Refusal`). A step of bytes, as large files are, is told in MB. Stop is heeded
  at any moment: gix waits for a host with no way to call it off, so what speaks with one, the fetch of a pull and the
  whole of a push, runs on a thread with a repository opened for it (`unless_it_hangs`), told to stop, given
  `LONGEST_FAREWELL` to do so and then left to end by itself, with a progress of its own so that nothing of it shows in what comes next
  (`a_host_that_hangs_is_let_go_of_as_soon_as_one_stops_and_can_be_reached_again`). What moves the working files never does.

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
  the branch and its remote are, and two views: the changes, each ticked to be committed, with a message and Commit held at the
  foot of the list while it scrolls, and gone where nothing changed; and
  the history, newest first and at most `MOST_COMMITS`, a commit opening beside the list into what it changed. A file clicked in
  either shows its diff beside the list: lines taken out in `WRONG`, put in in `SUCCESS`, each on a tint of its colour, those around them quiet, each
  hunk headed by where it begins. What is not text is told by its sizes.
- **Merge** beside the branch lists the other branches to merge into this one. While a merge is underway the changes
  view is the merge's instead: their commit and message, each file in conflict marked C in `WRONG` with Ours, Theirs
  and As edited on its row, and clicked, the diff of ours (`-`) against theirs (`+`); then a message, Finish the merge
  (once nothing is in conflict) and Abort the merge.
- **A scene or a prefab in conflict, clicked, unfolds beside the list into its questions** (`panels/conflicts.rs`) in place of
  the diff, grouped by entity, ours and theirs as two columns whose cells are the answers: a field alone, all that is in question of an
  entity on its band, or everything over the columns. An answer for more than one field answers questions only, so what merged by
  itself stays; a side taken verbatim is what Ours and Theirs on the file's row do. What merged by itself is counted and
  listed under the side that changed it, and Text is the diff as for any file.
- **"Settle the scene" is off until every question has an answer, and nothing is written before it**
  (`a_scene_in_conflict_is_settled_entity_by_entity_and_finished_from_the_git_pane`). One with no question is settled by that
  press alone (`a_scene_where_each_side_changed_something_else_asks_nothing_and_is_settled_at_once`). Answers are of one merge
  and forgotten with it (`every_question_is_answered_at_once_and_forgotten_when_the_merge_is_aborted`). An open scene takes up
  what was settled as it does what any program writes.
- **What cannot be read as a scene is settled whole and says why** (`Reconciled`, `NotReconciled`): a side of broken text or from a later version, one
  that deleted the file, or a merge that comes to no scene
  (`a_side_that_does_not_read_as_a_scene_is_settled_whole_and_says_why`). The three versions are read and compared on git's
  thread, with the registry of the open document, so parts a game declares are known.
- **A changed file is marked by one letter** (`letter_of`) on its row of Files, after the scene's name in the bar and on
  the pane's rows: A in `SUCCESS`, M in `WARNING`, D in `WRONG`, U quiet, each saying what it means in its hint.
- **Large files** beside Merge lists the kinds of files there are with what they weigh and ticks those Git LFS keeps;
  ticking one writes its line in `.gitattributes` beside the project (`track`,
  `a_kind_of_file_is_tracked_from_the_git_pane_and_its_files_are_kept_beside_the_history`). It adds and never takes a line
  away, since others may have written it.
- **What is told of large files heads the list of changes and scrolls with it**, so the message and Commit stay in reach in
  a low pane: those not here, with a button that fetches them, broken pointers, and files of `BYTES_HEAVY_IN_GIT` or more that
  no kind tracks, with one that tracks them. A project opened with files missing says so once in the messages too.
  Files left out by `lfs.fetchexclude` are said at the foot of Large files alone, since somebody chose that.
- **A heavy file is asked about before it is committed** (`Dialog::Heavy`): with Git LFS, whole, or not at all. History keeps
  it for good and most hosts refuse one over 100 MB at the push, when it is hard to undo.
- **Large files no longer needed are looked for from the same menu and freed only after `Dialog::Spare`**, which says how many,
  how much, and how many stay because the remote lacks them
  (`large_files_no_longer_needed_are_told_and_freed_once_a_person_says_so`).
- **Who has locked a file is asked of the host by a press of Locks**, after a file is locked or unlocked, and after a pull or a push of a project
  that keeps large files, unless the host said it keeps no locks: nothing reaches the network that a person did not ask for. An answer
  that does not come after a pull or a push is only logged. `Versions` keeps what was told (`Locks`), and a padlock stands before the letter on
  the rows of changes and on Files' tiles and rows (`panels/locks.rs`), quiet where it is ours and `WARNING` where it is another's; a changed file
  another holds heads the list too, since its push is refused.
- **Lock, Unlock and Take the lock from … are on the row of a file in either pane, by a right click**, and Locks lists every one held. **One of another's
  goes only after `Dialog::TakeALock`** has named them and since when
  (`a_file_another_holds_is_marked_and_told_and_taken_only_after_asking_twice`): whichever way it is asked, `Ask::Unlock` looks at
  whose it is. A repository with no remote, or whose host keeps no locks, offers none of it
  (`a_host_that_keeps_no_locks_offers_none_and_all_else_goes_on`).
- **Stop takes the place of Pull and Push** while something goes that can be stopped (`can_be_stopped`).
- **Commit, a switch, a pull, a merge, a settle and an abort ask first about unsaved work**, as leaving does, since
  what they act on is what is on disk.

## Tests

`laurus-git`'s are its `suite`, each against a repository made in `CARGO_TARGET_TMPDIR` with a made-up author in its
own configuration, which also begins the list of credential helpers anew (`ASKS_NO_HELPER_OF_THE_PERSON`), or the person's own
would be handed what a test makes up and would keep it, and a bare one beside it as the remote, so nothing reaches the network
(`what_is_pushed_from_one_is_pulled_into_another_by_a_fast_forward`,
`a_pull_that_cannot_fast_forward_merges_and_the_merge_is_then_pushed`). Merges are held branch against branch in one
repository, each settle, the finish and the abort, and against what `git` itself then says
(`a_conflicting_merge_names_each_file_shows_each_side_and_is_known_to_git`). HTTP is held against git's own
`git http-backend`, run for each request by a small server the test serves on `127.0.0.1` (`Served`)
(`what_is_pushed_over_http_is_pulled_over_it_and_merged_where_both_moved`), and HTTPS by a remote on a port nothing
listens on, which fails at the greeting and not before. The same server keeps large files (`Shelf`) and misbehaves as it
is told to (`Conduct`): lying sizes, wrong digests, forgotten credentials, silence
(`a_project_of_large_files_is_pushed_cloned_opened_changed_and_pulled_over_http`,
`a_remote_that_lies_or_fails_gives_nothing_and_leaves_a_pull_done_with_the_file_missing`), and
`git_lfs_itself_agrees_with_what_was_written_where_it_is_installed` says nothing where it is not. It speaks TLS under a certificate
made for the test and keeps locks too, for two clones who come under two names
(`a_file_one_locks_is_told_as_theirs_to_the_other_and_what_changes_it_is_not_pushed`); the editor's tests of locks have a smaller one of their own (`Host`). The editor's drive the pane
(`what_changed_since_the_last_commit_is_shown_marked_and_committed_from_the_git_pane`,
`a_merge_in_conflict_is_shown_settled_and_finished_from_the_git_pane`). How a scene is merged is held by a table of cases, each with what
it asks and what it comes to with ours and with theirs
(`what_one_side_changed_is_taken_and_what_both_did_is_asked_about`), and again with the sides exchanged
(`a_merge_looked_at_from_the_other_side_asks_the_same_and_comes_to_the_same`), and by any three texts merged under any answers
(`a_scene_merged_with_any_two_others_is_one_that_reads_again_whatever_is_answered`). What comes from outside is
given broken input in `fuzzed.rs`: two files of any bytes diffed, each given back whole around what changed, and any
report a remote makes of a push; and in `large/fuzzed.rs` a pointer, the answers to a batch and about locks, and what a project's
configuration or a remote over ssh says of where large files are. The bytes a commit takes are only copied, and a merge's message is any letters.
