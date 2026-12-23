# Defects

What is shipped and wrong. `ROADMAP.md` explains the entries.

## Rendering

- [M] **Rough metal is too bright by paths** (`render.md`): under perfectly even light, where it should be as bright as what is around it, by
  about 12% at a roughness of 0.2 and 26% at 0.5, in a closed room that glows as under a sky. By raster it is exact.
- [M] **Bright patches on a dim wall as it is played** (`render.md`): the nearest pillar of the `lanterns` view of `intel-sponza` has soft patches of light a tenth of its
  height wide after 64 frames, still and walked, that its settled picture has not. They were there before light was remembered by what a surface could see.
- [S] **A dim wall beside far lanterns comes out short of light as it is played** (`render.md`, *Reconstruction*): within 20 pixels of one it has 0.86 to 0.93 of what it should, in the small
  scene of the `leaking` tests, which look for too much light alone.
- [S] **How rough a terrain's cover is read from the wrong channel** (`terrain.md`): `bringing.rs` reads it from red whatever the picture, and one that comes in blocks of four channels
  holds it in green. `roughness_as_held_in` of `materials.rs` says which. Found by reading, not yet seen.

## Physics

- [S] **Pieces of a loose hollow thing thrown too fast in 3D** (`breaking.md`): where its solid is bulkier than what it is made of and it says no
  `kilograms`, the blow is shared out by what its pieces weigh and not by what the whole did.
- [M] **A solid turned out of the picture is felt in a flat scene as if it were not turned** (`breaking.md`, `physics.md`): a crate with a `pitch` and a
  `bearing` is drawn up to 0.2 m into the floor it stands on, and its pieces begin there and are pressed out. Mending it changes how every flat scene with
  such a thing is felt.
