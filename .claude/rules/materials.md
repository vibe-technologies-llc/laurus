---
paths:
  - "crates/laurus-scene/src/{material,wears}.rs"
  - "crates/laurus-runtime/src/{materials,models}.rs"
  - "crates/laurus-runtime/src/models/**"
  - "crates/laurus-render/src/world/outfits.rs"
  - "crates/laurus-editor/src/**"
  - "scenes/materials/**"
  - "scenes/dressed.toml"
---

# Materials of a project's own

A material is a file of the project, told by its header as a scene is, and what stands in a scene says which one it wears.
The materials a model brings are its own and stay in it (`asset.md`).

## The file

- **`laurus = "material"`, and then what it says** (`MaterialFile`, `laurus-scene`): values and pictures at the top level, under
  no table, by the same `part!` an entity's parts are declared by, so what it refuses, what it says of each field, the groups it is shown
  in and its steps derive from that one declaration (`Material`). It is never on an entity. A field said is kept though it
  says what is usual, since it may stand over another (`a_value_said_is_kept_though_it_is_the_usual_one_and_gone_once_left_unsaid`).
- **Colours are linear and of BT.709**, as every colour a person authors is, and are brought to the space of the colour picture
  as it is dressed. The glow is a colour and absolute nits; neither `nits` nor `kelvin` of the model changes it.
- **Five pictures, each read by the slot it stands in**: colour with alpha and glow as colours, the finish with roughness in
  green and metal in blue as glTF has it, relief as a normal map with green up, and occlusion by its red
  (`pictures_of_a_material`). One read by another role would be brightened as a colour is. Its value multiplies what a
  picture says, so a picture of metal beside `metal = 0` shows none. Colour and glow of two spaces are both brought into the working one.
- **There is no switch for both sides**: nothing is culled by the way it faces, in 3D or in the plane, so every surface is
  seen from behind. Cloth and sheen are no fields, since nothing shades them.
- **One made after another says only what differs** (`after`, `resolved`): a field no file of the chain says is the usual one. A ring is
  refused by the name it comes back to, and so is a chain of more than `MOST_MADE_AFTER`
  (`a_ring_of_materials_one_too_long_and_one_that_is_not_there_are_told`).
- **Who asks a material for its values asks one place**: `resolved` for what a chain says and `dressed` (`materials.rs`) for what the
  renderer is handed. What a scene names is a file and never a list of values, so a file that says them another way
  is worn as this one is.

## What wears it

- **`model.wears` is one line a wearing** (`Wears`): a file alone is worn by all of the model, `slot: file` by one slot, and `slot:` with
  no file leaves that slot its own. A slot is what the model's file calls a material, or `material 1` by its place (`asset.md`). It is text as `variant` is, so a prefab,
  a style, a script and a cutscene set it
  (`a_model_wears_the_material_a_scene_names_and_the_one_a_script_changes_it_to`).
- **It changes nothing but the look.** What a thing sounds like, how it is solid and how it breaks go on by the model's own material, and the inside a break
  shows is the breaking's.
- **Things that share a mesh go on sharing it whatever they wear** (`models/dressed.rs`): what wears the same lines has one outfit of
  doubles together (`World::puts_on_what_is_lent`, `render.md`), which point at the one row of the table the material's own parcel has. So a hundred things in one
  material cost one row, and a value changed in it is one row written. A slot dressed so no longer shows what a clip turns in the model's own.
- **A mesh is made for what it wears where it was not** (`MadeFor`): one whose own material neither glows nor has holes nor lets light through
  has no tree of glowing triangles and a structure that asks nothing of what a ray meets. The first time a slot of it wears one that does, the
  model is brought again as if it did, on its thread, and until then it lights nothing
  (`what_glows_in_a_worn_material_lights_what_stands_by_as_the_models_own_would`).

## How it is brought in and followed

- **`Materials` belongs to `Models` and brings each on a thread**, its pictures by their coarsest levels and the rest streamed (`streaming.md`), in a parcel of its own.
  It is let go of when nothing has worn it for half a minute.
- **A change of values loads nothing**: the chain is read again, a few small files, and the row rewritten in the same frame. A
  picture that changed is fetched on the thread with the one that was there still worn. What cuts holes keeps their share in the smaller levels of its
  picture for the threshold it is cut at, in eighths, so dragging that threshold cooks a picture at most eight times.
- **All it is made after and each picture it names are watched** (`scene.md`, *Files written again*). One written again that makes no sense stays as it was.
- **What is missing is said, and the model wears its own** (`a_model_wears_its_own_where_a_material_is_not_there_or_makes_no_sense`); a picture that is
  missing leaves its slot of the material empty and is said by its own name.
- **What is drafted stands before what is on the disk** (`Stage::drafts_a_material`), for whoever edits one before it is saved
  (`a_material_is_worn_as_it_is_written_again_and_as_it_is_drafted`).
- **Every material of a project is cooked ahead and exported with what it names** (`Gathered`), worn in a scene or only by a script, and one a scene names among the
  sources comes too (`a_material_and_its_pictures_are_cooked_ahead_and_carried_by_an_export`).
