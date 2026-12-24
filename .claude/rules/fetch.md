---
paths:
  - "crates/laurus-fetch/**"
  - "crates/laurus-editor/src/fetching.rs"
  - "crates/laurus-editor/src/fetching/**"
  - "crates/laurus-editor/src/panels/free.rs"
  - "crates/laurus-editor/src/editor/tests/free.rs"
---

# Assets given away, fetched on request

The Free assets pane of the editor looks through libraries that give their work away under CC0 and brings what a person
picks into the project. `laurus-fetch` speaks to the libraries and is reached by `laurus-editor` alone, so no game carries
it and nothing an agent asks for reaches it (`mcp.md`).

## What leaves the machine

- **Nothing is asked until a person asks.** No thread, client or connection is made before the first search is sent off with
  Enter or its button: opening the pane, finding it in front from the last session, choosing a library or typing asks nothing
  (`nothing_is_asked_of_a_library_until_a_person_asks`). Small pictures are asked for as the tiles of an answer are seen, sizes as
  one is clicked, files as Fetch is.
- **A request says `laurus/<version>` and nothing else** of who asks (`SAYS_IT_IS`): no address to write to, no cookie, no
  referer, nothing of the project or the machine
  (`a_request_says_the_programs_name_and_version_and_nothing_of_who_asks`). A library that asks for more is left out.
- **What is typed goes to a library only where the library does the searching.** Poly Haven gives its whole list, which is kept
  for the session and searched here; ambientCG is sent the words.

## The seam

- **A library is a `Giver`, and what is behind it a `Gives`**: `offers` answers an `Asked` (a kind, words, where to go on from) with
  a `Page` of `Offer`s, and `forms` says in what sizes and codings one is given (`Form`, with its bytes). What a form is made of
  (`Holds`: a model with its files, loose maps, a sky, an archive) stays inside the crate. A third library is a module, its hosts and a
  line in `Giver`.
- **Poly Haven** (`poly_haven.rs`) gives models as glTF with the files each names, materials as loose maps and skies as one file, every
  file with its length and MD5. Its API is free to use by whoever names it where its work is shown, which the pane does.
- **ambientCG** (`ambient_cg.rs`) gives materials and skies as zip archives, with a length and no digest. Its few models come as OBJ, USD
  and Blender's files in one archive. The engine reads the first (`asset.md`), but nothing here takes a model out of an archive yet, so none is offered.
- **A sky is offered in the smaller of its codings, size by size** (`skies_of`). Poly Haven gives each in both, and its Radiance HDR is
  about a quarter of its OpenEXR; what the HDR rounds away is less than what is lost as a sky is cooked into blocks (`asset.md`).
  ambientCG gives OpenEXR alone, in an archive beside what else it makes of the sky, of which the one `.exr` is taken.
- **No sky wider than a scene may have is offered**: `MOST_THOUSANDS_OF_A_SKY` is `MOST_ACROSS_A_PANORAMA` said as the libraries say
  sizes, held to it where both are seen (`the_largest_sky_offered_is_the_widest_a_scene_takes`).
- A coding that is not read (a map in EXR) and a size over `MOST_BYTES_OF_AN_ASSET` are not offered. Relief is taken for OpenGL alone.

## What is received is distrusted

- **An `Address` is HTTPS to the library's own hosts**, with no port, person or password in it, and every redirect is held to the
  same (`an_address_is_of_the_librarys_own_hosts_over_https_and_carries_nobody`,
  `what_is_sent_on_stays_with_the_library`); at most `MOST_TIMES_SENT_ON` of them are followed, by us and not by `reqwest`.
- **A length is capped before anything is kept**: an answer by what its kind may weigh, a file by the very length the library said
  it has, whatever the server says of it. A file of another length or digest is refused.
- **What a library calls an asset is letters, digits, `-` and `_`** before it is part of a path or an address (`names.rs`). A file
  beside a model stays in its folder, is no deeper than four and of a kind a model links to. What an archive holds is written under
  names of ours, so none of its own reaches the disk; its entries and their sizes are bounded (`archive.rs`).
- **A model is not taken unless all it links to came with it, nor a sky unless it can be read to its last row** (`is_whole`): a file may
  be the very one the library named and still be none a scene can have
  (`a_sky_that_comes_as_it_was_named_and_cannot_be_the_sky_of_a_scene_is_refused_and_said`).
- Each reader has a target (`fuzzed.rs`, `fuzzing.md`).

## Whole or not there

- **A form is fetched into a hidden folder beside where it goes** (`staged`), each file synced, and the folder is renamed once all is
  there (`Standing::lands`). One that is dropped takes its folder with it, and one a crash left is swept a day later.
  A fetch that fails or is stopped takes the empty folders it made above that one as well, as a copy does (`Missing` in
  `editor.md`).
- **Two threads** (`Fetching`): one looks (searches, sizes and pictures; `Looker`) and one fetches, one after the other in the order asked.
  A new search calls off what is being looked at, and sizes come before pictures. Every wait is cut into steps of
  `LOOKS_WHETHER_IT_IS_WANTED_EVERY`, so Stop, another search and closing the editor take effect at once, a silent server
  included (`a_fetch_that_is_stopped_leaves_nothing_behind`). A server silent for `LONGEST_SILENCE` is given up.
- **`tokio` turns inside `Reach` alone**, one current-thread runtime for each of the two threads, and nothing outside sees it.

## Where it lands

- **`<name>-<size>/` in `models/<library>/`, `materials/<library>/` or `skies/<library>/` of the project** (`landing.rs`), an ordinary
  folder any scene names files of. It is cooked, watched, moved and exported as anything else there.
- **What is there is not fetched again**: a tile whose folder is there is ticked, dragged and placed, and `taken_in` answers with the
  file without a request (`what_is_in_the_project_is_dragged_into_the_view_and_not_fetched_again`). It is known by where it lies,
  so one moved elsewhere is offered anew.
- **A material lands as a `Swatch`** (`asset.md`): a slab as wide as its pictures are in life, a metre where the library does not say.
  A slab can be placed, looked at and laid as a floor. **Beside it lies `<name>.toml`, the same as a material file** (`materials.md`), for
  anything else to wear, naming the pictures by where they land in the project. The pictures lie there too,
  as `colour`, `relief` and `rough`, which a terrain's cover names as they are. Where colour and what it lets through, or roughness and
  metal, come apart, they are joined, as glTF has them in one.
- **A sky lands as the file it came as** and is set as the sky of the open scene, by the button under its size, a double click on its
  tile or a drag into the view, as one of the Files pane is (`editor.md`)
  (`a_sky_of_either_library_is_fetched_set_undone_and_credited_in_an_export`). Its `pack.toml` calls it a picture.
- **Where it came from lies beside it in a `pack.toml`**, the manifest packs have (`scene.md`): its name, the page of the library, who
  made it and CC0-1.0, so an export credits it and a pack made of the project says it too.

## From one project to another

- **What another project of the person fetched is taken from there** and nothing is asked of the library for it but the sizes a
  person looked at (`what_one_project_fetched_is_taken_from_there_by_another_while_it_is_as_it_came`). `Lent`
  (`fetching/lent.rs`) keeps a text a form in `fetched/<library>/` of the person's settings: what tells the form apart (names,
  lengths and digests, `Form::told_apart_by`), the MD5 of every file as it landed, and the last sixteen folders it landed in.
- **It is taken only as it came.** Every file is hashed as it is copied (`standing_as_in`), into the same hidden folder a fetch goes
  through, and one changed, gone or grown into a link turns the project down; the next is tried and then the library
  (`what_lies_in_one_project_as_it_came_stands_in_another_and_what_was_changed_does_not`). A form the library gives anew is
  told apart from the one before and fetched. A copy and no link, since a person may work on either.
- The text is a hint: one that cannot be read is as none, one of another version is stepped as every authored text is, and the
  names in it stay inside the folder (`within_a_folder`).

## The pane

- **Each state says what is so** (`panels/free.rs`): not asked yet, asking, nothing that matches, out of reach (told from an answer that is
  wrong by `is_out_of_reach`) with a button that asks again, no project to fetch into. A search that fails keeps nothing of the
  last one; one for more keeps the tiles there are.
- The sizes and Fetch stand right under the name, so they are seen in the lowest dock; the size picked is kept from one offer to the next,
  as the nearest there is, and a sky's apart from the rest: one is wrapped around the whole scene, so what is ample for a chair is
  a blur behind it (`WANTED_OF_A_SKY_AT_FIRST`).
- How far a fetch is stands beside its size and in the status line, and what came or why not is said in Messages.
- **Tests reach no network**: `served.rs`, shared by both crates' tests, answers on 127.0.0.1 from recorded answers cut down to
  small files, and `Through::Loopback` sends each address there with its host in the path, so hosts are checked as they are in earnest.
  The whole way is gone in
  `a_model_and_a_material_are_asked_for_fetched_cooked_placed_and_credited_in_an_export`.
- `--picture` waits for what a step asked of a library before the next, up to a minute, so `--pane free --clicks … --types chair
  --presses Enter` shows what came; it asks the library in earnest.
