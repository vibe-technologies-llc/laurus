---
paths:
  - "crates/laurus-asset/**"
  - "crates/laurus-core/**"
---

# Assets

`laurus-asset` turns what other programs wrote into what the renderer can load, and keeps the
result. It knows nothing of the GPU: what the two share is vocabulary in `laurus-core`.

## What is shared with the renderer

- **A `Corner` is twenty bytes** (`BYTES_OF_A_CORNER`): the position in three signed sixteen-bit
  steps on its mesh's `Grid`, a cube so one scale undoes all three; the tangent as an angle about
  the normal with its handedness in the sign; the normal folded onto an octahedron; and the
  texture coordinates whole. A shader unpacks the same bytes, so packing lives in one place
  (`a_corner_comes_back_within_a_step_of_where_it_was`).
- **A `Hold` is sixteen bytes a corner** (`BYTES_OF_A_HOLD`): four joints of the mesh's skin and
  the share each has in it, which add up to one. glTF may name more; the strongest four are kept.
- **A `Coding` is how texels are stored**, block compressed or not, and says how many bytes a
  level takes and how levels halve.

## Import

- **glTF is read by a reader of our own** over `serde_json` (`gltf.rs`), text or binary. The
  published crate does not read quantised attributes or what extensions carry without going
  around it. Read beyond the core: punctual lights, emissive strength, specular and gloss,
  transmission, index of refraction, volume, diffuse transmission (the share alone: its own colour is not read), quantised
  meshes and textures in DDS. A document that requires anything else is `NeedsExtension`, never half read.
- **A link stays inside the folder of its document** (`a_link_stays_inside_its_folder`), counts and
  offsets are checked before they are used, and nodes are walked with a list and a mark, so a
  tangle is `TangledNodes` and no depth overflows.
- **A position that is no number refuses the mesh; a normal, tangent or coordinate that is none is
  put right.** Bistro carries such tangents
  (`a_normal_or_a_coordinate_that_is_no_number_spoils_nothing_but_a_place_does`).
- **A mesh is one primitive with one material**, and a `Placing` puts it in the world, so a node
  that shares a mesh shares its corners and its structure. Missing normals and tangents are made.
- **Factors stay in the primaries they were written in** (BT.709 for glTF, which says to ignore
  what an image claims); the shader multiplies factor by texel first and converts the product
  once (`color.md`).

- **What moves in a model is its `Rig`**: joints, each under one that comes before it; skins, which
  name joints and what brings a corner into each; and clips of tracks. Every node of a document with
  a skin or a clip is a joint, so anything in it can be gripped by name; a model with neither has an
  empty rig. A
  placing `Follows` nothing, a joint or a skin, and a lamp may have a joint of its own.
- **`Rig::stands` blends by share**: what several clips give a joint is weighed against each other
  and what is left of one is the rest it was written in, so a clip fades in from rest and a joint no
  clip moves stays there. `bends` is what a skin does to its corners from that.
- **A clip without a name is `clip 1`, `clip 2`**, and one whose times run backwards or whose keys
  are fewer than its times refuses the model (`UnevenClip`).
- **A skinned placing's own `rows` are its first joint's at rest**, which is what a solid model is
  made from; what is drawn is placed by the pose alone, as glTF asks.

- **Plain shapes are made as glTF** (`Plain::as_glb`), a metre apart in their grid, and written into a
  new project as files like any other, so there is one way a model comes in and a person can replace
  them. `Plain::Reed` is the one that moves: four joints and two clips, `sway` and `bow`.

- **Plants are made the same way** (`Plant::as_glb`, `laurus plant <what> <file.glb>`): grass, a bush, two trees and
  a stone, all of them real geometry and no cut-outs, so a ray never asks a texture whether a leaf is there. Grass is a
  wide mat and not a tuft: rays pay for every box they pass, and few wide boxes overlap less than many small ones.

## Lighter meshes

- **`Mesh::lighter` is what a mesh is from afar.** One of many pieces, as leaves, blades and twigs are, loses pieces
  (`sparser`): the large outlast the small, and what is left grows wider by what is gone, so as much is covered
  (`a_sparser_mesh_has_the_share_asked_for_and_covers_as_much`). Collapsing edges would eat them instead. One of
  a single piece, or with pieces too large to lose, is gathered into cells (`coarser`), its sheets of texture kept
  apart.
- **`Model::as_one_thing` is a model as a mesh a material**, every placing folded in: what is strewn is an instance a
  material, however many nodes its file has.

## Textures

- **Texels are halved in linear light**, colour weighted by its alpha so what is cut away does not
  bleed in, normals made unit again, and a cut-out keeps the share of it that is kept at every
  level (`a_coarse_level_covers_as_much_as_the_finest`), so foliage does not thin with distance.
- **What is not already compressed is, in pure Rust** (`block.rs`): colour in BC7 by its mode of
  one line with alpha, normals in two independent channels of BC5 with the third derived, and
  roughness and metalness in BC5, where they cannot pull on each other. Intel's Sponza, 80
  textures of 4096 pixels, is cooked in seven seconds on sixteen threads; that crate is compiled
  optimised even in a debug build for it.
- **A DDS is taken as it is**, its blocks read in the curve its role asks for. Roughness then sits
  where glTF puts it, which `RoughnessIn` says.

## The library

- **Everything cooked is named by a digest of what it was cooked from** and what it is for
  (`Library`), so cooking is incremental with no list to keep, the same picture is stored once, and
  the folder can be thrown away. `COOKED_AS` is raised when the cook would make something else of
  the same source. A model is named by its document and by the length and time of every file it
  links to, since reading two gigabytes to see that nothing changed is what a library is for
  avoiding.
- **Every stored file starts with one header** (`stored.rs`): what wrote it, its `Kind`, its
  version, its length and a digest of the rest. It is checked whole before anything reads it, and
  an older version goes through every `Step` since, in order
  (`each_older_shape_goes_through_every_step_since_and_the_newest_through_none`). A kind's version
  is the number of its steps and one more, so a step cannot be forgotten in it.
- **Written beside, synced and renamed** (`write_whole`).
- What is read back is checked again for sense: an index names a corner the mesh has, a material a
  texture the model names (`a_model_that_names_what_it_does_not_hold_is_refused`).

## Packs

- **A pack is one file that is read as the folder it was made from** (`pack.rs`, `files.rs`): a path that
  goes through a file ending in `.laurus` goes on inside it. `files::{is_file, read, opened, when_written}`
  are how every reader of a project's files looks, so a scene, a script, a font, a sound and a model
  are found in a pack by the same lines that find them in a folder. Only what is never packed
  (settings, saves, the library) goes to the disk around them.
- **It is the stored header, an index and the files one after another.** The header's digest covers the
  index, and the index has a digest for each mebibyte of each file, so opening a pack of gigabytes
  reads its index alone and no byte reaches a caller unchecked. Where a file begins is added up from
  the lengths rather than written, so no index can name a place twice or outside the pack.
- **A model in a pack is already cooked**, under the name of the document it was cooked from, and its
  textures are in `cooked/textures` by their digests, where `Library` looks as it does on the disk.
  `imported` reads it and imports nothing.
- **`links_of` is what a document brings with it**, which an export leaves out, as it is in the cooked
  model.
