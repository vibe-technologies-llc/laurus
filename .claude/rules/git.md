---
paths:
  - "crates/laurus-git/**"
  - "crates/laurus-scene/src/merge.rs"
  - "crates/laurus-scene/src/merge/**"
  - "crates/laurus-editor/src/versions.rs"
  - "crates/laurus-editor/src/versions/**"
  - "crates/laurus-editor/src/hub/history.rs"
  - "crates/laurus-editor/src/panels/conflicts.rs"
  - "crates/laurus-editor/src/panels/difference.rs"
  - "crates/laurus-editor/src/panels/difference/**"
  - "crates/laurus-editor/src/panels/git.rs"
  - "crates/laurus-editor/src/editor/tests/git.rs"
---

# Git

`laurus-git` is gitoxide (`gix`) behind our own words (`Repository`, `Change`, `Kind`, `Diff`). It knows nothing of scenes or the
editor, and only the editor reaches it, so a game carries none of it.

## The repository

- A project is a folder in a repository, not always its root: `Repository::open` walks up; `Repository::made` creates. `changes`
  is only under the project; commit, switch and pull act on the whole repository.
- `Kind` is added, modified, deleted, untracked; ignored files are none; renames are not looked for.
- Names are root-relative with `/` and checked to stay inside before writing (`stays_inside`: no `..`, `.git`, links).

## Committing

- A commit takes whole chosen files, leaving the rest in the index too; bytes raw but for LFS (no other filter or line endings).
  Nothing chosen, no message or no change is refused.
- **Author and committer are the person's** git configuration, else `NoAuthor`: the engine writes no name or mark of its own into
  a commit, request or file.

## Moving the working files

Switch, pull and merge write one tree over another (`moving.rs`).

- **Uncommitted tracked work is never overwritten**: refused (`Uncommitted`), untracked in the way by name (`WouldWriteOver`).
  Making a branch moves no file, so is allowed.
- Files are written through a sibling, sync and rename (`written_through`), with exec bit and links.
- **A file of git's that is replaced keeps who may read it** (`replacing.rs`), never wider while written: the configuration,
  where its link leads and under git's own `config.lock` (`Locked`), and the logs of a renamed branch and of what is put
  aside.
- **The index is read from its file each time** (`index`), never gix's shared copy, stale when two writes share a time grain.
- **Every write of an index goes through `keeps`** (`indexed.rs`), as gix's own marks nothing: an entry racily clean
  against the time the index was read, whose file is not what was recorded, loses its stat, as git does, so it is compared
  by content from then on. The whole stat, since gix takes an emptied file under a size of 0 for unchanged. An index made
  anew from a tree takes the time of the one it replaces.

## Thrown away, put aside, mended

- **Thrown away** (`throws_away`, `discarding.rs`): chosen files go back to the last commit and untracked ones are deleted, only
  under the project, whose folder stays. A file or folder in the way that was not chosen refuses it all (`WouldWriteOver`).
- **Put aside is git's own stash** (`stashing.rs`): `refs/stash` and its log, the working files with `HEAD`, the index and the
  untracked files as parents, so each reads what the other put aside. Kept before any file is touched.
- **Taken back** (`takes_back`) only over files that are clean, merged where `HEAD` has moved on. A conflict writes nothing
  (`TakenBack`), and it leaves the list only once all is written.
- **Mended** (`mends`): the chosen files, a message or both, the author and their time kept. Refused for a merge and for what
  the remote's branch is last known to hold (`OnTheRemote`), since no push is forced. The only rewriting of history.

## Branches

- **Renamed** with its log and what it follows in the configuration, the one stood on too.
- **Removed** never where one stands (`StandsOnIt`, `CheckedOutElsewhere`), and commits no other branch holds, ours or a
  remote's, only as many as the caller said may be lost (`WouldLose`, `commits_only_on`). Local branches alone.

## Merging

- gix's `merge_commits` under the person's config; `merge_branch`, pull (`merges`).
- `Merged`: up to date, fast-forward, two-parent commit (git's message, `NoAuthor` asked before writing), or underway.
- **A clean merge writes the commit, then working files, then moves the branch only if unmoved**, losing nothing.
- A merge underway is recorded as git does (`MERGE_HEAD`, `MERGE_MSG`, stages 1 to 3, markers), read by `Repository::merging`
  (`Merging`, whole repository). Meanwhile merge, pull, switch and commit refused (`MergeUnderway`). `sides_of` (`Sides`).
- Settle by ours, theirs or on disk (`Side`, `settle`), or caller bytes (`settle_as`), how the editor hands back a merged scene.
- `finish_merge` refuses while unsettled (`Unsettled`); `abort_merge` restores only what the merge touched.

## Large files

`filter=lfs` files are read and written as `git-lfs` does (same places and bytes), with none installed or run: configured
`filter.lfs` is dropped from the `Repository`; no other filter.

- Attributes (`Marks`) from disk for looking and commit, from the target tree for moving.
- Pointers are strict (`Pointer`, `Broken`, `BYTES_NO_POINTER_REACHES`); broken ones refused a commit.
- **Standing is judged by us, not gix** (`standing_of`): stat then digest against the pointer, cached (`sums`, `pointers`). A file
  committed whole before tracking is a change but not one a switch would lose (`changes_that_would_be_lost`).
- A commit copies into `.git/lfs`; refused unless the attributes making it large are committed too (`NotTrackedInTheCommit`).
- Taken in and written on threads (`across`), many syncs at once; the index written once sorted (`kept_in`).
- Objects land whole (`Incoming`); a bad digest goes to `.git/lfs/bad`; no large file is read whole into memory.
- A missing object leaves the pointer and is told (`Missing`), never a failed switch or pull (`fetch_large_files`).
- A large-file conflict leaves ours whole, no markers (`leaves_large_files_whole`).
- Pull fetches commits, then needed large files, then merges even if some fail (`readies_a_merge`, `Pulled`), as do switch and
  branch merge (`readies_a_switch_to`, `readies_a_merge_of`). **Push sends large files first and refuses if one is missing**
  (`LackedHere`).

How they come and go (`Carrier`):

- Endpoint (`Door`): git config (`lfs.pushurl`, `lfs.url`, remote's), then `.lfsconfig`, then remote `/info/lfs`. SSH by
  `git-lfs-authenticate`; a folder remote copies. **`.lfsconfig` is trusted with an address only, never to go clear where the
  remote does not.**
- Batch protocol, `basic`, SHA-256, `MOST_OBJECTS_ASKED_AT_ONCE`, `MOST_CARRIED_AT_ONCE`; answers capped and checked
  (`batch.rs`).
- **Credentials go only to their host** (`Line`), scheme and port, over HTTPS or localhost; action headers stay behind on
  redirect; plain HTTP only if the remote is (`LeadsElsewhere`).
- Stoppable (`Progress::stops`), silence cut at `LONGEST_SILENCE`; partials in `.git/lfs/incomplete` under git-lfs's names,
  locked, resumed (digested first, restarted if wrong).
- `lfs.fetchexclude` and `lfs.fetchinclude` (`Wanted`, `left_out`).

Freeing (`frees_large_files`, `sweeping.rs`, `spare_large_files` only counts):

- **Kept**: whatever local branches, worktree heads and index, merge, stashes, unpushed commits and the last ten days lead to
  (git-lfs's `lfs.fetchrecentrefsdays` 7 and `lfs.pruneoffsetdays` 3).
- **An older commit's object goes only if the remote says it has it** (`kept_for_the_remote`); unreachable remote frees nothing;
  unnamed objects go.
- Trees are walked once each (`Needs`).

Locks (`locks.rs`, Git LFS's):

- Whose is told by `locks/verify`, never by our names (`Owner`, `is_ours`); read-only users see all as another's.
- **Another's is taken only when said** (`unlock` `by_force`).
- A push changing another's lock is refused before sending (`LockedAlready`).
- 404 or 501, or a folder remote, means no locks and all goes on.
- **`lockable` files are read-only until locked** (`lockable.rs`), unless `GIT_LFS_SET_LOCKABLE_READONLY` or
  `lfs.setlockablereadonly` says no (either; `Surroundings::of_this_process`, `open_in`). Applied after all that writes them; only
  write bits change and the index stat follows; failure is logged. Host locks or not, attribute rules.
- Opening a project minds all (`minds_every_lock`) on the versions thread, silently.
- Held locks are kept in `laurus/locks` (`V1`) so checkout needs no network; refreshed when the host is asked. `git-lfs`'s record
  is not read.
- **The editor refuses to save over a file wanting a lock** (`refuses_what_wants_a_lock`, `wants_a_lock`), since a rename would
  pass it.

No other transfers.

## A scene in conflict

Git merges lines; `laurus-scene` merges the three versions as scenes (`Merge::of`, `merge.rs`), asking only what is left.

- Compared as written and folded, stepped, values plain (`merge/compared.rs`); unsaid equals unsaid except in prefab changes;
  prefab files unread; `Strays` merged.
- One-sided or identical changes are taken (`Alone`); `rewritten` shares `fields_that_differ` for external writes.
- Differing both-sided changes are `Conflict`s (`Over`, `Stand`), a part whole where one side removed it or halves would be
  refused.
- `order` goes with its parent (`goes_with_its_parent`); asked only if both moved one entity elsewhere under one parent.
- Delete against change is one question with what was deleted with it; kept needs its parent; deleted children go to the other
  side's parent or none, named (`Settled`'s `let_go`).
- Two entities added under one id are one whole question.
- A parent ring is one question over all its parents (`rings`), so no allowed answers close one.
- Called-anew lines are never asked (`CalledAnew::merged`).
- A merge that is no scene with all ours or all theirs is refused (settled whole); `Merge::settled` reads its own result back.

## What changed in a scene

`SceneDifference` (`merge/difference.rs`) tells two versions of a scene by entity, part and field, for the Git pane to show a
changed file and one of a commit's.

- **One comparing, the merge's**: values plain and folded, `part_since` saying whether a part came, went or which fields
  differ. A new way of comparing goes there, never beside it.
- Entities stand in id order, as the file and the merge have them. One that hangs elsewhere says so and not its `order` too.
  A prefab's instance is told by its changes, so an entry under an id inside another is neither added nor removed by coming or
  going, only by `gone`. A side that is not there is an empty scene.
- **Shown as a scene only where both sides read as one**, `As text` beside it. One that does not read, or is over
  `MOST_BYTES_READ_AS_TEXT` (the merge has no bound of its own), is shown as text with why (`AsScene`). Stories, materials and
  effects are text.
- Read and compared on git's thread with the open registry. An edit to the registry's parts is heeded when the file is chosen
  again, as the lines are.
- Not told to an agent: the server has no tool of git.

## Remotes

- A pull fetches the configured or only remote and fast-forwards or merges; a push refuses when behind (`BehindTheRemote`,
  `Refusal`).
- **gix does not push**, so `push` speaks receive-pack over gix's transport with a `gix-pack` pack.
- `file`, `ssh` (system ssh), `git`, `http(s)`; others like `ext::` are `UnreachableScheme`. Ahead and behind come from local refs.
- **Git's `http` settings apply to commits and large files** (`Settings`, `web.rs`: proxy, ssl*, `extraHeader`, nearest to the
  address, only from the person's files, never the project's). gix's reqwest heeds none, so the client is built by us
  (`transport_options`, `configure_client`, per host `client_for`). Roots replace the system's; environment proxies never to
  localhost.
- rustls with ring, installed on first use (`speaks_tls`), system roots; ring kept on purpose (`dependencies.md`).
- Credentials come from the person's helpers (`answers_for`), never a terminal prompt; none over plain HTTP.
- Progress by `Progress`, `steps`, failure `Doing`, `Refusal`. gix cannot cancel a waiting host, so fetch and push run on a
  thread (`unless_it_hangs`, `LONGEST_FAREWELL`) left to end itself. Moving files is never abandoned.

## In the editor

- **Git runs on its own thread** (`Versions`; `Deed`, `Done`), so no frame waits; `--picture` uses `answers_git_at_once`. The hub
  has its own (`Histories`, `Repository::looked`, `Repository::history`; `editor.md`, *The hub*).
- Re-looked at on open, save, external write, focus, deed, button, and every `LOOKS_EVERY` while seen.
- `Pane::Git`: branch, Pull and Push, changes, history (`MOST_COMMITS`) and put aside views; Merge lists branches; a merge
  underway replaces changes, rows Ours, Theirs, As edited, Finish and Abort.
- What is ticked is put aside or thrown away from *More* beside Commit and the palette, one file from its row. Mending is there
  too and on the newest commit; renaming and removing branches is under the branch chosen.
- **Nothing is lost unasked**: throwing away names each file and which of them are not saved, which the editor keeps and follows
  the disk beside; what was put aside and a branch with commits of its own are asked about (`Dialog`).
- A conflicting scene unfolds into questions by entity (`panels/conflicts.rs`). **Nothing is written and Settle is off until all
  are answered**; multi-answers touch only questions. Unreadable or deleted sides are settled whole with why (`Reconciled`,
  `NotReconciled`), read on git's thread with the open registry.
- Changed files carry a letter (`letter_of`).
- Large files menu tracks kinds (`track`, `.gitattributes`), only adding, never removing lines. Missing, broken and
  `BYTES_HEAVY_IN_GIT` files head the list; `Dialog::Heavy` asks before committing one (history keeps it, hosts refuse over 100
  MB). `Dialog::Spare` asks before freeing.
- Locks are asked only by user action or after pull and push of a large-file project (**nothing reaches the network unasked**);
  padlocks on rows (`panels/locks.rs`); `Dialog::TakeALock` before taking another's (`Ask::Unlock` rechecks owner).
- Stop replaces Pull and Push while stoppable (`can_be_stopped`).
- **Commit, mend, put aside, take back, switch, pull, merge, settle and abort ask about unsaved work first.**

## Tests

- `laurus-git`'s `suite`: repositories in `CARGO_TARGET_TMPDIR` with a made-up author and `ASKS_NO_HELPER_OF_THE_PERSON`, or the
  person's helpers would be handed and keep test credentials. Remotes are bare neighbours, a local server over `git
  http-backend` (`Served`, `Shelf`, `Conduct` for lies), and a dead port for HTTPS; nothing reaches the network.
- `git_lfs_itself_agrees_with_what_was_written_where_it_is_installed` is silent without it, as the tests that hand what is put
  aside to `git` and back are without that. Editor lock tests use `Host`.
- What the pane asks before anything is lost, by keys and as told to a reader, is held with no device
  (`editor/versioned/tests.rs`).
- Scene merging is held by a table of cases, sides exchanged, and any three texts under any answers, which the difference of
  two of them is held by too.
- `fuzzed.rs` and `large/fuzzed.rs` break diffs, push reports, the log of what is put aside, pointers, batch and lock answers, config.
