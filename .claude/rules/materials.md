---
paths:
  - "crates/laurus-scene/src/{material,nodes,shared,wears}.rs"
  - "crates/laurus-scene/src/nodes/**"
  - "crates/laurus-runtime/src/{materials,models,portrait,shared_values,workshop}.rs"
  - "crates/laurus-runtime/src/materials/**"
  - "crates/laurus-runtime/src/portrait/**"
  - "crates/laurus-runtime/src/models/**"
  - "crates/laurus-render/src/world/outfits.rs"
  - "crates/laurus-render/src/coded.rs"
  - "crates/laurus-render/src/world/coded.rs"
  - "crates/laurus-render/shaders/{coded,launched,vocabulary}/**"
  - "crates/laurus-vk/src/{code,launch}.rs"
  - "crates/laurus-vk/src/code/**"
  - "crates/laurus-shader/**"
  - "crates/laurus-editor/src/**"
  - "scenes/materials/**"
  - "scenes/shaders/**"
  - "scenes/{dressed,fabrics,polished,skins,wired,worked}.toml"
  - "scenes/puddles/**"
---

# Materials of a project's own

A material is a project file told by its header, and what stands in a scene says which it wears. A model's own materials stay
in it (`asset.md`).

## The file

- **`laurus = "material"` then values and pictures at top level** (`MaterialFile`, `Material`, declared by `part!`; never on an
  entity). A field said is kept even if usual, since it may stand over another.
- **Colours are linear BT.709** and brought into the colour picture's space; glow is colour and absolute nits, untouched by the
  model's `nits` or `kelvin`.
- **The finish is cooked over the relief beside it**, rougher from afar where bumps are lost, so changing either may recook.
- **Eleven pictures, each read by its slot's role** (`pictures_of_a_material`), laid out as glTF has them: finish with
  roughness green and metal blue, normals green up, occlusion red, sheen alpha its roughness, seep colour with share in alpha,
  seep forward red, coat amount red and roughness green plus its own normals, grain direction red-green strength blue. A wrong
  role would brighten it as colour. A value multiplies its picture, so metal picture beside `metal = 0` shows nothing.
- Nothing is culled by facing, so there is no two-sided switch.
- **Cloth is `sheen` and `sheen_roughness`** (black costs nothing), not on glass; `lets_through` for curtains. Sample
  `scenes/fabrics.toml`.
- **Seeping light is `seeps`, `seeps_millimetres`, `seeps_forward`** (published measures, any size), return colour is
  `colour`; nothing without a share. No preset names (*Light that seeps* in `render.md`; `scenes/skins.toml`).
- **Coat (`coat`, `coat_roughness`, `coat_relief_picture`) and grain (`grain`, `grain_turned`)**: coat roughness is its own;
  without its relief the coat lies level; `roughness` is across the grain; both free without strength (*Coats and grains* in
  `render.md`; `scenes/polished.toml`).
- **`after` says only what differs** (`resolved`); unsaid is usual; rings and more than `MOST_MADE_AFTER` are refused.
- **Values are asked in one place**: `resolved` for the chain, `dressed` (`materials.rs`) for the renderer. Scenes name files,
  never value lists.

## What wears it

- **`model.wears` is a line a wearing** (`Wears`): `file` for all, `slot: file` for one, `slot:` keeps its own. A slot is the
  model's material name or `material 1` (`asset.md`). It is text, so prefabs, styles, scripts and cutscenes set it.
- **It changes only the look**; sound, solidity, breaking and break insides go by the model's own material.
- **Wearers share meshes** (`models/dressed.rs`): one outfit per set of lines (`World::puts_on_what_is_lent`) pointing at one
  material row. A dressed slot no longer shows what a clip turns in the model's own.
- **A mesh is made for what it wears** (`MadeFor`): a first glow, hole or transmission brings the model anew as such, lighting
  nothing until then.

## In the editor

- **Material changes are document deeds beside the scene's** (`document/own_files.rs`), one a drag, worn at once, written with
  and before the scene's save; unsaved ones are recovered with it. A document holds only opened materials.
- **Outside writes are merged field by field**; a broken file is said once and never overwritten.
- The inspector shows a material instead of the selection (`panels/inspector/material.rs`, `Bench::opens_a_material`,
  `Bench::material_in_whole` dims inherited rows). A finish or glow picture brings `metal = 1` or a brightness in the same deed.
- Seen on a ball or chosen model, traced with drafts on the portrait thread (`Portraits::of_a_material`, `FittingRoom`); not
  cached on disk.
- New ones are made plain, from a picture, or after another; the file is written then and undo leaves it. A moved material or
  picture is renamed in the scene, `wears` and descendants in the move's deed.
- What a model wears is a row for all and one per slot (`panels/inspector/wears.rs`, `Stage::slots_of`).
- **An agent is told them by `read_entities`** (`slots`, each a name and the file it wears, `slots_of_a_model`), read
  from the head of the model the library has cooked, with no card: a model not brought in yet tells none, and no file
  outside the project is said.
- **Dropped on the view it is worn by the slot under the pointer, Shift by all** (`Viewport::would_dress`, `Pointed`); a tree
  row wears all. *Wear a material* and *Put it on what is selected* cover selections and keys (`editor-aloud.md`).
- A dropped outside material or picture is copied in, a material with what it names (*Files from another program* in
  `editor.md`). Fetched ones get a file (`fetch.md`).

## How it is brought in and followed

- **`Materials` (of `Models`) brings each on a thread** with coarsest levels first (`streaming.md`), dropped after half a
  minute unworn.
- **A value change rewrites the row the same frame** and loads nothing; a changed picture loads with the old worn. Cut-out
  coverage is kept in smaller levels per eighth of threshold, so dragging cooks at most eight times.
- The chain and pictures are watched (*Files written again* in `scene.md`); a broken rewrite keeps the old; a missing material
  wears the model's own, a missing picture leaves its slot empty; both are said.
- Drafts stand before the disk (`Stage::drafts_a_material`).
- **Every project material is cooked ahead and exported with what it names** (`Gathered`), scene-named sources included.

## A surface worked out by code

A material's `code` names Slang that works out the surface (`scenes/worked.toml`):

```slang
import laurus;
struct Properties { [Colour(0.05, 0.11, 0.015)] float3 moss; [Picture("relief")] Picture bumps; };
Surface surfaceAt(Place place, Properties my) { ... }
```

- **One function over one vocabulary** (`shaders/vocabulary/laurus.slang`): `Place` in, `Surface` out; grain's way is in the
  world (`alongTurned` for degrees). Colours linear BT.709, glow nits; a finish picture reads roughness red, metal green. A
  vocabulary change changes its digest and reworks everything.
- **Widths come with the spot, never screen derivatives** (rays have none): `Spot`, `Sides`, `metresAcross`; it asks picture
  levels as usual (`streaming.md`).
- **Properties come from compiler reflection** (number, colour, switch, picture, `data`, `channels`); another kind is
  `PropertyNotHeld`, at most `MOST_PROPERTIES`. `[values]` sets them, inherited, renamed and merged as fields; unknown ones are
  left and said, numbers clamped. **A value is a row written, never a compile.**
- `import` and `#include` find project texts beside and above, nearest first, `_` for `-` too.
- **A move keeps every import meaning the file it meant** (`brought_in_by` for the places looked in, `found_where` for which
  of them is there, before and after). A text whose own import would find something else, the moved text's too, has that name
  alone respelt in its kind (dots or quotes, `spellings_of`), from the nearest folder above that reaches it, never by `..`.
  Where none does, a nearer namesake would be found, or only the game under a mod imports it, the move is refused
  (`ImportedBy`). Where a text that would be respelt (on disk or in its unsaved tab) or a moved file is open with changes not
  saved, the move is refused (`HasChangesNotSaved`), or with `ImportedBy` where its unsaved words cannot be respelt; undoing or
  redoing writes the disk and warns when an affected tab is unsaved. An import that found nothing is left.
- **The same surface wherever met** (*Materials of code* in `render.md`).
- **`alpha` is coverage by chance, never blended**; `letsThrough` is transmission to behind. Everything that looks goes by
  the same holes, and a mesh is remade for code that begins to cut.
- **What code uses is read from its text** (`what_is_heeded_of`): naming `.alpha`, `.seconds` (cuts vary in time),
  `.letsThrough`, `.sheen`, `.seeps`, `.coat` or `.grain` costs those paths; others compile without. A property named `alpha`
  counts too (cost only). A node `surface` names them only where wired or set.
- **Refused with a word** (`NotByCode`): `alpha`, `transmission` or `lets_through` beside `code`. Code is never glass; its glow
  is only hit by chance so small bright ones are grainy; it moves no corner; other file fields are ignored.

### How it is compiled and kept

- **`slangc` is run, never linked** (`Workshop`, `workshop.rs`, `worked_out`), about 0.25 s a text on the material's thread,
  `AT_ONCE` at most; frames do not wait.
- **Kept in the library by a digest of the texts** seen from the named one, with vocabulary digest and compiler version; a
  mismatch or broken file is redone where there is a compiler, else what was cooked goes on.
- **The last that compiled stays** while the new one compiles or fails; never-compiled (or pipelines not yet made) shows
  `LOOK_WHERE_CODE_DOES_NOT_WORK`, a raspberry nobody mistakes for a choice.
- `laurus cook`, export and packs carry it, so players need no compiler; packs are looked through first.

### What is guarded and what is not

A text in a stranger's project is code run on the person's card by a compiler run as them; do not open what you would not run.

- Compiles are capped: 10 s, 256 KB and 64 messages, 4 GB memory and 16 MB a file on Linux (`desk.rs`), a text a megabyte and
  64 files.
- **Nothing outside the project is read**: only gathered texts are laid in a fresh folder, texts are read as the compiler reads
  them (splices, raw strings, macro-spelled names refused), and what it says it read is held to the folder
  (`ReadsWhatIsElsewhere`).
- **Output is distrusted, cooked files most** (`code.rs` of `laurus-vk`): allow-listed instructions, no storage outliving the
  call, no recursion, 32-bit only, capped lengths (`Refused`). It reaches only its values, their pictures and the place, each
  ask checked again.
- **The compiler itself is not sandboxed.** Exports get no compiler (`Workshop::with`, `Roots::are_packed`).
- **A loop budget** (`MOST_A_CALL_GOES_THROUGH`) paid by every loop not seen to end; spent, the pixel is raspberry. A counted
  loop between constants is left as written; a single pass over budget is `WeighsTooMuch`.
- **The budget saves the card, not the frame**: half a second a frame is possible. An out-of-range array read means nothing.

### Written in the editor

- Declared properties are inspector rows (`coding.rs`, `panels/inspector/coded.rs`), rows of the last compile kept on errors,
  unclaimed values removable.
- The plus in the empty Code row writes a text beside the material that begins as it was (`WRITES_ITS_CODE`); nodes are taken
  over instead.
- It is edited in the Scripts pane (*The Scripts pane* in `editor.md`), checked as typed, worn on save; importable-only texts
  are checked through an importer. Moves follow into the materials and the texts that import (below).

## A surface made of nodes

Nodes on a canvas come to Slang like any code, so all of the above holds (`scenes/wired.toml`).

```toml
[nodes.paint]
is = "colour"
usual = [0.03, 0.09, 0.16]
[nodes.end]
is = "end"
colour = "paint"
```

### What the file says

- **Nodes are in the material file under `[nodes]`** (`Nodes`): what it `is`, `lies`, settings and sockets, a text being a wire
  `node` or `node.output`. Only unusual things are written; unplaced nodes are laid out.
- **The Slang is derived, never stored** (`Nodes::told`, deterministic).
- **A number is a value, not a compile**: `As::Worn` reads numbers from the row, past `MOST_WORDS_HELD` they are compiled in;
  `As::Read` writes them for a person, same picture.
- Numbers, colours, switches and pictures are properties unless `offered = false`; setting an offered row on the nodes'
  material changes the node, so one number is never said twice.
- In a chain the nearest file with code or nodes counts; `code` beats nodes in one file, which are kept aside. Outside changes
  merge per node.

### What joins what

- **A wire carries one kind** (`Carries`); sockets widen without guessing, never narrow (`apart`); a sum `of` widens with its
  wire.
- An unwired socket has its own or usual value.
- **Errors are a `Fault` at its node** (ring, missing node, bad wire, not one end, bad group); the editor refuses to make them
  (`NotDone`), a file may, and then the last compile is worn or raspberry. Compiler errors map to nodes (`Told::node_at`).
- Capped by `MOST_NODES`, `DEEPEST_GROUP`, `MOST_ONE_AFTER_ANOTHER`; any text is read and written back the same or refused.

### Which nodes there are

- **The table is `nodes/sorts.rs`** (`Sort`), shared with effects (`Making`; a material refuses effect nodes); the editor, text
  and `describe_parts` read it, and nodes call the vocabulary.
- **Each node's arithmetic is written again in Rust** (`nodes/by_hand.rs`) for the canvas pictures;
  `every_node_draws_what_its_arithmetic_says_by_hand` holds the card to it. A new sort needs both and an example in
  `panels/nodes/examples.toml`.
- A `code` node holds lines of Slang and reads no picture. A group is a function with `takes` and `gives`, part of its
  material. `relief` calls its height three times.

### On the canvas

- The Nodes pane (`panels/nodes.rs`) is no part of a layout until asked; it hides the world between panes when before the view.
- Every edit is one deed through `noding.rs`. Nodes are added by search (offering only what fits a dragged wire), pictured by
  hand on a thread (`panels/nodes/pictured.rs`), ramp and curve stops on a strip (`panels/nodes/stops.rs`).
- A dropped or pasted picture becomes a node, its content guessed from name or texels. Copied nodes are text (`Copied`).

### Going on in Slang

*See it as Slang* changes nothing. Taking over is one deed writing a `.slang` beside; nodes stay aside, undo or *Go back to
the nodes* restores, and the text file stays.

### Slang read into nodes

`Nodes::untold` reads a surface written by hand and gives the same surface as nodes, with a `Report` of what stayed code.

- **A reader of our own over a small part of Slang** (`nodes/untold/`), no compiler. What it does not know within a function
  is kept as text with the names it reads. Sizes, nesting and the work spent are capped, and it is fuzzed.
- **The same values or code.** Only what comes to the same value becomes nodes: whole numbers are not divided as fractions,
  `/`, `pow` and `sqrt` only where the sign is certain, two numbers are never narrowed or made by a node that has no way.
- **Code holds the smallest stretch that will do**: one expression where its value is carried by a wire, else the statement,
  else the rest of the body where it may return early. The words are those written, names taken as sockets apart.
- **Nothing is changed or dropped silently.** An expression with an effect (`++`, `--`, an assignment, a call of a
  function with an `out` or `inout` parameter) is never taken into nodes: its whole statement is code. A surface that
  writes `place` or `my`, or a kept stretch that gives a name again within, is one node of code. A way a constant
  condition never takes is named in the report (`never_run`).
- **The tests hold the text the made nodes tell to the values of the text read**, run by an evaluator of their own
  (`nodes/untold/tests/eval.rs`); what it cannot run is listed in `CANNOT_RUN`, and every statement of `surfaceAt` and
  of a function inlined or grouped is either nodes or named in the report.
- **A code node cannot import**, so the functions, structs and constants it needs are written inside it, in `struct Own`.
  A picture read within such lines cannot be kept and is refused.
- **What still makes no whole graph is one node of code** (`is_one_piece`), and a graph is read back and told before it is
  given out.
- Properties are offered nodes with their bounds and hints; a comment is named in the report and is on no node.
- ***Show it as nodes*** (`SHOWS_IT_AS_NODES`: the inspector, the Nodes pane, the palette, and `show_as_nodes` for an
  agent) is one deed: it writes `[nodes]`, takes `code` out and leaves the text file and `[values]`. A text that does not
  compile is refused. Where it is exactly what the nodes kept aside tell, the material goes back to those
  (`is_what_its_nodes_tell`).

## Values every material can read

Project-wide values (rain, house colours) that any code or node material reads (`scenes/puddles`).

- **`values = "values.toml"` in `project.toml`** (`SharedFile`, `[values.rain]` with `is` number, colour or switch, `usual`,
  range, hint; at most `MOST_SHARED`).
- **Read by `[Shared("rain")] float rain;` or a `shared` node**; no row, `[values]` or `after` sets it.
- **It is a word in each reading material's row** (`World::rewords`), so the card reads nothing extra and nothing compiles; a
  shared block was refused as a buffer bound in every pass for projects with none.
- Compiled text is kept with the names and kinds it reads; a gone or changed one is told at its line or node and the last goes
  on. A pack's values go by its name (`forest/rain`, `as_shared_in`).

### Set by a game

- **A `sets` part on any entity sets a value while present** (`Sets`, `shared_values.rs`), first id winning, held to range;
  saves, network and lanes have it as any part, and nothing writes the project's file.
- `set_shared_value` finds or makes the setting entity with a stable id (no id, not told); `shared_value` reads.
- **A change forgets remembered light as a lamp's would**; `lights = false` skips that, and said wrongly light trails.
- Costs a row write per material per change (64 per frame, 0.7 ms debug), nothing when still.

### In the editor

Rows in the inspector (`panels/inspector/shared.rs`), document deeds (`document/own_files.rs`). A node joined to a socket reads
the first fitting value, and `Shared("` offers names. **A rename is not followed into readers**, which say it is gone. Portraits
use the project's values.
