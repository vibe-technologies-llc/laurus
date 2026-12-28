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
- [M · deferred: headers of Vulkan newer than 1.3.281 in `ash`] **What came after Vulkan 1.4**: present timing and one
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
- [S · deferred: an NVIDIA card] **NVIDIA's DLSS and DLAA, tried** (`upscaling.md`, *What has not been tried*). They are
  built and tested up to the card. Left: running the slats and the walk on one, which tell whether the signs, the depth
  and the pre-exposure are right; its cost and its distance from the reference beside FSR's; whether validation is silent
  about it; and whether its version is told. A game exported with its library owes NVIDIA's marks, credits and notices,
  which exporting does not check.
- [M · deferred: an NVIDIA card] **NVIDIA's Ray Reconstruction**: DLSS's denoiser and upscaler in one, a second
  `Denoiser` behind the seam our `Filters` sit behind (`render.md`, *Behind a seam*), already first in the order on
  NVIDIA's cards and refused there as not taken in. Left: its library taken in and run through NGX as DLSS's is
  (`upscaling.md`); a pass handing it the guides its way (specular albedo from `specularShareOf`, normals
  and roughness, linear depth, the distance of mirrored paths on every pixel) and the noisy light composed; the
  upscaler set aside while it runs and its menus saying so; and a card to try it on.
- [M · deferred: an NVIDIA card] **NVIDIA's frame generation** (DLSS FG): a frame between each two on NVIDIA's cards, as
  FSR's is on the others, through NVIDIA's Streamline, whose frame generation runs on Vulkan, with Reflex beside it as it
  asks.
- [S] **XeSS, further** (`upscaling.md`). Left: running it on an Intel card, whose path through the driver's store and
  the configuration manager has not been; and the slats test moving, which XeSS passes at 0.152 against 0.16.
- [M · deferred: the Windows backend] **Intel's frame generation** (XeFG): the 3.0.2 SDK offers it for Direct3D 12 alone,
  through a swapchain of its own.
- [M] **FSR frame generation, further** (`upscaling.md`, *Frame generation*). It runs on 3.1.6. Left: 4.0.2, which
  is refused on RADV until AMD writes valid SPIR-V or Mesa takes storage images of 16-bit floats, then held
  to the RADV that does; a frame between where the refresh varies or pictures tear, where none is made yet; a hosted
  check that the generated picture and the frame's own are each shown a refresh, where only the pace's model holds it;
  and `Lags`, which counts a frame seen when its generated picture is.
- [S] **Grain as a look, further** (`color.md`). Left: looking at it in a window on a real display, in HDR and between generated frames; keeping
  it off what glows a little under white, as the shade of a lantern, where a traced picture has none; and off the pictures of single passes a
  person opens to look inside.
- [M] **A meadow walked through as clean as it was** (`render.md`): its blades are blurred by the wide gather on the move, so its walked error is
  still above what it was before reuse, and gathering more sharply gives half as many specks again. The aisle of `intel-sponza` has more specks walked too, most of them lit threads beside dark folds.
- [S] **The bakery's frame as cheap as before reuse**: 19.4 to 19.9 ms where it was 14.6 at 1280x720 on an RX 9070 XT, for a view that looks through a
  shop window now pays for the light on its panes. `render.md` has what was tried: sharing lamps or paths every other frame saves 0.5 ms and costs light in a dim room.
- [S] **A weave lit by one lamp far aside keeps its light** (`render.md`): it has 0.63 to 0.83 of it, by the estimate of how each thread faces the light
  (`answeredAgainstTheFlat`), without which it is whole.
- [M · deferred: AMD's ray regeneration on Vulkan] **AMD's ray regeneration** on AMD's cards, as a `Denoiser` behind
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
- [M] **Light that seeps, further** (`render.md`, *Light that seeps*). Left: layers within a thing that differ, as bone under a hand and the coats of a skin; a material of code asked for its normal and its numbers where light leaves and not only where it
  enters; by raster what is off the screen and light that comes through another way than straight; the texture of glTF's scattering colour and the colour of its diffuse transmission; and `seeped` handed to the makers' upscalers as their guide for skin.
- [M] **Coats and grains, further** (`render.md`, *Coats and grains*). Left: a coat with a colour of its own, as tinted varnish and candy paint have, which takes more of the light the longer its way through; a coat on glass; a coat's relief that
  makes it rougher from afar, as a surface's own does; the 5 % of the light a smooth coat over dull metal loses as it is played; and by raster the screen and the probes asked along a grain and not only across it.
- [S] **A sheen on what transmits** (`render.md`, *Cloth and its sheen*): dusty glass and gauze show none, and the light of fibres that comes through a cloth is told by `lets_through` alone.
- [L] **Lamps with a face** (`render.md`): a rectangle, a disc and a tube that shine as wide as they are, with their own highlights and soft shadows. A lamp is a ball or a cone today, and what glows stands in for them: grainy
  where it is small, and by raster one disc for the whole of it.
- [S] **A pattern blurred by the size of its lamp** (`render.md`): what a lamp throws is sharp however large the lamp is, where a wide one would soften it with the distance as it does a shadow; it needs the picture blurred by that width before it is read.
- [M] **Relief a surface is looked into** (`materials.md`): cobbles, brick and gravel are flat from aslant, since a material has a normal map and no heights. A picture of heights marched where a surface is seen, or cut
  into finer triangles by the cook: to be weighed by what rays, shadows and outlines see of each. Shares its cooked picture with *Relief of covers*.
- [L] **Hair and fur** (`render.md`): strands with a shading of their own, thin enough to need their share of a pixel, traced and by raster, coarser from afar, and moved as cloth is; cards of hair, as most models have, shaded
  so too.
- [M] **Eyes** (`render.md`): a clear, wet cornea that bends what is seen of the iris behind it, a white that light goes about in and the gleam at the lid.
- [M] **What a lens does to light, further** (`lens.md`, `color.md`): ghosts and streaks from what is bright, and colours that part toward the corners of the picture. Off unless a view asks.
- [M] **A game's own effect over the whole picture** (`materials.md`, `render.md`): a project's Slang works out surfaces alone. One function over the finished picture, with its depth and what is chosen by an entity, and values a script
  sets: a scanner, a drunken sway, ink. It runs before the interface, is told to the upscalers for what it is, and reaches nothing else, as code of a material does not.
- [L] **A material model for photorealism.** What is left once coats, grain, light under a surface, hair and eyes have entries of their own: thin films, as on soap and oil, and all of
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
- [M] **Particles that bend what is behind them** (`particles.md`): nothing shows hot air over a fire, a wave of pressure or a ripple. Left: how far a particle bends the picture behind it, by its shape or a picture of normals, only what lies
  farther than it, and what the upscalers are told where it does.
- [M] **Particles born on a model, or that fly to one** (`particles.md`, `effects.md`): `from` is a point, a ball or a box. Left: the surface, the edges or the corners of a model, in its colours, and a place of their own on one to end at, for
  things that come apart and together; points strewn evenly by area once, and the rest by age as now.
- [L] **Particles that are models** (`particles.md`): leaves, shells and coins that tumble, are lit as things and cast shadows; nearer to what is strewn, moved as particles are, than to sprites.
- [M] **What each eye sees and does not** (`render.md`, *Other eyes*, `scene.md`): every view shows everything, so one's own head cannot be left out of one's own eyes and kept in the mirror and the shadow, nor a mark on a map be seen by the map alone.
  `hidden` hides from all; this chooses by eye, for raster and for rays.
- [M] **Materials that know the ground they stand in** (`materials.md`, `terrain.md`): a stone or the foot of a wall ends in a hard line. Left: the colour, the roughness and the way up of the terrain there, asked by code and by a node, the same for the eye and
  for every ray, so that a model melts into it.
- [S] **Views that find what was authored wrong** (`render.md`): `--shows` tells a colour and not that it is darker or brighter than anything real, that something is half a metal, or how many texels a metre a surface has. The first two could be said by
  `laurus check` from the pictures alone.
- [M] **Things that fade** (`materials.md`, `2d.md`): no model, sprite, flat shape or tilemap can be shown in part, so a wall between the eye and the player, a ghost or a body that goes can only vanish, and a sprite is cut hard at half its alpha (`CUT_BELOW`), so soft shadows and glows in 2D are not to be had. Left: a share shown of each, by chance as `alpha` is, seen alike by rays; and the soft edges of sprites, to be weighed against what particles are drawn by.
- [M] **A 3D scene seen without perspective, and hands before the eye** (`2d.md`, `render.md`): only a flat scene is seen from far back, and only straight on. Left: the same far eye turned as a view is, for games seen from a slant; and what is held in the hand drawn with a field of its own and never through a wall, beside *What each eye sees and does not*.
- [S] **Lamps that light less of the air, or throw no shadow** (`render.md`): a beam that shows in fog lights the wall as strongly, and a lamp set to fill a room throws shadows. To decide: whether a lamp may be untrue at all.
- [S] **One sky going over into another** (`color.md`, `render.md`): a sky has one `picture`, so a change from dusk to night by pictures jumps. Left: a second and how far it has come, or the reckoned sky for it.
- [M] **An eye half under water** (`water.md`, *An eye under it*): the whole picture is above or below by the place of the eye, and jumps as a wave passes. Left: a line across the picture where the sheet cuts it.
- [M] **More than five covers on one terrain** (`terrain.md`): `MOST_COVERS` counts roads and beds too. Left: five a tile and more in all, and four tables of colours (`MOST_TABLES`) looked at beside it.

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
- [S] **A cover or hole brushed over the border of two terrains** (`terrain.md`): heights are shaped on both sides, and paint and holes stop at the border.
- [S] **Models bent along a curve, looked at** (`along.md`): its balustrade is seen in a picture. Left: the menu and icon that lay one. Parts that lie on the ground are still made as they are first played, not cooked.
- [M] **A rope that holds by what it lies over** (`ropes.md`): a `rope` joint knows its two ends alone, so a body on one led over a beam or a crate hangs as if nothing were there. The way the solved rope
  goes round what it meets, told to the joint as places it bends at, with what is left of its length beyond the last. It decides where bodies go, so it belongs to the step and to what is told and saved.
- [M] **Ropes that are climbed, further** (`ropes.md`, `navigation.md`): one held at both ends is not climbed; one walker at a time holds a rope; walkers are led up no rope in a flat scene nor across between ledges as high as one another; the still view of the editor shows no ways up ropes, which are known only as a scene plays; and who joins while another rests on a rope sees them hold nothing until they move.
- [S] **Ropes that are climbed, looked at** (`ropes.md`): walkers led up a rope, their leap from it and its colour among the ways; the corner at the hands, and the rope that flies up nearly level after the leap in *The gap* of `scenes/climbs.toml`, judged in motion; and a swing on a rope played back from a tape.
- [S] **Ropes that are cut, looked at** (`ropes.md`, *Parted*): made with no display at hand. Left: the open ends and the second half's pictures seen, C pressed in `scenes/cables.toml`, and what a whole cable costs now that every step asks where it is cut.
- [S] **Ropes that meet one another, looked at** (`ropes.md`, *Ropes that meet one another*): the rope let fall in `scenes/cables.toml` watched, which two pictures of it did not find in the grass, with coils, crossed ropes and a cloth over a line, and what they cost measured again on a quiet machine.
- [M] **Ropes that meet one another, further** (`ropes.md`, `cloth.md`): knots that hold as they are drawn tight, which strands this long cannot make; the taut part above the hands of who climbs giving way to others; thread against thread for cloth, which the same sums serve; and what hung still in a save looked at again where a newer game has since moved what it lay on.
- [S] **Thin bars of a mesh and ridges of ground met between a rope's corners** (`ropes.md`): strands meet solids that bulge everywhere, and a `mesh` or a terrain by corners 15 cm apart alone.
- [S] **A solved rope shown lying over things in the editor's still** (`ropes.md`): it hangs as a catenary through what it lies over until the scene is played. Draped there once and again as its ends or what is under it move.
- [M] **Covers that meet by the shape of their stones** (`terrain.md`): two covers fade into one another. Left: a height for each texel, by which the higher one wins at a border, so sand lies between stones; the same picture as *Relief of covers* asks for.
- [M] **Ground that carries the meadow on** (`plants.md`, `terrain.md`): past the last plant the bare cover shows. Left: the mean colour, roughness and share covered of what is strewn, measured from the plants themselves, taken on by the ground as they thin.
- [S] **Snow and wet by place, further** (`weather.md`, *Patches*): a patch is a box and never a picture; a drift in a scene without snow of its own takes no tracks, since they are laid only while the scene's `lies` is above nothing; 32 that change the picture cost over half a millisecond, as every point walks them all; and what a scene costs whose only weather is a patch was not measured.
- [M] **Tracks in soft ground** (`weather.md`, *Snow*): `Tracks` are laid only where snow lies. Left: how soft a cover is, ruts and prints darkened and shaped in mud and sand, and wet standing in them first.
- [S] **Ground that grips as its cover, tried for real** (`physics.md`, *Ground that grips*): held to numbers with no display or sound at hand. Left: a sample with ice, mud and rock to drive over, seen and heard; the rows of a `ground` in the inspector; a drive over covers foretold for who joined, which no test holds; and cloths and soft bodies, which still meet the terrain's own friction.
- [S] **Sockets that are drawn back, springs with ends and hidden weights, looked at** (`physics.md`): held to numbers with no display at hand. Left: a sample that shows each in motion, the rows *Rest* and *Balance* in the inspector seen, and a socket's rest drawn among the lines of joints as its limits are.
- [L] **Who drops out comes back, and a host that leaves** (`net.md`): ten seconds without a line end the game for who joined, and all go home when the host does. Left: joining again by itself into one's own place; and, to be weighed, the game handed to another.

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

- [S] **Free assets, further** (`fetch.md`). Left: ambientCG's models, whose OBJ is read now and which nothing takes out of their archive or offers; and several skies let go over the view at once, of which each is set in turn
  and undone by itself, and a ring that is shown for one while it is copied from outside.
- [M] **FBX, further** (`asset.md`, *Formats that are not glTF*), each told now as left out: light under the surface, thin films, displacement, layers of texture past the first, and textures of ShaderFX, Stingray and OSL; skins by dual
  quaternions, more than one set of colours, NURBS and shapes kept frame by frame; constraints, and clips that move anything but nodes and morphs; lamps and cameras. And one modelled far from its origin is not brought back to it, as an OBJ is.
- [L] **USD weighed** (`asset.md`): what scenes of films and of Omniverse come as, now that FBX and OBJ are read. Pure Rust or not at all.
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
- [S] **Files changed as they are brought in, further** (`asset.md`, `sound.md`): made with no sound or display at hand. Left: trimmed, mono and looped sounds listened to and held pictures seen, with the page of the editor; a smaller lossless form than 32-bit floats, which take 384 kB a second in the library and in an export; and a rule that goes along with a file moved or renamed.

## Scene and runtime

- [S] **What sketches cost a frame** (`making.md`): what as many lines as may be drawn cost, where only the calls were measured.
- [S] **Feet, further** (`motion.md`): a sole at the edge of a stair, where one ray may flicker between two heights and
  toes go into the riser; and figures no one sees, which ask for the ground as those in view do.
- [S] **Palms between skeletons of other poses**: how a bone is turned about its own length is not seen from where it
  points, and not corrected (`motion.md`).
- [S · deferred: glTF has no word for a moment of a clip] **Marks a model brings with it.**
- [S] **A walk that does more, further** (`physics.md`): something loose, as a raft, climbed onto out of the water; and a
  `fluid` in the lake of `valley`, which is walked through on its bed.
- [M] **Shelter from the wind, further** (`physics.md`): a leaf that a clip swings within a model without a solid shelters as it rests, since a clip is
  posed by the frame and shelter is asked by the step; and what is cut out by its picture, as leaves are, keeps no wind off, for want of how much of it is filled.
- [M] **Cloth met thread by thread** (`cloth.md`): cloth crosses cloth by its corners alone, thin bars within a `mesh` are met so
  too, and what is once tangled is not undone.
- [M] **Rooms of water, further** (`water.md`, *Rooms that hold an amount*). Left: falling water that meets what is in its way, throws drops and has ragged edges, where it goes through everything as a smooth sheet cut straight; the room that floating things take and
  air that cannot get out; walls that stay wet for a while after a flood, where what is wet is told of the whole scene and not of a place; a handle in the viewport that drags a level, which is a number in the inspector, and openings that run in an editor at rest; and a sound
  of running water shown in a sample, which a script can make of `water_through`.
- [S] **A sheet of water cut where a dry room lies in it** (`water.md`): a basin that `keeps_out` the sea is dry for the eye, for what floats and for who swims, and the sheet of the sea is still drawn through it.
- [L] **Liquid that pours** (`water.md`, `particles.md`): what runs out of a bucket or a tap, over a ledge and down a slope, splashes and gathers in a vessel, for small amounts near the eye, over what fills and floods. To be weighed: particles
  joined into a face on the card, for looks alone, against a liquid the game feels, which has to be the same at every frame rate.
- [S] **Lifts and things that move, further** (`navigation.md`): made with no display at hand. Left: a sample with a lift, and porters who step round a cart seen; one who comes to a led thing that has stood still in the way for more than a second, which is walked against; what lifts cost among many; and a car's turn foreseen.
- [S] **Passages, further** (`navigation.md`, *Passages*): made with no picture looked at. Left: a sample with one; the frame a walker arrives in with a shutter open, which may smear; hair and cloth on who goes through, and one seen by who joined, which no test holds; and one whose ends are both farther than 48 m from a walker, which finds no way through it.
- [S] **Walkers who take turns, looked at** (`navigation.md`): how they wait and back out was seen by nobody. Taking turns costs 26 walkers among planks about a third more to lead.
- [M] **Soft bodies, further** (`physics.md`): wheels do not press into one, wind and water leave them be, one does not meet itself, and who joined does not push them; no test has anyone join a scene with one.
- [S] **Hiding and resting, looked at** (`scene.md`, *Hidden, and at rest*): made with no card at hand. Left: that what comes back smears nothing, that no ray, mirror or other view keeps it, and the marks of the tree; and films, voices of a story, cloths, cables, vehicles, boats and broken pieces at rest tried each by a test of its own.
- [S] **An export that is refused and the older save, tried for real** (`scene.md`, *Exporting*, saves): made with no card at hand. Left: the dialogue of a refused export seen, by keys and read aloud; an export by a true `release` build; and a torn save loaded as a game runs, which says so to nobody but the log and lets no player choose the one before while the newest reads.
- [S] **An export told in the editor, looked at** (`scene.md`, *Exporting*): what will be packed or built, and what takes the room once it is done, were made with no display at hand. Left: both dialogues seen with a long name and many files, and a build that fails told there.
- [S] **A scene made ready, tried on a card** (`scene.md`): `make_ready` was never run in a window. Left: how long the frame of `go_to` takes, that nothing black or late is seen, that two large scenes fit side by side with a sixteenth of the card kept free.
- [S] **Which pass a lost card stood in** (`scene.md`, *Crashes*): a report of a lost card has the scene, the card and the last lines of the log, and not the pass of the frame that was being done; and no real loss has been seen to leave one.
- [L] **Tools that know a game's own plugin** (`scene.md`, `game-tests.md`, `editor.md`): `laurus check`, `laurus test`, the Tests pane, an agent and the editor make a `Game` with no plugin, so its parts are unknown and its verbs refused there. Left: what a plugin adds told by the game's own program and read by them, and tests and films played by that program.
- [S] **An export refused by an older processor, seen** (`build.md`): a program names what the processor lacks and ends, and no processor that lacks anything has run one; nothing but reading its machine code tells that the check itself needs nothing new. An emulator of an older processor would hold both.
- [S] **Exports handed on, tried for real** (`scene.md`, *Exporting*): made with no desktop at hand. Left: the entry seen in a menu of GNOME and KDE and gone from it, the one file opened by a double press, `appstreamcli validate` over the words for a shop, which name no release and rate no content, and the switch in the editor's dialogue seen.
- [S] **A screen chosen, looked at** (`platform.md`): tried on hosted screens alone. Left: two real screens on KWin and another compositor, the window that leaves one and fills the other seen, one unplugged and back, and looking up and down at a share of across felt with a mouse, a stick and a pad's motion.
- [S] **The guide opened from the hub, and followed by hand** (`docs/guide/`, `editor.md`): made with no card at hand. Left: a way from the hub to the guide, which a shipped editor has none for without an address or a copy of it; the pages followed in a window, since what they say one sees was seen by nobody; the five beginnings of the hub and of *New project* seen in a small window and gone through by keys; and the plugin's beginning exported whole.

## Scripts

- [S] **A game joined from a menu, played for real** (`net.md`): menus that host, join and leave were tried over loopback with no window. Left: two windows, one going over from its menu into the other's scene behind the waiting panel, by an address and by a code; the host going on to another scene with who joined after it; and a scene that fails as it opens while the one before goes on.
- [S] **Regions asked for by scripts, tried on a card** (`regions.md`): its tests pass there. Left: what fades and stutters as one is brought in and let go looked at.
- [S] **A game's own menu of settings, further** (`interface.md`): the *Choices* page of `scenes/menu.toml` was made with no card at hand and nobody has seen it, nor bound a real pad through it. Left: that; held or pressed once set by a script; and a tape that hears again the press `bind` waited for.
- [S] **Weight that rests, further** (`physics.md`, `breaking.md`): who joined reads 0 from `carries`, as their bodies are led, and a thing that gives way under its load was never looked at on a card.

## Animation

- [S] **Clips made in the editor, further** (`motion.md`, *Clips made of others*): two models of one stem in one folder share their clips; a pose keyed in the seconds over which the ends are joined is blended with the rest, so it is not wholly the one shown; a clip that another scene or prefab names is refused a new name where it could be followed there too; and the Clips pane's own name field does not follow a clip as the Files pane does.
- [S] **Shapes of a face keyed, looked at** (`motion.md`, `editor.md`): made with no card at hand. Left: the rows and sliders of a face's shapes, the menu and the question of a clip in the Files pane tried in a window with a model that has morphs, and a cutscene's cue followed as its shape clip is named anew.
- [S] **What swings after, further** (`motion.md`, *What swings after*). Left:
  - Water is met by nothing that swings, nor by cloth.
  - At 30 frames a second the limp hair of who lies on the floor ends up to 1.3 cm under it.
  - The still view of the editor has no wind.
  - Hair on a floor, the flutter of a ribbon and chains kept apart looked at on a card.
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
- [S] **Knees that point and backs that turn with the head, looked at** (`motion.md`): `toward` of a `reach` and a `foot` and `along` of a `gaze` were held to numbers alone. Left: a figure seen with them on a card, whether even shares look right between chest, neck and head, and a sample that wears them.
- [S] **Curves of keys, looked at** (`cutscenes.md`, `motion.md`, `editor.md`): the curve views of the Timeline and the Clips pane were drawn for nobody, and the tests of the whole editor on them (`curves`) pass on a card. Left: those views seen; a bend of its own for each axis, and a split nearer than a thousandth.
- [S] **A clip that ends on a place, further** (`motion.md`): the legs over the crate of `scenes/touches.toml` judged in motion; and blends, repertoires and clips played backwards, which are not led.
- [L] **Far figures posed less often, and alike** (`motion.md`): each figure is posed and refitted every frame however small. Left: fewer poses a second for those small in the picture, and a few poses shared by those that play one clip far off, skinned once; marks and
  ways gone stay exact, and shadows and mirrors are weighed (*Simulation that follows attention*).
- [L] **Limp in part, and limp with strength** (`physics.md`, `motion.md`): a figure lies limp whole or not at all. Left: an arm that gives to a blow while the legs run on, and joints that pull toward the pose with a strength, for stumbles and wrestling.
- [S] **Minds that watch for many and go rounds, looked at** (`minds.md`): made with no card at hand. Left: a guard on its rounds watched in a window and shown by a sample, the rows *Watches all*, *Round of*, *Goes round* and *Waits* of the Mind pane seen and worked by keys, and tests of a point that moves, a rerun and
  one who joins in the middle of a round.
- [L] **Ways through the air and the water** (`navigation.md`): walkers have ways over ground alone, so what flies or swims has none and steps round nothing.

## Cutscenes and video

- [L] **Stories made in the editor, further** (`story.md`, *In the editor*; `cutscenes.md`). A talk is made on a canvas, said in every language, tried by hand and played from a node. Left, most of it with no field in the file yet:
  - **What starts one**: a trigger said in the story itself, where the entity that plays it or a script starts it today; and staged sequences listed beside the talks, with how long they last.
  - **Staging within a talk**: cues of a line that move a camera, take a shot or play an act, where only a whole cutscene is staged between two nodes.
  - **How a line is shown and heard**: *Shown as* a bubble over who speaks beside the box and the subtitle, for one line and not for all of the story; *Letters keep pace with the voice*; *Music steps back*.
  - **Tweaks**: every node and line may go beyond what is usual: pauses, speed of the text, ducking and pitch of the voice, framing and easing of the camera, looks, further conditions, what it does besides and hooks of scripts.
  - **In the pane**: words of a key taken out of its table, and counted ones changed; a game played from a node with the variables of the trial; and a voice begun from its middle by keys.
- [S] **Stories, further** (`story.md`): a line that goes on by itself does not know how long its voice is, since a tape and who joined have read no sounds, so it says its `seconds` by hand; and the box has one look and one story is laid out at a time.
- [S] **Films written faster** (`filming.md`): at 1920x1080 `rav1e` with no assembly takes half a second to a second a picture. Weighed anew as pure Rust encoders grow up, or AV1 encoded by the card through Vulkan.
- [M] **A film's shutter over all that moves** (`filming.md`, `lens.md`): surfaces are smeared, and moving shadows and what mirrors show stand sharp in each picture. The
  world traced at several moments of one open shutter would smear them all, where the reference has frames enough to spend.
- [S] **Clean pictures beside a fire** (`filming.md`): the campfire of `arrival` has 2.1 steps of 255 left after the 2048 frames a picture takes at the most,
  where its first shot is clean. Goes with the stills of large scenes above.
- [S] **A game with a plugin filmed from the Timeline** (`filming.md`): the editor knows none, so its films lack what a plugin does.
- [S] **Films in more speakers than two** (`filming.md`): the mixer has up to eight and the film takes a pair.
- [S] **Lips judged on real voices** (`lips.md`): what a mouth does was made and tried on voices put together in code. Listened to and looked at beside
  recordings of several people, languages and rooms, and what it goes by mended where it misses.
- [M] **Lips, further** (`lips.md`): m told from n; the front round vowels of French, German and Turkish, told as wide or as round now; and an ah in a dull recording, told as oh.
- [M] **AV1 on cards that show what they refer to** (`video.md`): a device whose decoder writes the picture shown over the one
  later pictures refer to is left to rav1d.
- [S] **Films with no colour on the card** (`video.md`): monochrome AV1 goes to rav1d.
- [S · deferred: RADV tells no status of a decode] **Damage told by the card** (`video.md`): damage inside a tile ends a film
  decoded by rav1d, and on the card the film plays on wrong until its next key picture. The status of a decode asked for where
  the queue offers it would hand such a film to rav1d.
- [S] **Subtitles, further** (`video.md`): a project's own leaning and heavy faces, or the weights of a variable font, for
  emphasised words, which are slanted and thickened out of one font now.
- [M] **Videos, further** (`video.md`): faster and slower, and one that can be seen through.

## Interface

- [M] **Screens within the world** (`interface.md`, *What another eye sees*): what another eye sees, or a panel with its buttons, is shown only over the picture. On a sheet or a slot of a model instead: a monitor of a camera, a terminal one presses, a
  sign whose words are in every language, lit and mirrored as anything that glows is, pressed by looking at it, and closed where nobody sees it.
- [S] **Keys whose letters no font here can draw** (`interface.md`, *Words that name a key*): they keep their name on a board of the United States unless the project names a font for their script.
- [S] **Another eye in a world one joined** (`net.md`): far from who plays it sees only what the host tells of around them.
- [S] **Languages, further** (`interface.md`, *Words in every language*): the engine's menus in further languages, a
  table each once somebody can vouch for it.
- [S] **A colour by its meaning, further** (`accessibility.md`): tilemaps, terrain, particles, water and fog take none.
- [S] **A pen's cursor by the game's own picture** (`interface.md`, *The pointer*): a `pointer` draws a mouse's alone, and a pen's is always a shape of the system.
- [S] **Where a wide line of a field was wrapped, told to a reader** (`accessibility.md`): it hears the breaks a person made and no others, so up and down go by rows it does not know of.
- [S] **Edges, shadows and marked words, looked at** (`interface.md`): seen by nobody, as `scenes/menu.toml` shows them. Left besides: marked words that run from right to left, around pictures of keys and on lines cut short are held by no test, and the preview of a translated line in the editor shows its marks as written.
- [M] **A panel that blurs what is behind it** (`interface.md`, `color.md`): words over a bright scene ask for a dark plate. Left: how far the picture behind is blurred, in the working space, one copy for as many panels as can share it.
- [M] **A panel drawn by a project's Slang** (`interface.md`, `materials.md`): dials, sweeps and what dissolves are pictures today. As materials of code are, with the panel's size, its own values and the time.
- [M] **Letters on the screen for the rest** (`interface.md`, *Alphabets*): Arabic, Hebrew, Devanagari and Thai come only where a project names a font for them, and one that lacks some of a script's letters shows boxes; Chinese, Japanese and Korean have
  Latin alone, wanting an input method; the zero-width non-joiner of Persian, the vowel marks of Arabic and the geresh of Hebrew are not typed.
- [S] **Letters on the screen, looked at** (`interface.md`, *Alphabets*): made with no card at hand. Left: rows of twelve keys, the many forms of an a and larger words seen in a window, and a letter held on a real pad.
- [S] **Buttons and lists by pointer, looked at** (`interface.md`, *Buttons*): made with no card at hand. Left: a list with round corners and its bar dragged seen in a window; a corner that is cut away still takes a press; and a double press and one by the second button are not on a tape written down (`game-tests.md`).

## Editor

- [S] **A picture of the editor after a click that opens a project** (`editor.md`, *Testing and looking*): `--picture` with `--clicks` on a card of the hub shows an empty editor, since that way never loads the scene that was asked for.
- [S] **A game's own tests, further** (`game-tests.md`). Left: what a scene does only with a device, as sprites that break, which are refused, films, which stand still, and claims about a picture; who joined taken along as the host goes to another scene, where a case lets them go; and
  the rows of the Tests pane, those of cases passed over among them, the dots beside lines no case came to and a tape of what is pressed and typed in a real window, by an input method and a screen reader too, looked at.
- [S] **Going back through a run, looked at** (`rerun.md`): the strip and its icons, the view flown freely while a run is gone back through, the eye the game itself had, going back from a mark, and all of it with someone joined.
- [M] **Going back through a run, further** (`rerun.md`): the last of a run kept beside a crash or in a file, runs of an exported game, several side by side, playing on from an earlier moment with something changed, a frame of the past profiled, marks that stop a replay, and things on their way out kept as they were. Left as well: cheaper footings where a world holds tens of thousands of things, and a stray told before the next check.
- [S] **Tools of a project's own, looked at** (`tools.md`): the pane, the hammer and the button in the log on a card. Refusals are worded for an agent and read oddly to a person, and what a tool takes by `use` from a pack added while the editor is open is found only once the project is opened again.
- [S] **Editing a game that plays, further** (`editor.md`): the corners of flat shapes, the Rooms tool and posing still wait until nothing plays. Brushing a running game, a click, Enter and Escape there, and
  the `part` that plumb lines come down on are to be tried on a card.
- [S] **Things set down in the plane and turned to surfaces, looked at** (`editor.md`): the two states in the bar, a drag along outlines in a flat scene, which snaps to the nearest however far it is, a thing led round several faces, which may end turned about its own axis, and G with a device behind it. A model whose solid is a `mesh` counts there by its hull.
- [S] **Materials of a project's own, further** (`materials.md`). Left: what a material let go from outside the project names, which stays behind and is only said to be missing; and the balls of
  the Files pane, drawn anew each time the editor is opened and kept nowhere.
- [M] **Materials made of nodes, further** (`materials.md`, *A surface made of nodes*). Left: a graph kept in a file and used as a node by several materials, where a group is copied today;
  a property set by a lane of a cutscene or a script on one that wears it, which takes a material made after it now; the ball lit as the scene is and not by the lamps of a studio;
  and a property called anew followed into the `[values]` of the materials made after it.
- [S] **Slang read into nodes, looked at** (`materials.md`): made with no card at hand. Left: *Show it as nodes* pressed in a window, the canvas it lays out and the picture beside that of the Slang it was read from. It reads the file on the disk, not what is typed and not yet saved, and only tells of comments.
- [M] **Materials of code that are glass** (`materials.md`): light sent through and bent by what code works out. Beside `code` it is refused with a word.
- [S] **Materials of code, cut, further** (`materials.md`): no scene under `scenes/` shows a fence or leaves cut by code, so none was looked at, traced or by raster, and neither what a view that wears one costs
  a frame nor how long its programs take to link is known; roofs over weather and particles that strike one have no test; code begun from a cut material does not carry its alpha over, as
  nodes do; and a property called `alpha` makes its code be asked for holes it has not.
- [M] **What code makes glow, aimed at** (`materials.md`): it is found by light that happens on it alone, so a small bright one is grainy where a plain one is not.
- [M] **Corners moved by code** (`materials.md`): a surface pushed out or swayed where it is drawn and where a ray meets it, alike.
- [M] **Materials of code on more than models** (`materials.md`): the covers of a terrain, decals and particles are plain ones only.
- [S] **Slang in the editor, further** (`materials.md`, `editor.md`): a text moved in the Files pane is not named where it went by those that import it; arguments are not hinted, and no name
  is gone to where it is defined.
- [S] **The debugger for scripts, further** (`script.md`, *Standing still at a mark*). Left: a game that runs outside of the editor, on its own, over the network or for an agent; and in a window a variable typed over at a mark, the list of every mark in a low pane and one who joined standing at one looked at.
- [S] **Effects on the canvas, further** (`effects.md`): the rows of what an effect offers show what the scene says and not what a game that plays or a cutscene has made of it at that moment; and an effect made of `particles` leaves out what
  they splash, which could be an emitter let go by a strike.
- [S] **Effects tried further** (`effects.md`): a colour of a `value` over the network, in a save and on a lane of a cutscene, and an effect played under each maker's upscaler; no test has them.
- [S] **Other eyes in the profiler** (`profiling.md`): their passes are not in the card's lane.
- [S] **Lockable files a plain `git` checks out while a project is open** (`git.md`): they stay writable until the next deed of ours or the
  next opening.
- [S] **Players' saves after an id changed, further** (`scene.md`): what a plugin holds keeps the ids it was given, entities that get another
  id as a scene is cut into regions are not said to have been called otherwise, and loading a save of 1600 regions takes half a
  second more though nothing was renamed.
- [S] **Several views, further** (`editor.md`): a plane that cuts away what stands before a view seen straight on, where the front of a
  closed room shows its outer wall; lines between views dragged; true outlines and hidden marks in views not worked in, and navigation
  drawn there; and one that stays on a cutscene's camera while another is worked in.
- [S] **The redesigned editor used by hand** (`editor.md`): its workspaces, palette, foldable groups and motion have been seen in
  pictures and driven by tests, and no one has worked in it.
- [S] **Prefabs worked with where they stand, further** (`editor.md`, `scene.md`): made with no card at hand. Left: the marks of what differs, the icons and places redrawn looked at, a prefab opened and gone back from in a window; one field written into the prefab from the inspector; and marks where several are chosen.
- [S] **Holding a game still, tried on a card** (`editor.md`): its tests pass there. Left: the two buttons in a narrow window, the variables in the inspector, orbiting and flying while held, and what is heard as it is held, stepped and let go; several at play stepped together; and leaving the game's eye by keys alone.
- [S] **Late frames and recordings looked at on a card** (`profiling.md`): both were made with none at hand. Left: a hitch caused in a scene that plays and rightly blamed, its thresholds not too eager as scenes load and in the editor, the pane's head seen in a narrow width, and a saved recording opened in Perfetto.
- [S] **The brushes of land looked at and timed** (`terrain.md`, `editor.md`): set, terrace, roughen, wear, ramp and stamp were made with no card at hand. Left: their bar in a narrow and a wide view, their icons and the square outline of a stamp seen, and wearing down under the widest brush timed.
- [S] **What an agent looks at as it plays, tried on a card** (`mcp.md`): `looks` of `play` were made with none at hand. Left: a picture at each moment seen, by a view, an aspect and the sketches; and a play that ends where one without looks does.
- [S] **What a frame costs, held against a card** (`profiling.md`): `capture --costs` was tried on software Vulkan alone. Its passes, with `--for` and `--walking` and without, are to be read beside the Profiler pane on a real card, and its triangles against scenes whose counts are known.
- [S] **What is heard, seen, tried on a card** (`making.md`, `sound.md`): `--shows sounds` looked at past a wall, a doorway and water, with labels that are wide or lie over one another; and the device tests in `mcp.rs` run. `what_is_heard()` in a script that another brings in only as the game plays does not make a `play` of an agent bring the card, so it says nothing there.
- [S] **What is solid and what a thing is, tried in a window** (`making.md`): the lines of what is solid and of joints seen by day and by night, their colours, their width and what thousands of them cost a frame; F1 with the pointer free, held and on a scaled display, long answers in the console, the pinned corner beside what a game writes there, and all of it told to a screen reader.
- [L] **An agent beside the person in one editor** (`mcp.md`): a running editor may be reached by an agent, which is decided; today `laurus mcp` works in a process of its own and sees no unsaved deed, choice or view of the person's.
  Left: `laurus mcp` finding the editor that has the project open and passing its conversation on to it, and working by itself as now where there is none; the open document shared, with what is unsaved, chosen and looked at told to the agent;
  its deeds in one row of undos with the person's, marked as its own, and none made in the middle of a drag; and things shown to the person by it: a choice, a view, a place in a script. To be settled as it is built: how it is let in, best by the
  person in the editor and only from the same account on the same machine, never over the network; how it is seen to be there and sent away; and whether it may save, or play the game, unasked.
- [S] **The settings of a project, looked at** (`editor.md`, *The settings of a project*): every one has its row, made and tested with no card at hand. Left: the dialogue
  seen, in a small window too, and when a change takes effect tried in a game that plays.
- [S] **More of git in the Git pane, looked at** (`git.md`): throwing away, putting aside, mending and branches named anew were made with no card at hand. Left: the third view, *More* beside Commit and what is asked before anything is lost seen, in a narrow pane too, and *Shift+F10* on a changed file.
- [S] **What changed in a scene, looked at** (`git.md`): made with no card at hand. Left: the list seen, long names and a narrow pane too, and heard with a reader; and a change on show told anew when its file is written again, as lines or as a scene, where today it waits until the file is chosen anew.
- [S] **Parts copied, and one file for another, looked at** (`editor.md`): made with no card at hand. Left: the menu on a part's band and the dialogue that says how much changes seen; and materials, effects and stories that name the file replaced, which are neither changed nor counted.
- [S] **Files made and shown, and going about in scripts, looked at** (`editor.md`): made with no display at hand. Left: the entries and the name dialogue of the Files pane, the red dot on a script that does not read, the bracket that is marked, the row of *Go to line* and the list of scripts that do not read, all seen; and a file shown in a real file manager over the bus and by `xdg-open`.
- [S] **The list of deeds, places of the eye and finding by file, looked at** (`editor.md`): made with no card at hand. Left: both lists, the name asked for a place, the file told in a row of the tree and the button beside the search seen; a place kept and gone to
  in a real editor, from the top and in a flat scene, which no test without a card holds; Alt and Alt+Shift with digits on a real keyboard, as one of France; and the lists heard with a reader.

## Input

- [S] **Rumble felt on real pads** (`platform.md`): an Xbox, a PlayStation and a Steam pad, for how strong each motor is.
  Only the kernel's virtual pads have been shaken.
- [S] **A pad's motion and light tried on real ones** (`platform.md`, *Motion*, *Light*): no PlayStation, Nintendo or Steam pad has been
  turned or lit. Only pads and motion devices made in the kernel by a test, streams made in code and lamps that are files have. To be settled by hand: whether each
  maker's pad turns the eye the way it is turned, whether the figures by which one is said to lie, to be held still and to be turned slowly hold for real
  sensors and hands, that motion is paired with its pad by cable and over Bluetooth, and that the README's udev rules let both through. A single Joy-Con held
  on its side turns the eye wrongly.
- [M] **A divided picture for several at one screen** (`platform.md`, *Players*; `render.md`, *Other eyes*): all share one picture and one pair of ears. Left: a part of the screen for each, with the pointer and the panels
  of whoever it belongs to.
- [S] **Others who play, in a region that was away** (`regions.md`): after a save is read, a region a second player's person hangs under comes only once somebody is near it, and a script may let go one that holds the person of who joined.
- [S] **Seats, pens, input methods and the frame tried for real** (`platform.md`): a GNOME session, a tablet, two seats and an input method
  that takes letters back, and the pointer drawn by a game's picture on a sharp display and at a scale between whole ones, which the tests have only from a compositor of their own.
- [S] **Rings, strips and dials of a tablet** (`platform.md`), which are not heard.

## Sound

- [S] **A sound of several files, further** (`sound.md`): two of several files that loop do not close on one another to the sample, since a frame begins the next; `play` with several files is counted on each machine by itself, so two
  players may hear different ones for one step; and in the inspector the files of the list cannot be put in another order, nor is there an entry of its own in the Add menu for `gives_way`.
- [S] **Voices in two languages, listened to** (`sound.md`, *In the language that is spoken*): `scenes/speaks.toml` says its line in two by voices made in code. By ear, with voices of people: a line that goes over to another language in the middle, and
  one that rings on past its cue.
- [S] **Voices in the Timeline and in films, looked at and listened to** (`cutscenes.md`, `sound.md`, `lips.md`): lines that ring past their cues, the row *Voices* of the project settings, a face led by the sound of a film and a film dubbed anew while it is open were tried with no card, display or sound.
- [S] **Layered music, listened to** (`music.md`): it is held to numbers and nobody has heard it. Cross-fades, the stinger and the sample on speakers and on headphones.
- [S] **Two ears, listened to** (`sound.md`): what headphones get is held to a sphere's numbers and has been heard by no one. To be tried with
  headphones in a socket and over Bluetooth, for whether they are known for what they are and how well ahead, behind and above are told apart.
- [S] **Echoes and doors, listened to** (`sound.md`): held to numbers and heard by no one. A door opening slowly on a steady sound, a
  clap beside a lone wall, walking along a wall, headphones, a scene of many models without a `solid`, a gate opened by its clip, a
  film on a sheet heard from the next room, and the output changed while a panel of volumes is open.
- [S] **Ears under water, listened to** (`sound.md`, *Ears under water*, *A group that is treated*): `scenes/dive.toml` is held to numbers and heard by no one. To be settled by ear on speakers and on headphones: the 900 Hz wet ears are dulled from,
  the 29.5 dB the face takes, the 0.12 s they go under in, and the telephone, the bad radio, the door and the ringing.
- [S] **A gate of skinned leaves** (`sound.md`): it is taken for a figure and stops nothing without a `solid`.
- [M] **Voices of those who play together, further** (`voices.md`). Left:
  - The echo of loudspeakers and the noise past what the gate keeps out, which others hear today.
  - Lips worked out more cheaply: eight who speak at once take 30 % of a core for theirs.
  - What is lost sent twice, once a pure-Rust coder of Opus does both ways of it.
  - The words that say the microphone is open are English alone, since a game could blank those of its own table; tables that ship with the engine itself.
- [S] **Voices of those who play, tried for real** (`voices.md`): no microphone was ever opened. Left: one heard, unplugged and refused under PipeWire, the page of voices and what shows an open microphone looked at, over the editor's bar too, and two people talking over a real network.
- [M] **Whoever joins from the editor, shown all a player is** (`editor.md`, *Several at play*, `scene.md`, *Staging*): a film over the whole screen, a pointer the game draws, colours helped and what is hidden behind what are not
  shown to them, since the renderer has these for the picture of the frame alone.
- [S] **Several at play in the editor, looked at** (`editor.md`, *Several at play*): the menu and settings of outages and an agent's pictures through the eyes of who joined were seen by nobody.
- [S] **Seeks and fades of sounds listened to** (`sound.md`): both are tested by the samples the mixer gives, and nobody has heard them on a device. Left: listening to a seek in a clip and in a reel, a fade and a bound on many at once.
- [S] **Sounds that face a way, and sounds along a river, listened to** (`sound.md`): held to numbers alone. Left: a loudspeaker walked round in a room and a river walked along, heard on speakers and headphones; the fields greyed where a sound is `everywhere`; a mind that hears less behind one; and a film and a game joined with them.
- [S] **Music that goes round a range and changes its tempo, listened to** (`music.md`): held to the samples alone. Left: a sample whose piece has a
  beginning and a change of tempo, and somebody hearing it.
- [S] **One voice as over a radio, listened to** (`sound.md`, *Groups of a project's own*): held to numbers with no sound at hand. Left: a sample with a `project.toml` that names a group of its own and treats it beside voices that are not, heard.
- [S] **Ears on an entity, sounds that stop carrying and rings that are said, listened to** (`sound.md`): held to numbers alone. Left: both falls and the fade at their edge, ears that go with a player seen from above on speakers and headphones, a `ring` walked into and out of, a sample that has each, voices
  between machines where the ears are far from the player, and the lines of `--shows sounds` that end at them.

## Platform

- [M] **Colour on compositors that take less.** Colour is managed only where a compositor
  takes explicit primaries and luminances, as KWin does. One that takes named primaries
  alone, or no luminances, could still be told of sRGB, Display P3 and BT.2020 pixels by
  name and of PQ by its own defaults; none is on the development machine to test against.
- [L] **More than one window.** A second window is a connection of its own, which already works. As one process with several, the seam's
  events must say which window they are of, the backend's state must part into the connection with its seats and each window's own, the
  renderer must part into the card with its pipelines and each window's swapchain and history, and the editor needs a face for each.
- [L · deferred: a Windows machine] **Windows.** A window and events backend, a sound backend,
  the swapchain's colour space described the Windows way, the upscaler DLLs loaded directly,
  and the workspace cross-checked from Linux before each push.
- [L · deferred: Windows shipped, and a Mac] **macOS**, considered after Linux and Windows: a window, events, sound and a screen reader behind the seams there are, and Vulkan over Metal by a layer. To be weighed first: what such a layer has of
  what `render.md` asks of a device, ray tracing above all, against *Probes filled without ray tracing*.
- [L · deferred: Windows shipped, and devices] **Android and iOS**, considered last: touch as a way to play and to press what a menu holds, a game that is put aside and taken up again at any moment, memory and heat of a telephone, and packages each store
  takes. The editor stays on a desk. Lit by raster, so it waits for *Probes filled without ray tracing*; iOS shares its layer with macOS.
- [M · deferred: the Windows backend] **DirectStorage on Windows.** What is loaded is read through it there, batched past the
  file cache and into memory the graphics card copies from, behind the seam `laurus-asset` reads files through, so nothing above
  knows. To decide: what becomes of the digests and the LZ4 blocks of a pack (`asset.md`), which are checked and undone on the
  processor today, and whether it may write straight into memory shared with Vulkan, since it knows Direct3D 12 alone.
- [S · deferred: the Windows backend and XeLL for Vulkan] **Intel's XeLL.** The XeSS SDK (3.0.2) ships its low latency for
  Direct3D 12 alone, so laurus, drawing through Vulkan, cannot call it anywhere yet (`render.md`, *Latency*). Once Intel
  ships a Vulkan path it is one more of the vendor's marks beside Anti-Lag 2 and Reflex, its library taken in and pinned
  as FSR's and XeSS's are (`upscaling.md`).

- [S] **Mods made in the editor, looked at** (`mods.md`, *In the editor*): made with no card at hand. Left: the hub's entry, both dialogs, the dimmed tiles and the menus seen, by keys and read aloud, and a mod tried in a game really exported.
- [S] **Mods made in the editor, looked at** (`mods.md`): made with no card at hand. Left: the first press of a brush on the ground of the game, the question it asks and the stroke after it, and a surface of nodes refused, all seen.
- [S] **Mods, looked at** (`mods.md`): the page *Mods* by keys, pad and a reader, the question before a save made with others is loaded, beginning anew and the thirty frames until mods went well, all in a window. A start that failed is told on the screen only once settings are opened.
- [M] **Platform services**: achievements, friends, saves kept online and what a storefront asks of a game it sells,
  through the storefront's own library behind a seam that names none, off unless a game asks and sending nothing about
  the person otherwise.

## Sample games and scenes

- [L] **A flight simulator foundation** (`physics.md`, `net.md`): `flight` currently describes the free editor/game camera, while `Vehicle` describes a ground vehicle. Add an aircraft body with deterministic six-degree-of-freedom integration, lift and drag curves, thrust and propeller or turbine engines, control surfaces, trim, stalls, spins, ground effect, landing gear and crash state. Expose the aircraft through scene data and scripts, and reuse the existing loose bodies, wind, terrain, water, weather, saves and network seams. `Ways through the air and the water` already records the need for three-dimensional navigation.
- [M] **Airports and airspace** (`navigation.md`, `interface.md`, `sound.md`): authored airports need runways, taxiways, gates and approach data. Flight routes need three-dimensional waypoints, airspace volumes, terrain clearance, takeoff and landing procedures, traffic, radio or ATC messages and mission objectives. Free flight, training, landing challenges, exploration, cargo or passenger routes and emergency scenarios give those systems game loops. The ground navigation and mind systems provide the integration points, while aerial routing and operations remain to be built.
- [M] **Cockpits and aircraft presentation** (`interface.md`, `render.md`, `sound.md`): add cockpit and chase views, gauges for attitude, heading, altitude, airspeed and engine state, a navigation display, interactive controls, camera transitions, vibration and readable engine, wind and radio audio. This builds on screens within the world, multiple views, input bindings and directional sound.
- [L] **Production vehicle dynamics** (`physics.md`): the current vehicle model supplies wheels, suspension, grip, torque, gears, seats and network correction. Extend it for combined longitudinal and lateral tyre forces, differential and drivetrain behavior, steering geometry, clutch and engine braking, traction, ABS and stability controls, aerodynamic drag and downforce, and predictable behavior across terrain covers. Keep the existing fixed-step and replay determinism guarantees.
- [M] **A car game's roads and race loop** (`terrain.md`, `along.md`, `navigation.md`, `interface.md`): build spline-authored roads, shoulders, markings, barriers, pit areas and traffic lanes that feed collision, surface grip, streaming and navigation. Add traffic and opponent driving, starts, laps, sectors, checkpoints, penalties, finishes, timing, leaderboards, ghost cars, recovery and respawn. Circuit, rally, time-trial, stunt, delivery and pursuit events give those systems game loops. The vehicle and seat sample in `scenes/drive.toml` supplies the starting fixture.
- [M] **Vehicle damage, tuning and progression** (`breaking.md`, `scene.md`, `script.md`): extend breaking and saves with vehicle-specific deformation and mechanical damage, visual damage states, repair and reset rules, garage configuration, paint and parts, upgrades, unlocks and persistent career or event progress. Scripts should be able to inspect damage, service state and tuning while networked games keep authoritative outcomes.
- [M] **Parkour traversal depth** (`physics.md`, `navigation.md`, `ropes.md`): the current `scenes/parkour` course covers running, early and late jumps, vaults, slides, wall runs, wall kicks, ledge grabs, checkpoints, a timer, hints, effects, music, saves and controller input. Extend the sample with momentum and stamina, ledge mantle and drop variants, wall-run transitions, moving-platform and lift routes, rope transfers, hazards, branching routes and reliable fall recovery. Reuse the planned rope, lift, passage and moving-object work so traversal stays unified.
- [M] **Parkour animation and camera polish** (`motion.md`, `render.md`, `physics.md`): combine the planned motion-matching, animation-graph, feet and hand placement, and partial ragdoll work with traversal-specific blends. Add context-aware takeoffs and landings, camera framing, field-of-view and roll changes, impact feedback, surface-aware footsteps and accessibility controls for motion intensity. The existing carried view, jolts, behind view, sound and input seams are the base.
- [M] **Parkour competition and replay** (`rerun.md`, `interface.md`, `net.md`): the sample records a best time and has deterministic tapes. Add split times, medals, route records, ghost runs, seeded or daily challenges, replay export and validation, and network-safe leaderboard submission. Fold this into the existing rerun and save systems so a run can be inspected and reproduced.
- [M] **A shared realistic outdoor simulation** (`terrain.md`, `weather.md`, `streaming.md`, `navigation.md`): terrain, covers, vegetation, water, fog, clouds, weather, streaming and level of detail already provide the rendering and world foundations. Add a shared environment state for local wind and turbulence, visibility, wetness, ice, mud and gravel grip, puddles, snow or soil deformation, tire and foot tracks, and deterministic persistence across saves and network sessions. Roads and runways should use the same material and terrain queries as wheels, feet and aircraft.
- [M] **Flight, car and parkour reference projects** (`scenes/`, `game-tests.md`, `profiling.md`): add a flight project and a racing project beside the existing `scenes/drive.toml` and `scenes/parkour`, each with a tutorial route, scripted game tests, deterministic tapes or scenarios, save and network cases, and performance captures at representative world scales. The parkour project gains the traversal, competition and presentation work above, and all three projects share the outdoor environment fixtures.
- [M] **The parkour game at full rate** (`scenes/parkour`): about 30 ms of the device a frame at 2560x1440 native on an RX 9070 XT,
  measured beside other work, a third of it bounced light and a fifth fog.
- [S] **The parkour game played by hand**: its feel, sounds and music judged by a person, with keys and with a pad. It has been
  finished by tapes alone.
- [M] **A sample of what no sample shows** (`scene.md`): a figure followed by an eye behind it, among a cone of light, fog in one place, a gaze, a grip, a film on a sheet, and things on a spring, a rail and a weld. Each has
  code, and most have tests, but no scene file of `scenes/` says one.

## 2D

- [S] **The edges and the room of a view that pans dragged where they are drawn** (`2d.md`): a chosen one shows them as lines and takes them by numbers alone. There are no handles for a box in the plane yet.
- [S] **A view that pans judged by hand** (`scenes/yard.toml`): its room, its lag and its look ahead were set by numbers and looked at in still pictures, never felt with keys or a pad, nor with two at one screen.
- [S] **Figures of cut-out pieces, further** (`2d.md`): past five figures of 15 pieces deep in one layer two may mix, whether they overlap is judged by their rest and a quarter more, a figure in a pack is not shown as it is edited, and a joint or a piece named anew is not followed in clips another figure takes from it nor in the marks of a running game or a save.
- [S] **Figures of cut-out pieces, looked at** (`2d.md`): one stands well in a picture. Left: their relief, glow, light when turned round, order among tiles, what they smear and how they follow a drag in the editor.
- [S] **Isometric and hexagonal tiles, looked at** (`2d.md`): `court` is seen whole in a picture, in order and with no seams. Left: hexagons, and the outlines, marks and palette of the editor.
- [S] **Tiles on other grids, further** (`2d.md`): regular hexagons are mirrored and not turned by sixths, and past 81 rows of tall tiles in one view the order of what is far apart begins again.
- [S] **Models, lamps and smoke in a layer that comes again are there only once** (`2d.md`): only what is flat comes round again. A second view of a split screen
  sees layers as the first does, and a solid in a layer is felt where it is written.
- [S] **A shape of many pieces made by a script makes one late frame** (`breaking.md`): cutting one into 128 takes 16 ms, where the shape is brought in.
- [S] **Sprites that face the eye, further** (`2d.md`): made with no card at hand, and no test opens a stage with one. Left: both ways seen with an eye that moves, in a mirror, by their shadow and on a split screen; a sample; and a picture chosen of eight by the angle it is seen from, which wants a picture for each view where a placing is one for all eyes.
- [S] **Loose sheets and pivots of slices, looked at** (`2d.md`, *Sheets and flipbooks*): made with no card at hand. Left: one of each seen playing and flipped, an export with a loose sheet tried by a test, and its frames kept with what is cooked, since the picture is decoded again each time it is loaded.
- [M] **Pixels of one size** (`2d.md`): `nearest` keeps texels square and the scene is drawn at the screen's size, so what is turned or scaled is not on the grid of the rest. Left: a height in pixels a scene is drawn at and enlarged from by whole numbers, a view that glides
  without shaking what it follows, first by raster.
- [M] **Rain and snow in flat scenes** (`weather.md`, `2d.md`): a `weather` there is left out and logged.
