# Overworld terrain, biomes, and caves (milestone 16.2)

This plan breaks the Overworld part of milestone 16.2 in [PLAN2.md](PLAN2.md) into smaller
milestones. It follows the method of the End generator (`worldgen::end`):

1. Port the vanilla 26.3 code from the bytecode, in `float`, with the same operation order.
2. Write the router and the builders as Rust code. Use the vanilla data pack only to check them.
3. Verify each part against values from the vanilla classes (`Vectors.java`) and against the
   reference chunks (`worldgen_reference compare`).
4. Record the results in the status of each milestone. Explain each remaining difference.

The Overworld is much larger than the End. The End router had 4 density function types and no
fluids, carvers, or surface rules. The Overworld router has approximately 30 types, 3 splines of
more than 90 KB of data, 64 noises, 50 surface biomes, aquifers, ore veins, 3 carvers, and more
than 400 surface rule nodes.

## Facts from the 26.3 data

These facts come from the extracted data pack (`target/worldgen-reference/26.3/datapack/`).

- Noise settings `minecraft:overworld`: Y -64 to 320, sea level 63, default block stone, default
  fluid water, `legacy_random_source: false` (Xoroshiro).
- The `interpolated` cells are 4 x 8 x 4 blocks. `chunk_surface_level` is a new `interpolated`
  function with 16 x 1 x 16 cells over `preliminary_surface_level`.
- `preliminary_surface_level` is a `find_top_surface` function (new in 26.x). It replaces the
  old hard-coded preliminary surface search. The aquifers and the surface rules use it.
- New or changed density function types: `gradient` (with `axis`), `sub`, `div`, `cube`,
  `find_top_surface`, `interval_select`, `range_choice`.
- The ore veins are now a surface rule (`minecraft:ore_vein` in `material_rule/overworld/`),
  not part of the noise fill.
- There is a new cave biome, `minecraft:sulfur_caves`, with its own surface rule
  (`sulfur_cave_bands`) and noise (`sulfur_cave_gradient`). Also new: `dappled_forest`.
- The overworld biome parameters (`multi_noise_biome_source_parameter_list/overworld.json`)
  only name the preset `minecraft:overworld`. The parameters come from `OverworldBiomeBuilder`
  in code, so they are not in the data pack.
- `blend_alpha`, `blend_offset`, and `blend_density` are for the blending of old chunks. In a
  new world they are 1, 0, and the input. `beardifier` is 0 until structures come (16.3).
- All the overworld biomes use the carvers `cave`, `cave_extra_underground`, and `canyon`.
- The noise router has 8 fields: `temperature`, `vegetation`, `continents`, `erosion`, `depth`,
  `ridges`, `chunk_surface_level`, and `final_density`. The aquifer functions are in the
  `aquifers` object of the noise settings (`barrier`, `fluid_level_floodedness`,
  `fluid_level_spread`, `lava`, `exclusion`, `surface_level`). The vein functions are density
  functions in `overworld/ore_vein/` that the ore vein rule uses.
- The types `weird_scaled_sampler` and `shifted_noise` are gone. The spaghetti caves use
  `interval_select` of `noise` functions times the rarity (`QuantizedSpaghettiRarity`). The
  `noise` type has the optional fields `shift_x`, `shift_y`, and `shift_z`.
- `NoiseBasedChunkGenerator.buildTerrain` does the noise fill (`doFill`), the surface
  (`buildSurface`), and the carvers (`generateCarvers`) in one task, with one `NoiseChunk`.
- A density function has two paths: `sampleValue` (one block) and `sampleVolume` (a box of
  blocks). Chunk generation uses `sampleVolume`. The two paths can give different float bits,
  because the coordinates are multiplied in a different order (for example
  `block * (scale * frequency)` against `(block * scale) * frequency`). Port both paths.

Baseline (`compare --generator vanilla`, flat layers for the Overworld, seed `Endstone`):
biomes 0%, all heightmaps 0%, terrain shape 69.3%, block states 68.4%.

## The decision about the code form

Recommendation: port the vanilla builders as Rust code, and do not read the data pack at run
time.

- Vanilla makes the overworld router in code (`NoiseRouterData`, `TerrainProvider`,
  `OverworldBiomeBuilder`, `SurfaceRuleData`). The data pack JSON is the output of this code.
  A port of the builders is smaller than the JSON (`offset.json` alone is 53 KB) and it is easy
  to read. It also gives `overworld_amplified`, `overworld_large_biomes`, and the nether with
  small changes.
- The vanilla data is not committed, so Endstone cannot read it at run time.
- A testbed check serializes the Rust router and the Rust surface rules to the vanilla JSON form
  and compares them with the extracted data pack. Thus the data pack is the test oracle.
- Evaluate the router as a typed tree of density functions (an enum), made once for each seed.
  The End router was small enough for hand-written functions. The Overworld router is not, and
  the nether can use the same tree.

## Reference by stage

The reference worlds have finished chunks. Features (ores, trees, lakes, grass) change many
blocks in these chunks. Thus a correct base terrain can never get near 100% on block states.
The End was easy to explain because it had few features. The Overworld has features in each
chunk. So the first milestone adds references for each generation stage.

### O0. Stage references and probes

Make vanilla values for each stage, so that each later milestone has an exact target.

1. Add `StageDump.java` next to `Vectors.java`. It uses the 26.3 classes directly, with no
   server. For each reference seed and reference chunk, it makes a `ProtoChunk` and runs the
   stages one at a time: biomes, `fillFromNoise`, `buildSurface`, and `applyCarvers`. After
   each stage, it writes the biomes and the block states of the chunk to a compact file
   (palette and indices, like the Anvil sections). Use features off, and no structures.
2. In the same tool, write probe values: each router output (`continents`, `erosion`,
   `depth`, `ridges`, `temperature`, `vegetation`, `final_density`,
   `preliminary_surface_level`, and the aquifer and vein functions) at fixed points. Use
   points with negative coordinates and points at cell edges. Write the `float` bits, so that
   the comparison is exact.
3. Add a `stages` input to `worldgen::reference`. `compare` then reports each stage against
   its own reference (`noise`, `surface`, `carvers`) and against the finished chunks.
4. Add reference areas that the four current areas do not have: a mountain peak, an ocean
   with deep ocean, a river, badlands, a frozen ocean with icebergs, deep dark, lush caves,
   dripstone caves, and sulfur caves. Find them with `/locate biome` in the vanilla server for
   one seed, and record the coordinates and the note in `REFERENCE_AREAS`.
5. Add `worldgen_reference check-data`. It compares the JSON from the Rust builders (from O2,
   O3, and O6) with the extracted data pack.

Done when: `fetch` and `generate` make the stage files and the probe file for the three seeds,
and `compare` shows a row for each stage (all 0% for the flat generator).

Status: done.

- `testdata/StageDump.java` runs the stages of `NoiseBasedChunkGenerator` one at a time on a
  `ProtoChunk`: `createBiomes`, then `doFill`, `buildSurface`, and `generateCarvers` by
  reflection on one `NoiseChunk`, as `buildTerrain` does. It loads the world registries from the
  vanilla data pack, as the server does. The biome manager of the surface stage reads the biomes
  of the neighbor chunks after their biomes stage, as the `WorldGenRegion` does. There are no
  structures, no blending, and no features.
- `stages.txt` has a record for each chunk and stage (`chunk`, `palette`, and run-length `data`
  lines, in the order Y, Z, X). `probes.txt` has the point value and the volume value of 45
  density functions (each `overworld/` function, the router fields, and the aquifer functions)
  at 12 points, as float bits.
- `fetch` now also extracts the game jar and its libraries from the server jar
  (`target/worldgen-reference/26.3/classpath/`). `generate` compiles and runs StageDump after the
  world of each seed. The new command `stages` runs only StageDump. It does not start a server,
  so it does not need `--accept-eula`. A `complete` file now has a hash of `REFERENCE_AREAS`, so
  `generate` makes a world again when the areas change.
- `worldgen::reference` has `Stage`, `StageReference`, `parse_probes`, and
  `DimensionReport::compare_stage`. `compare` adds the rows `<stage> stage: ...` (biomes, the
  four heightmaps from the blocks, terrain shape, and block states) for each overworld chunk.
- The row `stage reference check: biomes` compares the biomes stage with the finished vanilla
  chunks. It is 100% for the three seeds (79,872 cells each), so StageDump agrees with the
  server.
- New areas in `REFERENCE_AREAS`: a mountain peak (`jagged_peaks`), deep ocean, a river,
  badlands, eroded badlands, a deep frozen ocean, deep dark, dripstone caves, and sulfur caves.
  They are the result of the `/locate biome` search (`BiomeSource.findClosestBiome3d` from 0, 64,
  0) for the seed 12345, made with the vanilla classes and no server. The origin area has lush
  caves for this seed. The overworld now has 133 chunks.
- `check-data` compares the Rust noises with `worldgen/noise` of the data pack: 64 of 64 are the
  same. The JSON numbers need `serde_json` with `float_roundtrip`. Without it, 6 values of
  `base_amplitude` parse to the next double.
- Flat generator results for the stage rows (52 old chunks, the stage references of all 133
  chunks): biomes stage 0 to 23%, noise stage block states 64.9 to 69.0%, surface stage 65.1 to
  69.3%, carvers stage 65.6 to 69.8%. The finished rows did not change (seed `Endstone`: terrain
  shape 69.3%, block states 68.4%).
- The finished worlds did not have the 81 chunks of the new areas at first. Since O5 they have
  them (`generate` was run again).
- Since O2, `compare` computes each probe with the Rust router (see the status of O2).

### O1. Noise primitives

Port the noise samplers that the Overworld uses, in `worldgen::noise`.

1. `ImprovedNoise` (Perlin), `PerlinNoise` (octaves with `firstOctave` and amplitudes), and
   `NormalNoise` (two Perlin noises with the value factor). Use the volume path and the
   seeding of 26.3 (`fromHashOf` of the noise key with the Xoroshiro factory).
2. The 64 noise parameters (`worldgen/noise/`) as Rust constants, with a key for each.
3. The `minecraft:noise`, `shifted_noise`, and `weird_scaled_sampler` functions (rarity
   mappers type 1 and type 2), and `shift_a`, `shift_b`, `shift`.
4. `CubicSpline` with `float` math, in the order of the bytecode, including the derivatives and
   the extrapolation at the ends.

Verify: unit tests against new lines in `vectors_26.3.txt` (noise values at fixed points for
each primitive, and spline values).

Done when: each value matches by bits.

Status: done.

- `worldgen::noise` has `PerlinNoise` (the point path `get`, `get_2d`, and the volume path
  `add_to_volume`), `NoiseStack`, `NormalNoise` (`NoiseParameters`, the octaves, the
  normalization with the Java compensated sum of `DoubleStream.sum`, `create`, and
  `create_for_legacy_nether_biome`), and `DensityVolume`.
- `worldgen::noises` has the 64 vanilla noises as code (`NoiseData`: the first octave and the
  amplitudes of `NormalNoise.createParity`), with `instantiate` for one seed. The plan said 63,
  but 26.3 has 64.
- The noise density functions: `NoiseSampler` (`minecraft:noise` without and with shifts, the
  point path and the volume path) and `ShiftSampler` (`shift`, `shift_a`, and `shift_b`). The
  volume path of `shift_b` puts the factor 4 in the amplitude of each layer, so its float bits
  are not the same as the point path. 26.3 has no `weird_scaled_sampler`, so O2 makes the
  spaghetti rarity from `interval_select` and `noise`.
- `worldgen::spline` has `CubicSpline` and `SplineBuilder` (with the value transformer) in
  `float`, with the extrapolation at the ends and the `Mth.binarySearch` interval search. The
  `range` of a spline is not ported yet. Port it in O2 if a function needs it.
- `Vectors.java` now starts the vanilla bootstrap and prints `perlin`, `perlinlegacy`, `normal`
  (each of the 64 noises for two seeds), `nether`, `dfnoise` (the shift functions and noise
  functions with shifts), and `spline` lines. Each value matches by bits
  (`worldgen::vectors`).

### O2. Density functions and the noise router

Build the overworld noise router as a typed tree.

1. The tree: constants, `add`, `sub`, `mul`, `div`, `min`, `max`, `abs`, `square`, `cube`,
   `half_negative`, `quarter_negative`, `squeeze`, `clamp`, `lerp`, `gradient`,
   `range_choice`, `interval_select`, `spline`, the noise functions of O1,
   `old_blended_noise` (already in `noise.rs`), `find_top_surface`, and the blending and
   `beardifier` functions as their new world values.
2. The cache markers (`cache`, `cache_2d`, `flat_cache`, `cache_once`, `interpolated`). Use
   them first only as markers, so that the values are correct before the speed is.
3. Port `NoiseRouterData.overworld` and `TerrainProvider` (the `offset`, `factor`, and
   `jaggedness` splines). Keep the presets `amplified` and `large_biomes` as parameters, but
   test only the default.
4. A function that serializes the tree to the vanilla JSON form, for `check-data`.

Verify: `check-data` shows the same tree as the data pack. The router probes of O0 match by
bits for each output, at each point.

Done when: all router probes match.

Status: done.

- `worldgen::density` has the density functions as a typed tree (`DensityFunction`): the types
  that the overworld uses, the cache markers, `slice`, and the references to registry entries.
  Each type has its value range (`worldgen::interval`, a port of `Interval`), its domain axes,
  and its data pack form (`to_json`). The `range` of a spline (not done in O1) is in this module.
- `worldgen::sampler` ports `DensityFunctionCompiler` and the samplers. Before it compiles a
  function, the compiler changes the tree as vanilla does: it inlines the references, it makes
  one shared cache for equal cache inputs (also between different functions), and it puts each
  function in `slice` functions for the axes that its value does not use (`SliceUniformAxes`).
  The volume path of a slice samples a smaller volume and copies the values, so the slices
  change float bits. The samplers have the special forms of vanilla for constant operands (for
  example, `x - c` is `x + (-c)` and `x / c` is `x * (1 / c)`), and `min` and `max` use the
  ranges of their operands. Each sampler has the point path and the volume path.
- The caches are not only markers. `SamplerContext` ports the vanilla cache cells: in the
  context of a `NoiseChunk`, a point in the last volume of a cache gets the volume value.
  `find_top_surface` samples its density by points in its volume path, so
  `preliminary_surface_level` and `chunk_surface_level` need this to match by bits. O8 uses
  the same caches for speed.
- `old_blended_noise` compiles to the vanilla samplers (`lerp`, `clamp`, and three noise
  samplers of smeared Perlin stacks). `SmearedPerlinNoise` and `SmearedFbm` now also have the
  point path, which has a different operation order than the volume path.
- `worldgen::router` ports `NoiseRouterData` (the default, large biomes, and amplified overworld
  functions, the caves, the ore veins, and the aquifer functions) and `TerrainProvider`.
  `OverworldNoise` compiles the functions for one seed. The blending functions have their new
  world values, and the beardifier is 0.
- `check-data` now also compares the density functions (51 of 51 the same: the entries at the
  top of `density_function/` and the three overworld folders) and the router and aquifer fields
  of the three overworld noise settings (42 of 42 the same). The large biomes and amplified
  presets have only this JSON check.
- `compare` computes each probe with the Rust router: 540 of 540 values match by bits on the
  point path and on the volume path, for each of the three seeds (2 s for each seed in release
  mode). The report of each seed has a section for the probes.
- `testdata/probes_26.3_12345.txt` is a copy of the probe file of the seed 12345. The unit tests
  check all its point values and the volume values at two points, so `cargo test` checks the
  router without the reference worlds.
- Not ported: the types that the overworld does not use (`end_outer_islands`,
  `distance_to_point`, `pow`, the round types, `sqrt`, `reciprocal`, `log`, `sign`, and the
  `repeat` and `mirrored_repeat` tilings). The nether needs none of them. The End generator
  (`end.rs`) is still hand-written code.
- The volume path makes a new buffer for each node of the tree. This is correct but slow. O8
  handles the speed.

### O3. Climate and biomes

1. Port `Climate.Parameter`, `Climate.ParameterPoint`, the `TargetPoint` quantization, and the
   `Climate.RTree` search. Port the search exactly. Its result at a tie depends on the order
   of the tree nodes, so a plain nearest search can give a different biome.
2. Port `OverworldBiomeBuilder` (with `sulfur_caves`, `pale_garden`, and `dappled_forest`)
   and make the parameter list of the preset `minecraft:overworld`.
3. `OverworldBiomeSource`: sample the router at each 4 x 4 x 4 cell (the quart position, not
   the zoomed `BiomeManager` position), and fill the chunk biomes.

Verify: a Java dump of the parameter list matches the Rust list. The biome stage of O0 and the
finished chunks are both 100% on `biomes`.

Done when: `biomes` is 100% for the three seeds in all the overworld areas.

Status: done.

- `worldgen::climate` ports `Climate`: `Parameter`, `ParameterPoint` (with `fitness`), the
  quantization in `float` (`TargetPoint`), `RTree`, and `ParameterList`. The tree is built as
  vanilla builds it: the stable sorts of the child list for each parameter, the bucket cost, and
  the sort of the buckets by the absolute middle. The search keeps the result of the last search
  (`lastResult`), because it decides the result at a tie. Ties occur: for example, `lush_caves`
  and `dripstone_caves` overlap. Vanilla keeps one last result for each thread, so the server
  itself can give different biomes at these cells. `OverworldBiomeSource` keeps one last result,
  as one vanilla worker thread does.
- `worldgen::overworld_biomes` ports `OverworldBiomeBuilder` (7594 entries, 56 biomes). 26.3
  has these changes from 1.21: `dappled_forest` is the middle biome variant of the second
  temperature at the lowest humidity, `sulfur_caves` is an underground biome (continentalness
  coast to inland, erosion 5 to 6, weirdness -1.1 to -0.85), and in `addLowSlice` the coast at
  erosion 5 takes the shattered coast biome (it was the beach). The Java dump of the list found
  the last change.
- `OverworldBiomeSource` makes the chunk biomes as `ChunkGenerator.doCreateBiomes` does in 26.3:
  it samples the six climate functions with the volume path (a `DensityVolume` of 4 x 96 x 4
  quarts with a step of 4 blocks) in one caching context, and searches each cell in the order of
  `LevelChunkSection.fillBiomesFromNoise` (each section from the bottom, then X, Y, Z). It also
  has the point path (`sample`, `biome_at`) for O8 (the spawn search).
- `OverworldGenerator` (in `worldgen::overworld`) has the vanilla biomes on the flat layers of
  `flat_vanilla_generator`. `compare --generator vanilla` uses it for the overworld.
  `vanilla_generator` does not use it yet (O8).
- `Vectors.java` prints `biomeparams` (the size and an FNV-1a hash of the list) and `climate`
  (the results of 3000 searches in sequence, one third of them in the overlap of `lush_caves`
  and `dripstone_caves`). The Rust list has the same hash, and all 3000 results are the same.
  Some of these results are not the first entry with the lowest fitness, so a brute force search
  would not be correct.
- `testdata/biomes_26.3_12345.txt` has the biomes stage of the center chunk of each overworld
  area for the seed 12345. The unit test checks these 13 chunks (20 biomes, also
  `sulfur_caves`, `deep_dark`, `lush_caves`, and `dripstone_caves`).
- `compare --generator vanilla`: `biomes` (finished chunks), `stage reference check: biomes`, and
  `biomes stage: biomes` are 100% (204,288 of 204,288 cells) for each of the three seeds, in all
  133 overworld chunks.
- The `large_biomes` and `amplified` presets use the same list with the router of their preset
  (`OverworldBiomeSource::new` with their `OverworldNoise`). They are not checked against
  vanilla. `getDebugString*` is not ported.

### O4. Base terrain (the noise fill)

1. Port `NoiseChunk`: the 4 x 8 x 4 cells, the corner densities, and the trilinear
   interpolation of each `interpolated` function in the vanilla order. Reuse the cell code of
   `EndNoise::chunk_densities` where possible.
2. A block with a density above 0 is stone. A block at or below the sea level with no density
   is water, and the other blocks are air. This is the simple fluid picker. Aquifers come in
   O5.
3. Add `OverworldGenerator` as a `ChunkGenerator` with the biomes and the terrain shape only.
   Add `surface_y` from the heightmap of the generated column.

Verify: the `terrain shape` of the noise stage above Y 0. Below Y 0 most differences are
aquifers. Record both values.

Done when: the shape above the aquifer range matches the noise stage reference at 100%, and
each other difference is an aquifer cell.

Status: done.

- `OverworldGenerator` (in `worldgen::overworld`) is now a `ChunkGenerator` with the vanilla
  biomes and the noise fill. `fill_noise` ports `NoiseBasedChunkGenerator.doFill`: one volume of
  16 x 384 x 16 blocks (`chunkVolume`, clamped to the dimension) of the `final_density` volume
  path in one caching context, as the `NoiseChunk` of 26.3 does. In 26.3 the `NoiseChunk` has no
  cell loop of its own: the `interpolated` sampler of O2 fills the cells (the corners, then
  `fillCell`), so no code of `EndNoise::chunk_densities` was necessary. The blocks are set in the
  order Z, X, then Y from the top, and air is not set.
- `substance` ports `Aquifer.createDisabled` with the global fluid picker of the noise settings:
  a density above 0 is stone, below Y -54 lava, below Y 63 water, and else air.
  `surface_y` is the Y above the highest block that is not air in the noise fill of the column.
- The plan asked for the shape "above the aquifer range". The aquifer has no fixed range: it
  samples up to `skipSamplingAboveY`, which comes from the surface level of each chunk. Thus
  `compare` now puts each block of the noise stage in one group, from the bytecode of
  `NoiseBasedAquifer.computeSubstance`: a density above 0 always gives the default block, and the
  global picker gives lava below Y -54. Only the other blocks go to the aquifer. The new rows are
  `noise stage: solid blocks of the candidate`, `noise stage: below the lava level`,
  `noise stage: aquifer blocks`, and `noise stage: terrain shape at Y 0 and above`.
- `compare --generator vanilla`, noise stage, 133 chunks for each seed:

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | solid blocks of the candidate | 100% (4,207,439) | 100% (4,163,804) | 100% (3,910,475) |
  | below the lava level | 100% (597) | 100% (543) | 100% (3,972) |
  | aquifer blocks | 98.35% | 98.89% | 95.06% |
  | terrain shape | 98.89% | 99.24% | 96.54% |
  | terrain shape at Y 0 and above | 99.64% | 99.56% | 98.06% |
  | block states | 98.88% | 99.24% | 96.54% |

  Each difference is in the group `aquifer blocks`: air where vanilla has water (the air caves
  below the sea level), and barrier stone or fluid levels of the aquifer. No block that the Rust
  fill makes stone is different. The opposite case (a vanilla stone with a Rust density at or
  below 0) is in the aquifer group too, because a barrier gives this result. The 540 router
  probes of O2 match by bits, so these blocks are most probably barriers. O5 checks this, because
  with the aquifer the group must be 100%.
- The finished chunks now have terrain shape 95.5 to 98.1% and block states 75.4 to 76.9% (the
  surface rules, the carvers, and the features are not done).
- `testdata/noise_26.3_12345.txt` has the noise stage of the 13 center chunks for the seed 12345.
  The unit test checks that the solid blocks and the blocks below the lava level are exact. In
  release mode, the fill of one chunk takes approximately 4.4 ms on one thread (20 chunks in a
  row, with the new volume buffers of O2 for each node). O8 measures it with a benchmark.
- O5 needs: the fluid picker of the aquifer in place of `substance`, and the postprocessing list.

### O5. Aquifers

1. Port `Aquifer.NoiseBasedAquifer`: the grid of aquifer centers (16 x 12 x 16), the
   positional random `minecraft:aquifer`, the fluid level from `fluid_level_floodedness`,
   `fluid_level_spread`, and `lava`, the barrier noise, and the `exclusion` function.
2. Use `preliminary_surface_level` from O2 for the surface level of each aquifer cell.
3. Lava below Y -54 and the `default_fluid` rules.
4. Keep the fluid updates that vanilla schedules (`markPosForPostprocessing`) as a list in
   the chunk, but do not run them yet. Record this in the status.

Verify: the noise stage `block states` (stone, water, lava, air) and `terrain shape`.

Done when: the noise stage reference matches at 100% for the three seeds.

Status: done.

- `worldgen::aquifer` ports `Aquifer.FluidStatus`, the global fluid picker of
  `NoiseBasedChunkGenerator.createFluidPicker` (`FluidPicker`: lava at level -54 below
  `min(-54, sea_level)`, else the default fluid at the sea level), `Aquifer.createDisabled`, and
  `Aquifer.NoiseBasedAquifer` from the bytecode of 26.3: the grid of aquifer centers, the four
  nearest centers (a tie puts the new center first), `similarity`, `calculatePressure` with the
  barrier noise sampled once for each block, `computeFluid` with the 13 surface samples,
  `computeSurfaceLevel`, `computeRandomizedFluidSurfaceLevel`, and `computeFluidType`. The math
  is in `double` with the `float` values of the density functions, as in vanilla (for example the
  spread noise is multiplied by `10.0f` in `float`). The fluid level of an aquifer without fluid is
  `DimensionType.WAY_BELOW_MIN_Y` (-32512).
- `AquiferSamplers` compiles the six functions of `Aquifer.Config` with the compiler of the router
  (so equal cache inputs share their cache) and makes the positional random `minecraft:aquifer`.
- 26.3 has a surface level cache in the aquifer: the constructor samples the surface level
  function (`preliminary_surface_level`) with the volume path, at each quart position of the grid
  area (a volume with a step of 4 blocks), keeps the floor of each value, and computes
  `skipSamplingAboveY` from the highest. Other positions use the point path. Thus the order of the
  calls changes float bits. `fill_noise` now uses one caching context for the whole chunk, in the
  vanilla order: it makes the aquifer, then samples the `final_density` volume, then calls the
  aquifer for each block (Z, X, then Y from the top).
- `fill_noise` returns the list of the fluids that vanilla marks for postprocessing
  (`markPosForPostProcessing` when `shouldScheduleFluidUpdate` is true and the block has a
  fluid), as `PostProcessPos`. The fluid updates do not run. The `Chunk` of the engine has no
  postprocessing list, so `generate` does not keep it yet (16.3 needs it). The list is not
  checked against vanilla: StageDump does not write the postprocessing of the chunk.
- `surface_y` now fills the whole chunk and reads the column, because the aquifer of a block
  depends on the caching context of the chunk.
- `compare --generator vanilla`, noise stage, 133 chunks for each seed (13,074,432 blocks):

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | block states | 100% | 100% | 100% |
  | terrain shape | 100% | 100% | 100% |
  | aquifer blocks | 100% (8,854,102) | 100% (8,902,727) | 100% (9,147,507) |
  | the four heightmaps | 100% | 100% | 100% |

  This confirms the note of O4: each difference of O4 was an aquifer block.
- The finished worlds now have the 81 chunks of the new areas (`generate` was run again), so
  `compare` has 133 finished chunks for each seed with no skips. Finished chunks: terrain shape
  98.50%, 98.77%, and 98.83%, block states 77.82%, 77.58%, and 78.72% (the surface rules, the
  carvers, and the features are not done).
- The unit test `the_noise_fill_matches_vanilla` checks that the noise fill of the 13 center
  chunks of the seed 12345 (`testdata/noise_26.3_12345.txt`) is the same in each block.

### O6. Surface rules

1. Port the `SurfaceRules` rule and condition types that the data uses: `sequence`,
   `condition`, `block`, `biome`, `noise_threshold`, `vertical_gradient` (with its positional
   random), `y_above`, `water`, `stone_depth`, `steep`, `hole`, `not`,
   `above_preliminary_surface`, `bandlands`, and `ore_vein`.
2. Port `SurfaceSystem`: the surface depth and the secondary depth noises, the clay bands of
   the badlands, the eroded badlands pillars, the frozen ocean icebergs, and the order of the
   context updates for each block.
3. Port `SurfaceRuleData.overworld` as code, including `sulfur_cave_bands` and the two ore vein
   rules (`iron_ore_vein`, `copper_ore_vein`, with the vein functions of the router).
4. Add the serialization of the rules for `check-data`.

Verify: `check-data` for `material_rule` and `material_condition`. The surface stage reference
on `block states`. The four heightmaps of the surface stage.

Done when: the surface stage reference matches at 100%. Do the bedrock, the deepslate
gradient, and the ore veins before the biome surfaces, because they occur in each chunk.

### O7. Carvers

1. Port `CaveWorldCarver` and `CanyonWorldCarver`, with the configured carvers `cave`,
   `cave_extra_underground`, and `canyon` from the data pack.
2. Port the carver loop of `applyCarvers`: each chunk in a radius of 8 chunks starts carvers
   with the carver random (`GenerationSeeds::carver`), in the order of the biome list. This
   loop needs the biomes of the neighbor chunks, but not their blocks.
3. Carve with the aquifer (water and lava in carved space), and replace the surface block
   under a carved block (the `top material` rule).
4. Keep the carving mask, because features in 16.3 use it.

Verify: the carvers stage reference on `block states`, and the finished chunks below the
surface.

Done when: the carvers stage reference matches at 100%.

### O8. Integration and speed

1. Use `OverworldGenerator` in `vanilla_generator` and `has_vanilla_terrain` for the Overworld.
   Remove the TODO there.
2. Find the world spawn with the `spawn_target` parameters, as vanilla does, so the spawn of a
   new world is the same as in vanilla.
3. Use the cache markers of O2 for speed: compute `flat_cache` and `cache_2d` once for each
   column, `cache_once` once for each block, and fill the `interpolated` corners for each cell.
   The values must not change. Run the stage checks after each change.
4. Measure the time to make one chunk in release mode with a benchmark. Record it. Milestone
   16.4 moves generation to worker threads, so it is not necessary to make it fast enough for
   the game loop here. Record the tick time with the current loop, so 16.4 has a baseline.
5. Update the `world_generation` example, `examples/README.md`, the module documents, and the
   status of 16.2 in PLAN2.md with the final reference results, as for the End.

Done when: `compare --generator vanilla` shows 100% for the overworld biomes and for each
stage reference. For the finished chunks, each remaining difference is a feature or a structure
(16.3). Explain this with a check, as for the End (for example, each different block is a block
that a feature places, or is in a chunk with a structure start).

## After the Overworld

- The nether uses the same tree, noises, surface rules, and carvers. It adds
  `MultiNoiseBiomeSource` with the `nether` parameter list (in the data pack), the lava sea at
  Y 32, the `nether_cave` carver, and the nether noise settings (`legacy_random_source: true`).
- The amplified and large biomes presets are parameters of O2 and O3. Add them when a world
  preset setting needs them.
- 16.3 needs from this work: the carving mask, the biome lookup, the heightmaps after each
  stage, the beardifier input, and the postprocessing list of O5.

## Risks

- `float` order. Since 26.1 the density functions calculate in `float`. A different operation
  order changes the last bit and moves blocks at the edges. Port from the bytecode, not from a
  decompiler alone, and check each part with probes by bits.
- The RTree. A plain nearest search gives different biomes at ties. Port the vanilla search.
- New 26.x code: `find_top_surface`, `gradient`, the ore vein rule, and the sulfur caves are
  not in old ports from other projects. Do not copy old ports without a check.
- Speed. A direct port without caches can be 10 to 50 times slower than vanilla. O8 handles
  this, but do not add caches before the values are correct.
- Structures. The beardifier is 0 here. Chunks near villages, trial chambers, and ancient
  cities will differ until 16.3. The report must show these chunks, so the difference is not
  hidden.
