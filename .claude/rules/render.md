---
paths:
  - "crates/laurus-render/**"
  - "crates/laurus-vk/**"
  - "crates/laurus-shader/**"
---

# The renderer

The Vulkan instance and the choice of a device are built; the rest are the decisions the first
code is written against. Each becomes a rule with its test as it lands, and the order of work
is `docs/ROADMAP.md`.

## The frame

1. **Geometry is rasterized, with deferred texturing.** The raster pass writes visibility
   (which triangle of which instance covers a pixel, and depth), not shaded attributes. A
   second pass reads it, fetches the vertices and textures, and fills the G-buffer. A material
   is evaluated once per visible pixel whatever the overdraw, and no pre-pass has to agree
   with a shading pass bit for bit.
2. **All lighting is path traced from the G-buffer.** The G-buffer is the primary hit, so no
   primary ray is traced; direct light, shadows, reflections, indirect light and emission all
   come from rays leaving it. There are no shadow maps, no clustered light lists, no probes
   and no screen-space stand-ins.
3. **The traced signal is reconstructed**: reused across pixels and frames, denoised, and
   upscaled where the output is larger than what was traced.
4. **Display mapping is last** (`color.md`).

**A device without hardware ray tracing is refused at start with an error that says what is
missing.** Supporting one would mean writing the raster lighting path this design removes.

## Scale

Laurus is for open worlds and dense photorealistic scenes. Every structure is chosen for the
world it must eventually hold, not for the test scene in front of it.

- **A frame's cost follows what is loaded and seen, never the size of the world.** No pass
  walks every object, light or texture that exists; anything per-object is built
  incrementally or culled on the GPU.
- **Everything streams, against a budget.** Geometry, textures, acceleration structures and
  scene cells come and go as the view moves; each has a memory budget and a per-frame work
  budget, and a request past the budget waits or is served at a coarser level rather than
  hitching the frame or failing.
- **Coordinates are relative to the camera on the GPU.** World positions are wide on the CPU
  and are rebased before upload, so precision does not fall with distance from the origin.
- **Detail is continuous.** Geometry is stored in clusters with levels of detail chosen per
  cluster on the GPU, and what a ray hits is chosen with the same care as what is rasterized,
  so the traced world and the rasterized one do not visibly disagree.
- **Many lights are the normal case.** Sampling scales with the lights that matter to a
  pixel, not with the lights in the world.

## Vulkan

- **Vulkan 1.4 through `ash`, called only inside `laurus-vk`** (`dependencies.md`). The
  renderer sees safe types: a handle that cannot outlive its device, a buffer that knows its
  size, a command that cannot be recorded in the wrong state.
- **Required**: Vulkan 1.4 (`BASELINE`), asked of the loader and of the device by number; the
  extensions of `EXTENSIONS` (acceleration structures, ray tracing pipelines, ray queries and
  the deferred host operations they lean on); and every `Feature`: buffer device addresses,
  the descriptor indexing a global table of textures needs, timeline semaphores, dynamic
  rendering, synchronization2 and the three of ray tracing. What is merely useful (mesh
  shaders, present timing, HDR metadata) is optional and probed when its code lands.
- **A feature is declared once.** `Feature` is the list; the one `match` in `features.rs`
  ties each to its field of Vulkan's structures, and both asking a device what it offers and
  asking for it at creation go through that match
  (`every_feature_asked_for_is_the_one_answered`).
- **A device that cannot run laurus is refused with everything it lacks.** `missing` is pure
  and names each lack; `NoAdequateDevice` lists every device found with all of its, and says
  so when none was found. `each_feature_left_out_is_named_alone` and
  `each_extension_left_out_is_named_alone` break it one requirement at a time.
- **Of the devices that can, the kind decides**: discrete, integrated, virtual, other, and a
  software one only when nothing else will do (`Kind`); of two of a kind, the first the
  loader lists.
- **A requirement is added with the reason it cannot be optional.** Hans required
  `VK_KHR_unified_image_layouts` for the driver it was written on and could not start
  elsewhere; Windows is promised, so a requirement is weighed against every driver.
- **Validation and synchronization validation run in debug builds**
  (`Validation::of_this_build`) where the layer is installed. An error the layer reports is
  logged and kept as a `Complaint`; every test that touches a device asks for
  `Validation::Required` and ends by asserting that none was heard, and
  `an_error_from_validation_is_heard_and_kept` proves the ear works. The tests need a device
  that can trace rays; `LAURUS_GPU=skip` passes over them.
- **What a handle was made from, it keeps alive.** A device holds its instance, as everything
  made from a device will hold the device, so nothing is destroyed under what still uses it
  and no order of dropping is wrong (`a_device_outlives_the_instance_it_was_opened_from`).
- **The frame is a graph that is sorted, not a list that is ordered by hand.** A pass declares
  what it reads and writes; order, barriers, lifetimes and which queue runs it follow from the
  declarations. Hans executed passes in registration order with one state per image, which
  made work on a second queue "a replacement graph".

## Shaders

- **Slang, compiled to SPIR-V by `slangc` while building**, never at run time and never linked
  in; `laurus-shader` drives it from a build script. A BSDF, a light and a material are
  interfaces with implementations, not `#define` variants.
- **A struct shared between Rust and a shader is declared once.** The Rust mirror, descriptor
  layouts and push-constant blocks are generated from the compiler's reflection. Hans declared
  each twice and kept them equal by test, and layout drift was still one of its largest
  classes of bug.
- **Shader source keeps the no-comment rule**; the lexer already reads `.slang`
  (`rust-style.md`).

## Carried over from hans

Each of these cost hans a bug no validation layer reported.

- **A GPU object replaced while a frame may still use it is retired for the frames in flight,
  never dropped.**
- **A non-fatal error in a pass never loses an acquired swapchain image.**
- **Staging is a transaction**: once recorded it is submitted, and a failure rolls back the
  one asset, not the batch.
- **Depth is reversed with an infinite far plane, everywhere**: every comparison, reduction
  and bias follows the one convention.
- **Temporal history belongs to a view.** A cut, a teleport or a new view resets every
  consumer of history, and a history read names the pixel grid it was written in.
- **An acceleration-structure instance follows its object's transform every frame**, static
  or not, and is built from the same vertices the rasterizer drew.
- **A ray names the instances it may hit** with an explicit mask; none is traced against
  everything by default.
- **Light is counted once.** An emitter that is sampled as a light does not also contribute
  through a path that happens to hit it.
- **A resource shared across queues carries its dependency on a timeline**, and one queue's
  stage mask is never copied into another queue's barrier.
- **A surface format is rated with the colour space it is paired with**, never alone.
- **A vendor runtime is loaded by full path against a pinned digest**, never by a bare name
  the working directory could answer.
