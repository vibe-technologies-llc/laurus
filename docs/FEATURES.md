# Features

What is not built, by area, and the decisions still open. `ROADMAP.md` explains the entries
and holds what comes next.

## Rendering

- [S] **Grades, further** (`color.md`, `scene.md`): the editor's viewport shows a grade as it is changed in the inspector only once one stands at the
  view again, as it does `stops` and `white`, and *Add view from here* carries none. A `.cube` with a curve before its cube, or one marked for video's
  range, is refused, and tables made for PQ or the logs of other cameras are not offered.
- [M] **A lens and a shutter, further** (`lens.md`): while played, what a mirror shows is focused and smeared as the mirror's surface is, and what is
  inside rough or filled glass as the glass. What a blurred near edge hides is made up from what is about it, and no disc is wider than a twentieth of
  the height. A walking capture holds the world still, so what a script moves is seen smeared in play alone.
- [M] **Weather, further** (`weather.md`): lightning lights the clouds and draws no bolt; the wind drives no rain in under a porch, which a map of heights asked straight up cannot tell; and rain
  sounds the same whatever it falls on.
- [M] **The light of a doorway spread over a cell, lit by raster** (`render.md`, *Probes*): the wall and floor beside an opening are up to 57 % brighter than traced, since light
  about a place is known no finer than the lattice.
- [S] **Gaps no probe sees into, lit by raster** (`render.md`, *Probes*): an eye that stands in a gap of a third of a metre, as behind a cupboard, finds it black where it is dim when traced.
- [M] **What glows and is wide, lit by raster** (`render.md`, *What glows in one place is a lamp too*): one disc stands for the whole of it, so a floor that glows six metres wide leaves its own room a seventh too dark.
- [M] **What glows and is no lamp, lit by raster**: past the four strongest in a cell of the world, strewn in spots or made to glow by code, it is still smeared by the probes, throws no shadow and is counted twice in what they give back.
- [M] **Shadows finer than a lamp's map, lit by raster**: the stripes a fence throws on the terrace of Bistro are lost.
- [S] **What stands right before a large lamp, lit by raster**: its shadow is harder than it should be, since what blocks is not looked for that widely.
- [S] **Penumbrae in shafts of light, lit by raster**: the air still asks one texel of a lamp's map.
- [S] **Light going round in dense murk, lit by raster**: about a tenth too dark.
- [L] **Probes filled without ray tracing** (`render.md` has the design): what a device without hardware ray tracing runs, which means
  opening one and building no structures there.
- [S] **Stills of large scenes clean sooner** (`scene.md`): Sponza has 6.9 steps of 255 left after the 2048 frames a capture takes at the
  most, and `valley` 1.5, after six to nine times as long as 256 took. Left: a tracer that is less noisy there, or a filter over what is left.
- [M · blocked: headers of Vulkan newer than 1.3.281 in `ash`] **What came after Vulkan 1.4**: present timing and one
  layout for every picture. `dependencies.md` says what else to weigh once either is needed, `render.md` what of 1.4 was
  passed over.
- [L] **The frame graph, further.** It sorts passes, drops those nothing needs, derives every barrier and lays what a frame makes
  over one another in one stretch of memory (`render.md`). Left, once anything asks for it: state per subresource, for a pass that
  makes mip chains; and passes on the second queue, which loads already have to themselves, so work inside a frame can
  overlap its drawing. Who used a byte last is kept for one queue alone (`Trail`), so the second queue has to begin there.
- [M] **The shader build, further.** Debug information in debug builds and optimisation in
  release, parameter blocks, half-precision fields mirrored, variants chosen by
  specialisation, and reloading a changed shader in the editor without a rebuild.
- [M] **FSR 4, further** (`upscaling.md`). Left: carrying AMD's libraries with an exported game, which their
  licence allows with its notice beside them; telling the upscaler where a reflection or glass moves apart from
  its surface, by a mask; and thin wires, which neither upscaler holds together at half of each side.
- [S · blocked: an NVIDIA card] **NVIDIA's DLSS and DLAA, tried** (`upscaling.md`, *What has not been tried*). They are
  built and tested up to the card. Left: running the slats and the walk on one, which tell whether the signs, the depth
  and the pre-exposure are right; its cost and its distance from the reference beside FSR's; whether validation is silent
  about it; and whether its version is told. A game exported with its library owes NVIDIA's marks, credits and notices,
  which exporting does not check.
- [M · blocked: an NVIDIA card] **NVIDIA's Ray Reconstruction**: DLSS's denoiser and upscaler in one, a second
  `Denoiser` behind the seam our `Filters` sit behind (`render.md`, *Behind a seam*), already first in the order on
  NVIDIA's cards and refused there as not taken in. Left: its library taken in and run through NGX as DLSS's is
  (`upscaling.md`); a pass handing it the guides its way (specular albedo from `specularShareOf`, normals
  and roughness, linear depth, the distance of mirrored paths on every pixel) and the noisy light composed; the
  upscaler set aside while it runs and its menus saying so; and a card to try it on.
- [M · blocked: an NVIDIA card] **NVIDIA's frame generation** (DLSS FG): a frame between each two on NVIDIA's cards, as
  FSR's is on the others, through NVIDIA's Streamline, whose frame generation runs on Vulkan, with Reflex beside it as it
  asks.
- [S] **XeSS, further** (`upscaling.md`). Left: running it on an Intel card, whose path through the driver's store and
  the configuration manager has not been; and the slats test moving, which XeSS passes at 0.152 against 0.16.
- [M · blocked: the Windows backend] **Intel's frame generation** (XeFG): the 3.0.2 SDK offers it for Direct3D 12 alone,
  through a swapchain of its own.
- [M] **FSR frame generation, further** (`upscaling.md`, *Frame generation*). It runs on 3.1.6. Left: 4.0.2, which
  is refused on RADV until AMD writes valid SPIR-V or Mesa takes storage images of 16-bit floats, then held
  to the RADV that does; a frame between where the refresh varies or pictures tear, where none is made yet; a hosted
  check that the generated picture and the frame's own are each shown a refresh, where only the pace's model holds it;
  and `Lags`, which counts a frame seen when its generated picture is.
- [S] **Grain as a look, further** (`color.md`). Left: looking at it in a window on a real display, in HDR and between generated frames; keeping
  it off what glows a little under white, as the shade of a lantern, where a traced picture has none; and off the pictures of single passes a
  person opens to look inside.
- [M · 0.1.0] **A meadow walked through as clean as it was** (`render.md`): its blades are blurred by the wide gather on the move, so its walked error is
  still above what it was before reuse, and gathering more sharply gives half as many specks again. The aisle of `intel-sponza` has more specks walked too, most of them lit threads beside dark folds.
- [S · 0.1.0] **The bakery's frame as cheap as before reuse**: 19.4 to 19.9 ms where it was 14.6 at 1280x720 on an RX 9070 XT, for a view that looks through a
  shop window now pays for the light on its panes. `render.md` has what was tried: sharing lamps or paths every other frame saves 0.5 ms and costs light in a dim room.
- [S] **A weave lit by one lamp far aside keeps its light** (`render.md`): it has 0.63 to 0.83 of it, by the estimate of how each thread faces the light
  (`answeredAgainstTheFlat`), without which it is whole.
- [M · blocked: AMD's ray regeneration on Vulkan] **AMD's ray regeneration** on AMD's cards, as a `Denoiser` behind
  the same seam (`render.md`, *Behind a seam*), already first in the order on AMD's cards and kept from them as
  shipped for Direct3D 12 alone: FSR SDK 2.4 carries Ray Regeneration 1.2.1 for it and Windows 11 alone, on an RX
  9000 or later. Once a Vulkan one exists: its library taken in, pinned and loaded as FSR's is (`upscaling.md`), and a
  pass handing it the guides its way, the sun as a distance to what shades it and the distance of the diffuse bounce
  among them.
- [M] **Particles, further** (`particles.md`). Left: smoke that shades the ground and itself; particles seen in mirrors, through glass and in water; flames that light what
  is around them without a lamp hung in them; and ribbons drawn behind what moves, as a blade, a tyre's smoke or a spark, by the trail an emitter keeps already.
- [M] **Particles that meet things, further** (`particles.md`, *Meeting what is around them*). Left: rings raised on water by what strikes it; sprites and tiles, which
  are not in the traced world, so all pass in a flat scene; things that sweep over what is slow or rests, which do not push it, and the speed of a moving surface, which a
  bounce does not take; drops of a splash that meet something themselves.
- [M] **Decals, further** (`decals.md`). Left: marks on skin that stretches, which go stiffly with one joint and slide; a mark across a
  crack, which stays on one piece as the thing breaks; and a dropped picture whose box has the proportions of the picture, and not a
  square's.
- [L] **Fabric shaded as fabric** (`materials.md`, `cloth.md`): cloth moves as cloth and is lit as paint, and `KHR_materials_sheen` is passed over as it is brought in. A sheen in the one
  material the eye, every ray and raster share, light let through a thin weave beside it, held to arithmetic in an even glow and to a reference, and a scene of `scenes/` of velvet, linen
  and a curtain before a lamp. It decides how a material carries what most have none of, which the entry below builds on.
- [L] **Light that goes about under a surface** (`render.md`): skin, wax, marble and milk are lit as paint, and only what is as thin as a leaf lets light through (`lets_through`). A share that
  enters and leaves elsewhere, farther for red than for blue, traced and by raster, told apart from what the denoiser smooths, held to a diffusion profile's own numbers, read from glTF, and a
  scene of `scenes/` with a face, a candle and a hand's breadth of marble lit from behind.
- [M] **Lamps of any colour** (`render.md`, `scene.md`): a `lamp` says its colour in kelvin alone, so a scene has no neon, no police blue and no stage light but by a lamp within a glTF model. A colour beside the
  kelvin, which keeps the lumens what they say, for spots too, in the inspector, for scripts and lanes of a cutscene. The renderer is handed red, green and blue already.
- [L] **A coat over paint, and metal with a grain** (`materials.md`): car paint, lacquer and varnish, whose clear layer mirrors sharply over what is rough, and brushed metal, hair-lined steel and satin, whose
  mirrored light is drawn out along the tangent. For the eye, every ray and raster alike, held to arithmetic and a reference, read from `KHR_materials_clearcoat` and `KHR_materials_anisotropy`, with a scene that shows
  both. Builds on how fabric has a material carry what most have none of.
- [M] **Lamps that throw a pattern, and lamps as they are measured** (`render.md`): a picture a lamp shines through, as a window's bars, leaves or a stage's stencil, and the IES profile a maker measures of a
  fixture, read as anything from outside is (`fuzzing.md`). Traced and by raster, and sampled so that neither adds noise.
- [L] **Lamps with a face** (`render.md`): a rectangle, a disc and a tube that shine as wide as they are, with their own highlights and soft shadows. A lamp is a ball or a cone today, and what glows stands in for them: grainy
  where it is small, and by raster one disc for the whole of it.
- [M] **Relief a surface is looked into** (`materials.md`): cobbles, brick and gravel are flat from aslant, since a material has a normal map and no heights. A picture of heights marched where a surface is seen, or cut
  into finer triangles by the cook: to be weighed by what rays, shadows and outlines see of each. Shares its cooked picture with *Relief of covers*.
- [L] **Hair and fur** (`render.md`): strands with a shading of their own, thin enough to need their share of a pixel, traced and by raster, coarser from afar, and moved as cloth is; cards of hair, as most models have, shaded
  so too.
- [M] **Eyes** (`render.md`): a clear, wet cornea that bends what is seen of the iris behind it, a white that light goes about in and the gleam at the lid. After *Light that goes about under a surface*.
- [M] **What a lens does to light, further** (`lens.md`, `color.md`): ghosts and streaks from what is bright, and colours that part toward the corners of the picture. Off unless a view asks.
- [M] **A game's own effect over the whole picture** (`materials.md`, `render.md`): a project's Slang works out surfaces alone. One function over the finished picture, with its depth and what is chosen by an entity, and values a script
  sets: a scanner, a drunken sway, ink. It runs before the interface, is told to the upscalers for what it is, and reaches nothing else, as code of a material does not.
- [L] **A material model for photorealism.** What is left once fabric, coats, grain, light under a surface, hair and eyes have entries of their own: thin films, as on soap and oil, and all of
  it measured against a reference as one model, each a Slang implementation of one interface; glTF's extensions say most of them (`asset.md`).
- [M] **Clouds, further** (`render.md`). Left: a second, thin layer high up; clouds lit from beneath once the sun is
  under the horizon, whose light is now never taken to stand lower than a steepness of 0.1; what a cloud takes of a
  lamp's light where the ray between them crosses the layer; and a scene of `scenes/` that has clouds.
- [M] **Smoke and mist, further** (`render.md`). Left: an uneven murk that drifts, since it is even and stands still;
  more than sixteen in a frame, chosen by what is seen and not only by what is near; and less grain in the dark parts
  of a smoky room while one walks, where history is heeded for few frames.
- [M] **The shadow of a mountain and of a cloud on the air before it**: shafts of light at dusk and dawn and through
  gaps in the clouds. The haze before the eye is lit as if nothing stood in the sun's way.
- [M] **Light of lamps that is lost live**: flames and what comes through the cracks of doors in `intel-sponza`, whose aisle is 20 % short of the
  reference; what comes back off the pool of a lamp or the spot of a tight beam; and a floor seen straight down through a very narrow view.
- [S] **The sky by night, further**: single stars in still water and in mirrors, which show their mean; seas on the
  moon's face, and the light of the earth on its dark side; and a fog that follows the curve of the ground, since a
  flat one covers the horizon seen from the edge of the air.
- [M] **Leaves lit by the sky alone** are still darker live than in the reference: `valley`'s meadow by 8 %, and noisier walked than still.
- [M] **Refraction, further.** Solids bend and absorb (`render.md`). Left: light gathered into
  bright patches by glass and water, which shadow rays pass straight through; a solid inside
  another, a drink in a glass, bent by what they share; textures of transmission and
  thickness; and the colours of a prism.
- [S] **Dry caves below the sea** (`terrain.md`, `water.md`): a sheet of water fills a cave that lies below its level, whether or not the sea can reach it, since nothing in the ground says so; whoever makes it has to be able to say it.
- [S] **Rings in rivers, further** (`water.md`): the field of rings drifts one way as a whole, so far ones go astray round a bend and over a mouth; and they lean a river's face but do not lift it.
- [S] **Two waters in a mouth, lit by raster** (`water.md`): the face of the lower one is still seen, and the light under both is dimmed twice.
- [M] **Alpha-tested geometry at scale.** Foliage makes every ray pay for a texture read;
  opacity micromaps where the driver has them (RADV does not offer them here yet).
- [M] **Solid shapes follow the shapes of a mesh** (`motion.md`): what is solid, how far a model reaches and what is strewn of it go
  by the weights it rests at. A form is shared by all that wear a file, and a pose is known by the frame and not by the step, so each such model
  would need a form of its own made anew as it changes, and weights worked out by the fixed clock.
- [M] **Mesh shaders for the visibility pass**, optional and probed.
- [S] **Pacing on displays no test has.** The hosted compositor neither varies its refresh nor tears, so
  both are worked out by numbers alone (`scene.md`). Look at a game on a display whose refresh varies and at
  one that fills the screen with *Allow tearing*, and at whether a card that slows its clock while frames are
  held to two refreshes comes back to one.

## World and scale

Laurus is for open worlds. These are what "a frame's cost follows what is seen" asks for.

- [L] **A top structure over what is near enough to matter**, with coarse stand-ins beyond it, for worlds of far more placings than Bistro's
  2 909, whose top structure is built in 0.2 ms. What is left out needs a stand-in: leaving out all that is under half a pixel would take the
  shade from under distant trees.
- [M] **Structures traced as fast in the order of clusters as in the mesh's own**: they were 2 to 4 % slower in a trial, for no reason found.
  Once it is known, the cook lays clusters out accordingly.
- [M] **Textures as they are wanted, further** (`streaming.md`). Left: the pictures of sprites, decals, particles and portraits, which
  are whole; large textures packed closer in memory, where two of 4096 texels a side leave a third of a block of 64 MB over; and a
  ray that asks by the coordinates each texture is laid by, where it asks by the first set.
- [M] **Thick growth that costs fewer rays** (`plants.md` says what was measured and does not help): a meadow's grass makes its light three
  times as dear. Left: fewer overlapping tufts near the eye without it standing in clumps, such as sowing more evenly.
- [L] **Ground that overhangs** (`terrain.md`): a terrain is a picture of heights, so it has one height at a place, and a cave is a model entered through a
  hole. Shaped with brushes as the rest is, in blocks of its own that join the heights without a seam.
- [M] **Relief of covers** (`terrain.md`): stones and ledges that stand out of a terrain. It needs a picture of heights for a cover,
  imported and cooked; marching it costs under 0.1 ms, but outlines and shadows need finer tiles near the eye.
- [S] **A brush over the border of two terrains shapes both** (`terrain.md`): today the neighbour follows by half until it is shaped too.
- [L] **Things laid along a curve** (`scene.md`): a fence, a wall, a pipe, a rail or a power line is placed piece by piece today, where points lead roads, rivers and dollies alone. A model repeated or bent along points, or a
  profile drawn out along them, that follows the ground when asked, is solid, streams and has levels as a model does, and is laid by hand in the editor.
- [M] **Ropes and cables that are seen** (`physics.md`): a `rope` holds two bodies and nothing draws it. One that hangs by its length between what holds it, swings in the wind, lies over what it meets and is drawn as thick as it
  says; and one that only hangs, as a power line does, for next to nothing.

## Level of detail

Detail is chosen every frame from what the view can resolve, never authored as a switch at a
distance. One system decides it for everything the frame pays for, by the error it shows and never by the
clock: nothing is made coarser to keep a frame on time (`render.md`).

- [M] **Foliage lighter within its hierarchy.** Leaves, blades and twigs are pieces of a few triangles, and no piece is dropped, so
  280 000 of Bistro's 1.7 million triangles are left at the top (`asset.md`). Dropping pieces and widening the rest, as
  `Mesh::lighter` does, takes corners of their own, which no level has today.
- [L] **Detail the rays agree with.** A cut of its own for the traced world, coarser and picked with hysteresis, for the memory of its
  structures and not for speed: on an RX 9070 XT coarser triangles made no ray cheaper, and a trial cost 2 to 4 % of a frame while the
  structures of Intel's Sponza went from 231 to 203 MB at two pixels of error and to 118 at eight. It pays once structures keep the triangle
  order of the mesh, or where memory is short. Such a cut is to be shared by mesh and level, parted clump by clump and triangle by triangle,
  and picked alike by all clumps of a mesh. How far the surface a pixel shows lies from the one its rays leave is bounded by the two errors
  and carried into the ray's offset, so no shadow or reflection betrays it.
- [M] **Detail that streams, further** (`streaming.md`). Left: pages laid out by place within a mesh, so a large one seen from
  a corner asks for that corner alone; streaming what glows and what bends; cooking a page again
  that is found damaged; and what finer textures cost once geometry is coarser, 128 MB more in
  Intel's Sponza.
- [L] **Stand-ins for the far field.** A cell of the world seen from far away is one object:
  its geometry merged and simplified, its materials baked down, built by the cook in a
  hierarchy so a whole region is a handful of draws and a handful of instances to trace.
  Vegetation beyond the reach of its geometry becomes impostors lit by the same paths. A
  stand-in is derived data with its sources named, so a change to a cell rebakes it. Hans
  baked proxies and impostors a scene at a time, by hand.
- [S] **Another eye lit by raster holds less** (`interface.md`): 90 to 200 MB whatever its size, for its cascades and its lamps' atlas are
  those of a whole screen. Cascades of 512 texels blurred away the shadows on a map seen from high up.
- [M] **The same idea for what is not a triangle.** A material sheds layers and samples a
  coarser texture level by the footprint of the path that reached it; distant lights are
  gathered into fewer emitters; a skeleton far away is posed less often and with fewer bones;
  foliage and particles thin by coverage, not by a hand-set distance. Each has an error it
  can state in pixels, so one threshold governs all of them.
- [M] **Simulation that follows attention.** Entities far from every view tick less often:
  scripts, animation graphs, physics asleep or on a coarser step, with the rule that nothing
  the player can observe changes its outcome because of it.
- [S] **Seeing the detail.** `--shows levels` colours clusters by level. Left: views that colour them by projected error
  and show where the traced cut and the rasterized one differ.

## Assets

- [S] **Free assets, further** (`fetch.md`). Left: ambientCG's models, which come as OBJ and USD alone; and several skies let go over the view at once, of which each is set in turn
  and undone by itself, and a ring that is shown for one while it is copied from outside.
- [S] **A sky opened without reading all of it** (`asset.md`, *Pictures of a whole sky*): it is named by a digest of its whole source, so up to 2 GB is read at every opening.
- [M] **OBJ brought in** (`asset.md`): with its MTL, which is also what ambientCG's models wait for (*Free assets, further*). In pure Rust, distrusted and fuzzed as glTF is.
- [L] **FBX brought in** (`asset.md`): what most bought and captured models and clips come as: meshes, skins, clips, morphs and materials as near as they can be said, its units and axes put right. Pure Rust if a reader holds
  up, or one of our own for what is used of it. USD is weighed after it.
- [M] **Stored formats, further.** Cooked files have one header and a chain of steps
  (`asset.md`). Left: the authored text formats beyond the first. Hans's header had no type and
  one global version, and a changed component vanished from every scene.
- [M] **Import, further** (`asset.md`). Left: transmission and the colour of diffuse transmission by texture, which want two more words in
  the material the GPU reads and a second diffuse colour in the G-buffer; and fonts. Pure-Rust readers throughout.
- [M] **Indices of 16 bits where a mesh allows** (`asset.md`): the passes read them as 32-bit words from the heap, so the shaders and
  the acceleration structures change together.
- [M] **Automatic optimization across a scene.** Meshes that are the same by content are
  stored once and placed as instances, however many files they came from; small static
  pieces that share a material are gathered by cell; a mesh larger than a cell is split so
  it streams; faces nothing can ever see are found and dropped. Each is derived data that
  names its sources, so an edit rebuilds only what it touched.
- [S] **Roughness widened where there is no picture of it** (`asset.md`): a material with a relief and only a number for its roughness still turns smooth from afar, and so does one whose own code reads its pictures.

## Scene and runtime

- [S] **What sketches cost a frame** (`making.md`): what as many lines as may be drawn cost, where only the calls were measured.
- [S] **Feet, further** (`motion.md`): a sole at the edge of a stair, where one ray may flicker between two heights and
  toes go into the riser; and figures no one sees, which ask for the ground as those in view do.
- [S] **Palms between skeletons of other poses**: how a bone is turned about its own length is not seen from where it
  points, and not corrected (`motion.md`).
- [S · blocked: glTF has no word for a moment of a clip] **Marks a model brings with it.**
- [S] **A walk that does more, further** (`physics.md`): something loose, as a raft, climbed onto out of the water; and a
  `fluid` in the lake of `valley`, which is walked through on its bed.
- [M] **Shelter from the wind, further** (`physics.md`): a leaf that a clip swings within a model without a solid shelters as it rests, since a clip is
  posed by the frame and shelter is asked by the step; and what is cut out by its picture, as leaves are, keeps no wind off, for want of how much of it is filled.
- [M] **Cloth met thread by thread** (`cloth.md`): cloth crosses cloth by its corners alone, thin bars within a `mesh` are met so
  too, and what is once tangled is not undone.
- [L] **Water that fills, drains and floods** (`water.md`, `physics.md`): each body of water has a set shape and level today, and only a pool of tiles in a flat scene is filled or emptied, by a script. Rooms, basins and
  locks that hold an amount of water and pass it on through what is open between them, a door, a pipe or a wall that breaks (`breaking.md`), each at its own level and with a stream where it runs through; what floats is lifted as it rises, who
  stands in it swims once it is deep enough, and it is drawn, heard and seen under as other water is. The amount is kept to the litre, the same at every frame rate, in a save and for who joined. Closes *Dry caves below the sea* as well,
  if a cave is such a room.
- [L] **Liquid that pours** (`water.md`, `particles.md`): what runs out of a bucket or a tap, over a ledge and down a slope, splashes and gathers in a vessel, for small amounts near the eye, over what fills and floods. To be weighed: particles
  joined into a face on the card, for looks alone, against a liquid the game feels, which has to be the same at every frame rate.
- [M] **Walkers go around what is loose or moves** (`navigation.md`): the mesh is laid from what stands still, so a crate that was pushed, a parked car or a lift is walked into. A body at rest is laid into it, one that moves is
  stepped around as a walker is, and a lift is a way between floors. The heaps of *Broken things that go on acting on the world* are the first of it.
- [M] **Ground that costs more to walk** (`navigation.md`): only links have a cost. Kinds of ground a game names, as a road, mud or a lawn, by a box, by what covers a terrain or by a tile, and what each costs whoever walks, so carts keep to
  the road and deer off it.
- [L] **Soft bodies** (`physics.md`): jelly, tyres, cushions and flesh that give and spring back, met by bodies and pushing them, the same at every frame rate and in a save, drawn as cloth is.
- [M] **Broken things that go on acting on the world** (`breaking.md`): pieces are solid, have weight and are thrown today, and that is where it ends. Left: a piece struck hard enough breaks again into smaller
  ones, down to a size that is said; a heavy piece that falls on something else that breaks, breaks it, and so on from one to the next, bounded a step as breaking is now; pieces float, splash and are
  carried by water, push cloth and characters, and stand in the way of walkers, who go around a heap; what a piece strikes and how hard is told to scripts, so a game gives it a sound, dust or a wound; and what held
  water, a flame or a lamp lets it go when it breaks. What of this already follows from a piece being a body is held to by a test and not built twice. The same at every frame rate, in a save and for who joined, as breaking is.

## Animation

- [M] **Clips made in the editor, further** (`motion.md`, *Clips made of others*). Left:
  - Shapes of a face keyed as joints are, with a row and a slider each: a number a morph beside the `joints` of the file, laid into the clip's weights.
  - Made clips listed in the Files pane, and a clip named anew followed by the scenes, graphs and scripts that name it.
  - A model that another's clip is taken from is moved without a word, and the clip then says why it plays no more. Two models of one stem in one folder share their clips.
  - A pose keyed in the seconds over which the ends are joined is blended with the rest, so it is not wholly the one shown.
- [S] **Every field of the inspector named for a screen reader** (`editor-aloud.md`): the text of a file, as a model's, has no name.
- [M] **Joints that swing after** (`motion.md`): tails, ponytails, antennae, straps and what hangs from a belt lag and swing over the clip, by how stiff and how heavy they are said to be, are kept out of the limbs, and feel the wind; the same at every
  frame rate, and for a fraction of what a cloth costs.
- [L] **A graph of how a body moves, seen whole.** States and the ways between them are drawn in the Motion pane (`editor.md`, *Graphs of
  motion*), while layers, gazes, reaches, feet and grips (`motion.md`) are parts on children that no picture shows together. Left: one clean graph
  a pose flows through from left to right, as from the body's states to the layers over them, to where the feet stand, to what is shown.
  - Nodes for states (opened into the graph of them there is), a clip, a space, a repertoire, a layer with its joints and its weight, a gaze,
    a reach, feet and a ragdoll, each with what matters written on it and all of it beside it once chosen. While it plays, the wires and
    nodes a pose comes through are lit by how much of it they give.
  - In a tab of its own: on the left the values, with a *Fire* for a trigger, and every clip there is, with how long it lasts and how fast it
    goes, searched, played by a click and dragged in as a node; on the right the model moving by the graph over a plain floor, its
    joints shown on asking; a bar of time below to pause and drag; Space to add a node, a small map, and undo.
  - A graph is a **file of its own** that many figures take, each with its own model and values, one based on another and saying only what
    differs, and beginnings to choose from, as a walker of two feet or of four. It is text and is migrated; graphs written as children in a scene
    keep working and can be made into a file.
  - What is drawn stays what is played: the graph says the order poses are worked out in, which is fixed today, with the same budget of time a figure.
  - The canvas of the nodes of a material (`panels/canvas/wired.rs`) has sockets, typed wires, groups and a map already, and is to serve this too.
- [M] **Motion matching, further** (`motion.md`): moments over uneven ground and stairs, and a repertoire tried on captured
  clips, where only made ones were.

## Cutscenes and video

- [M] **A film made out of a game** (`cutscenes.md`, `video.md`): `capture` writes one picture. A cutscene, or a run that was recorded, drawn at a fixed rate with every frame as clean as a still, into pictures or a film with its sound, for trailers and for
  cutscenes played as films; from the command line and the Timeline.
- [S] **Lips judged on real voices** (`lips.md`): what a mouth does was made and tried on voices put together in code. Listened to and looked at beside
  recordings of several people, languages and rooms, and what it goes by mended where it misses.
- [M] **Lips, further** (`lips.md`): m told from n; the front round vowels of French, German and Turkish, told as wide or as round now; and an ah in a dull recording, told as oh.
- [S] **Lips to the sound of a film** (`lips.md`, `video.md`): a face that speaks by the sound a film carries, where only a `sound` moves one now.
- [M] **AV1 on cards that show what they refer to** (`video.md`): a device whose decoder writes the picture shown over the one
  later pictures refer to is left to rav1d.
- [S] **Films with no colour on the card** (`video.md`): monochrome AV1 goes to rav1d.
- [S · blocked: RADV tells no status of a decode] **Damage told by the card** (`video.md`): damage inside a tile ends a film
  decoded by rav1d, and on the card the film plays on wrong until its next key picture. The status of a decode asked for where
  the queue offers it would hand such a film to rav1d.
- [S] **Subtitles, further** (`video.md`): a project's own leaning and heavy faces, or the weights of a variable font, for
  emphasised words, which are slanted and thickened out of one font now.

## Interface

- [M] **Screens within the world** (`interface.md`, *What another eye sees*): what another eye sees, or a panel with its buttons, is shown only over the picture. On a sheet or a slot of a model instead: a monitor of a camera, a terminal one presses, a
  sign whose words are in every language, lit and mirrored as anything that glows is, pressed by looking at it, and closed where nobody sees it.
- [S] **Keys whose letters no font here can draw** (`interface.md`, *Words that name a key*): they keep their name on a board of the United States unless the project names a font for their script.
- [S] **Another eye in a world one joined** (`net.md`): far from who plays it sees only what the host tells of around them.
- [S · 0.1.0] **Languages, further** (`interface.md`, *Words in every language*): the engine's menus in further languages, a
  table each once somebody can vouch for it. For who makes a game: a made-up language that is longer and accented, which shows words that were never put in a table or do not fit; a list of the keys a language lacks; and tables taken out for
  translators and brought in again.
- [S] **A colour by its meaning on things of the world** (`accessibility.md`): a sprite or a decal takes one only from a script.
- [M] **More of what menus are made of** (`interface.md`): a list that drops down, one choice of several, tabs, a word shown over what is pointed at, things dragged from one place and dropped in another, and a field of several lines, each by pointer, keys and
  pad, told to a screen reader and in every direction of writing. And a pointer of a game's own picture (`platform.md`).

## Editor

- [M] **What uses this, and what is broken** (`editor.md`, *The Files pane*): a rename is followed, but nobody is told who names a file before it goes, nor of a project as a whole what is named and missing, what nothing names and what is larger than it need be.
  A list in the editor, a word before deleting, and `laurus check` for a machine to run.
- [M] **A game's own tests** (`scene.md`, `script.md`): `Scenario` is in Rust and for the engine. `laurus test` plays a project's scenes and tapes without a window and says which of its scripts' claims did not hold, by file and line.
- [L] **A run played again and gone through** (`scene.md`, `script.md`): tapes serve the engine's tests alone. Whoever makes a game records a run, has the last of one kept beside a crash, and goes back and forth through it in the editor, looking about freely, at
  every part as it was and at what scripts did then. Nothing leaves the machine.
- [M] **Rooms drawn in the view** (`editor.md`): boxes, ramps, stairs and doorways drawn and stretched in the view, solid at once and tiled by their size in the world, to try a level before it has models; `laurus block` makes one box a file. Kept as text, and made a model of once it is
  settled.
- [L] **Tools of a project's own in the editor** (`editor.md`, `mcp.md`): commands and small panels written in a project's scripts, each an entry of the palette and one deed that undo takes back, with the reach an agent's tools have.
- [S] **Editing a game that plays, further** (`editor.md`): brushes over terrain and tiles, setting down and following surfaces, framing, and files dropped into the view
  wait until nothing plays, since they go by the scene as written.
- [S] **Things set down, further** (`editor.md`). Left: in a flat scene, where G and *Along surfaces* do nothing; and a thing dragged over a slope or up a wall turned to it, which keeps its turn now.
- [S] **Materials of a project's own, further** (`materials.md`). Left: what a material let go from outside the project names, which stays behind and is only said to be missing; the balls of
  the Files pane, drawn anew each time the editor is opened and kept nowhere; and the slots of a model, which an agent is not told.
- [M] **Materials made of nodes, further** (`materials.md`, *A surface made of nodes*). Left: a graph kept in a file and used as a node by several materials, where a group is copied today;
  a property set by a lane of a cutscene or a script on one that wears it, which takes a material made after it now; the ball lit as the scene is and not by the lamps of a studio;
  and a property called anew followed into the `[values]` of the materials made after it.
- [M] **Materials of code that are glass** (`materials.md`): light sent through and bent by what code works out. Beside `code` it is refused with a word.
- [S] **Materials of code, cut, further** (`materials.md`): no scene under `scenes/` shows a fence or leaves cut by code, so none was looked at, traced or by raster, and neither what a view that wears one costs
  a frame nor how long its programs take to link is known; roofs over weather and particles that strike one have no test; code begun from a cut material does not carry its alpha over, as
  nodes do; and a property called `alpha` makes its code be asked for holes it has not.
- [M] **What code makes glow, aimed at** (`materials.md`): it is found by light that happens on it alone, so a small bright one is grainy where a plain one is not.
- [M] **Corners moved by code** (`materials.md`): a surface pushed out or swayed where it is drawn and where a ray meets it, alike.
- [M] **Materials of code on more than models** (`materials.md`): the covers of a terrain, decals and particles are plain ones only.
- [S] **Slang in the editor, further** (`materials.md`, `editor.md`): a text moved in the Files pane is not named where it went by those that import it; arguments are not hinted, and no name
  is gone to where it is defined.
- [S] **The debugger for scripts, further** (`script.md`, *Standing still at a mark*). Left: a variable changed while the game stands, which rhai allows in the innermost
  call alone; every mark of every file in one list; a script a scene names with a leading `./`, whose marks are not found; and a game that runs
  outside of the editor, on its own, over the network or for an agent.
- [L] **A canvas for effects** (`effects.md`): an effect of nodes is a file written by hand. Left: a tab of its own with the effect playing beside it, curves and colours over a life edited there, rows in the
  inspector for what an effect offers, one made from `particles`, its kind and renaming in the Files pane, a change on disk taken up a node at a time, and an agent that describes and makes one (`mcp.md`).
- [S] **Effects tried further** (`effects.md`): a colour of a `value` over the network, in a save and on a lane of a cutscene, and an effect played under each maker's upscaler; no test has them.
- [S] **Other eyes in the profiler** (`profiling.md`): their passes are not in the card's lane.
- [S] **Lockable files a plain `git` checks out while a project is open** (`git.md`): they stay writable until the next deed of ours or the
  next opening.
- [S] **Players' saves after an id changed, further** (`scene.md`): what a plugin holds keeps the ids it was given, entities that get another
  id as a prefab is unpacked or cut into regions are not said to have been called otherwise, and loading a save of 1600 regions takes half a
  second more though nothing was renamed.
- [S] **Several views, further** (`editor.md`): a plane that cuts away what stands before a view seen straight on, where the front of a
  closed room shows its outer wall; lines between views dragged; true outlines and hidden marks in views not worked in, and navigation
  drawn there; and one that stays on a cutscene's camera while another is worked in.
- [S] **The redesigned editor used by hand** (`editor.md`): its workspaces, palette, foldable groups and motion have been seen in
  pictures and driven by tests, and no one has worked in it.

## Input

- [M] **Aiming by moving the pad, and the light on it** (`platform.md`, `accessibility.md`): the gyroscope of a PlayStation, Nintendo or Steam pad as a way to look that is bound as any other, with its drift taken off and held back unless wanted; and the
  colour of a pad's light by a script and by player.
- [S] **Rumble felt on real pads** (`platform.md`): an Xbox, a PlayStation and a Steam pad, for how strong each motor is.
  Only the kernel's virtual pads have been shaken.
- [M] **Several at one screen, seen and met as one is** (`platform.md`, *Players*): regions follow the first player alone, minds take only
  the first for the player, and all share one picture.
- [S] **Seats, pens, input methods and the frame tried for real** (`platform.md`): a GNOME session, a tablet, two seats and an input method
  that takes letters back, which the tests have only from a compositor of their own.
- [S] **Rings, strips and dials of a tablet** (`platform.md`), which are not heard.

## Sound

- [S] **A sound that is one of several** (`sound.md`): a `sound` has one file, so a step or a shot is the same each time. Several files, none twice running, with a spread of pitch and of loudness, alike on a tape and for who joined.
- [M] **What the ears are in** (`sound.md`, `water.md`): under water all sounds as in the air, and a group has a volume and nothing more. Sound dulled for ears under water and between water and air, and a treatment a script eases onto a group: a telephone, a
  radio, ears that ring.
- [M] **Voices in the language that is spoken** (`interface.md`, *Words in every language*, `lips.md`): words and subtitles follow the language and sounds do not. The file of a language found beside a voice as its subtitles are, chosen apart from the language of
  the words, with lips that follow, and an export that says which languages lack a voice.
- [S] **Layered music, listened to** (`music.md`): it is held to numbers and nobody has heard it. Cross-fades, the stinger and the sample on speakers and on headphones.
- [S] **Two ears, listened to** (`sound.md`): what headphones get is held to a sphere's numbers and has been heard by no one. To be tried with
  headphones in a socket and over Bluetooth, for whether they are known for what they are and how well ahead, behind and above are told apart.
- [S] **Echoes and doors, listened to** (`sound.md`): held to numbers and heard by no one. A door opening slowly on a steady sound, a
  clap beside a lone wall, walking along a wall, headphones, a scene of many models without a `solid`, a gate opened by its clip, a
  film on a sheet heard from the next room, and the output changed while a panel of volumes is open.
- [S] **A gate of skinned leaves** (`sound.md`): it is taken for a figure and stops nothing without a `solid`.
- [S] **Sounds that make way for others** (`sound.md`, `music.md`): music that sinks while someone speaks and comes back after. One group told to make way for another, how far, and how fast it goes and comes back; none does so unless a
  game says it.
- [S] **A bad network on purpose** (`net.md`): delay, jitter and loss by a flag and in the editor, so whoever makes a game sees how it plays far from its host. The tests have such a network of their own (`Middle`).
- [L] **Voices of those who play together** (`net.md`, `sound.md`): a microphone heard through PipeWire, only when a person has allowed it and shown while it is; packed in pure Rust, sent through the link there is, heard from where who
  speaks stands or by all, and each silenced by whoever hears them.

## Platform

- [M] **Colour on compositors that take less.** Colour is managed only where a compositor
  takes explicit primaries and luminances, as KWin does. One that takes named primaries
  alone, or no luminances, could still be told of sRGB, Display P3 and BT.2020 pixels by
  name and of PQ by its own defaults; none is on the development machine to test against.
- [L] **More than one window.** A second window is a connection of its own, which already works. As one process with several, the seam's
  events must say which window they are of, the backend's state must part into the connection with its seats and each window's own, the
  renderer must part into the card with its pipelines and each window's swapchain and history, and the editor needs a face for each.
- [L · blocked: a Windows machine] **Windows.** A window and events backend, a sound backend,
  the swapchain's colour space described the Windows way, the upscaler DLLs loaded directly,
  and the workspace cross-checked from Linux before each push.
- [L · blocked: Windows shipped, and a Mac] **macOS**, considered after Linux and Windows: a window, events, sound and a screen reader behind the seams there are, and Vulkan over Metal by a layer. To be weighed first: what such a layer has of
  what `render.md` asks of a device, ray tracing above all, against *Probes filled without ray tracing*.
- [L · blocked: Windows shipped, and devices] **Android and iOS**, considered last: touch as a way to play and to press what a menu holds, a game that is put aside and taken up again at any moment, memory and heat of a telephone, and packages each store
  takes. The editor stays on a desk. Lit by raster, so it waits for *Probes filled without ray tracing*; iOS shares its layer with macOS.
- [M · blocked: the Windows backend] **DirectStorage on Windows.** What is loaded is read through it there, batched past the
  file cache and into memory the graphics card copies from, behind the seam `laurus-asset` reads files through, so nothing above
  knows. To decide: what becomes of the digests and the LZ4 blocks of a pack (`asset.md`), which are checked and undone on the
  processor today, and whether it may write straight into memory shared with Vulkan, since it knows Direct3D 12 alone.
- [S · blocked: the Windows backend and XeLL for Vulkan] **Intel's XeLL.** The XeSS SDK (3.0.2) ships its low latency for
  Direct3D 12 alone, so laurus, drawing through Vulkan, cannot call it anywhere yet (`render.md`, *Latency*). Once Intel
  ships a Vulkan path it is one more of the vendor's marks beside Anti-Lag 2 and Reflex, its library taken in and pinned
  as FSR's and XeSS's are (`upscaling.md`).

- [L] **Mods of a finished game** (`scene.md`, *Exporting*): the packs of `added/` are laid over a game today by whoever puts them there. Left: a manifest that says what a mod is, by whom, for which release
  of the game and what it needs or cannot be with; a list in the menu to turn them on and off and order them, saying where two change the same file; parts of a scene and tables changed without
  replacing the whole file, so that two mods of one scene both hold; saves that say which mods they were made with and load without one; players of one game told whose mods differ; and an editor that opens a game's
  own files as something to build on where the game allows it. A game says whether it takes any. Scripts of a mod are held to what every script may take.
- [M] **Platform services**: achievements, friends, saves kept online and what a storefront asks of a game it sells,
  through the storefront's own library behind a seam that names none, off unless a game asks and sending nothing about
  the person otherwise.

## Sample games and scenes

- [M] **The sample scenes opened from the editor** (`editor.md`, *The hub*): the hub offers templates and what was opened before, and the scenes of `scenes/` are opened by a path alone. A row of samples on
  the hub, there by default, each with its picture and a word on what it shows, opened and played inside the editor like any scene. One is worked on as a copy, so the sample stays as it
  came; what a sample needs comes with the editor wherever it is installed, and one whose models are not there says so rather than opening empty.
- [M] **A street at night in the rain** (`weather.md`, `materials.md`): a sample scene of a street with street lights, lit shop windows, signs that glow, and wet paving and puddles that mirror them, with rain
  that is seen in the light of the lamps, runs off roofs and is heard. Its views are looked at traced and by raster, and what a frame of it costs is measured. Among the samples the editor offers.
- [M] **The parkour game at full rate** (`scenes/parkour`): about 30 ms of the device a frame at 2560x1440 native on an RX 9070 XT,
  measured beside other work, a third of it bounced light and a fifth fog.
- [S] **The parkour game played by hand**: its feel, sounds and music judged by a person, with keys and with a pad. It has been
  finished by tapes alone.
- [M] **A sample of what no sample shows** (`scene.md`): a figure followed by an eye behind it, among a cone of light, fog in one place, a gaze, a grip, a film on a sheet, and things on a rope, a spring, a rail and a weld. Each has
  code, and most have tests, but no scene file of `scenes/` says one.

## 2D

- [M] **An eye that follows in a flat scene** (`2d.md`): a view hung from who plays follows stiffly. Room to move before it follows, a lag, a look ahead, the edges of a level it stays within, and several players kept in one picture.
- [L] **Figures of cut-out pieces** (`2d.md`): an arm, a leg and a head as sprites that turn about their joints, posed and played by clips, blended as a model's are and bent where a picture spans two joints. Today a
  sprite's picture changes by flipbook alone, and pieces are moved one by one by a script.
- [M] **Tiles that are no squares** (`2d.md`): isometric ones, drawn in the order they stand behind one another, and hexagons, each with brushes, neighbours, solids and ways over them as squares have.
- [S] **Models, lamps and smoke in a layer that comes again are there only once** (`2d.md`): only what is flat comes round again. A second view of a split screen
  sees layers as the first does, and a solid in a layer is felt where it is written.
- [S] **A shape of many pieces made by a script makes one late frame** (`breaking.md`): cutting one into 128 takes 16 ms, where the shape is brought in.
