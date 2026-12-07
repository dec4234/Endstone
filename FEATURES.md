# Nether world generation

Port seeded Nether generation for Minecraft Java Edition 26.3. The current
`vanilla_generator` falls back to flat layers for the Nether. Replace that
fallback once the Nether generator passes the stage and integration checks
below. Use the pinned 26.3 server jar and its extracted data pack as the
reference. Reuse the Overworld's stage pipeline and the End's integration
with structures, features, and the generator factory.

## 1. Extend the reference tools

- [x] Capture a baseline with `worldgen_reference compare --generator vanilla
  --dimension the_nether`. Keep the three existing seeds and two Nether areas
  per seed. Add targeted areas from vanilla biome and structure searches so
  the suite covers all five biomes, biome transitions, lava shores, and all
  four Nether structures. Include negative coordinates and neighboring
  chunks around each structure.
- [x] Extend the existing Java stage dumper, Rust probe comparison, and
  `StageReference` handling to record Nether biomes, noise, surface, and
  carvers separately from the Overworld. Add probes for climate and final
  density at cell boundaries, around Y 31–32, and around Y 127–128. Compare
  structure-free terrain independently, then add a case with fossil terrain
  adaptation.
- [x] Extend `StructureDump.java` and its comparison to the Nether. Add
  Nether noise settings, density functions, material rules, carver data, and
  biome feature lists to `check-data`; reuse its existing checks for structure
  sets, biome tags, template pools, and processors. Verify the heightmap rules
  against saved vanilla chunks before using candidate heightmaps as a gate.
  [Reference testbed](tools/testbeds/worldgen_reference.rs) · [Comparison code](crates/scaffolding-vanilla/src/worldgen/reference.rs)

The original flat Nether baseline used 18 chunks per seed. The candidate matched
0% of the saved columns in each of the four heightmaps. The heightmap rules
reconstructed every saved vanilla column.

| Seed | Biome cells matched | Block states matched |
| --- | ---: | ---: |
| `12345` | 50.00% | 69.12% |
| `-8712331004995642117` | 49.31% | 63.14% |
| `Scaffolding` | 100.00% | 68.16% |

The full baseline reports are in `target/worldgen-reference/26.3/nether-baseline/`.
The expanded suite has 100 Nether chunks per seed. All 307,200 saved heightmap
columns agreed with the rules, and all 297 point probes and 243 volume probes
matched by bits. The Java dump records a separate noise case for the seed
`12345` fossil at chunk `(-22, 6)`. The Nether material rule, cave carver,
and biome feature lists are pinned data-pack fixtures for later generator stages.

## 2. Add the biome source and noise fill

- [x] Read the five climate parameter points and their order from the vanilla
  Nether preset. Use `GenerationSeeds`, the legacy Nether temperature and
  vegetation samplers already in `noises.rs`, and `climate::ParameterList`.
  Fill the whole dimension's quart-biome grid, including above the roof.
  Reuse `BiomeZoom` for block-level queries and check biome IDs, boundary
  choices, and zoomed lookups against vanilla.
- [x] Define the Nether router using the existing density tree and volume
  sampler. Port the Nether `old_blended_noise` settings and vertical slides
  in data-pack order, with 4 × 8 × 4 interpolation cells and the beardifier
  added after squeeze. Reuse the sampler for chunk fills and the base columns
  needed by structures. Compare both paths with vanilla at the same coordinates.
- [x] Keep the noise range at Y 0–127 and the dimension's storage range at
  Y 0–255. Use netherrack for positive density and the existing disabled
  aquifer and lava picker for the rest, with sea level 32. Expose the Nether
  noise stage through the same comparison entry point as the Overworld.
  Verify the lava cutoff, untouched space above the roof, and matching
  heightmaps and block states for the noise stage.
  [Seeded noises](crates/scaffolding-vanilla/src/worldgen/noises.rs) · [Density sampler](crates/scaffolding-vanilla/src/worldgen/sampler.rs) · [Overworld generator](crates/scaffolding-vanilla/src/worldgen/overworld.rs)

`worldgen_reference compare --generator vanilla --dimension the_nether`
matched all 307,200 biome cells, 19,660,800 noise-stage block states, and
307,200 heightmap columns across the three seeds. It also matched all 1,800
base columns, 64,800 zoomed biome samples, and the quantized climate
boundary choices. The fossil fixture now uses the 24-block expansion
that vanilla applies to the piece bounds, and all 302 changed blocks
matched. The comparison covers the Nether through noise fill.

## 3. Port surface rules and carving

- [x] Add `minecraft:nether` to `material` and give `MaterialSystem` a
  Nether configuration. Reuse the rule compiler, noise thresholds, biome
  zoom, column scan, and height tracking. Feed it the 128-block generation
  range for vertical anchors. Match the ordered roof and floor bedrock
  rules, shore materials, biome-specific floors and ceilings, and lava
  placements. Keep Overworld-specific surface extensions scoped to their
  existing configuration.
- [x] Add the 26.3 `minecraft:nether_cave` configuration to the shared cave
  carver. Reuse neighbor seeding, tunnel and room geometry, and the carving
  mask. Follow 26.3's mask application for the Nether, including protected
  blocks, lava versus air, heightmap refresh, and fluid postprocessing
  marks. Compare the surface and carved chunks separately, including
  bedrock, lava pockets, and tunnels crossing chunk boundaries.
  [Material rules](crates/scaffolding-vanilla/src/worldgen/material.rs) · [Surface system](crates/scaffolding-vanilla/src/worldgen/surface.rs) · [Carvers](crates/scaffolding-vanilla/src/worldgen/carver.rs)

The surface and carvers stages matched vanilla in all 300 Nether chunks of the
three seeds: 19,660,800 block states and 307,200 heightmap columns for each stage.
In 26.3, `nether_cave` is a `minecraft:cave` carver with its own configuration.
The mask step skips the `uncarvable` tag (bedrock only) and uses the disabled
aquifer: lava below Y 32 and air above it. The disabled aquifer schedules no
fluid updates, so only the lava of the surface rule is marked for
postprocessing. The mask covers Y 1–120 of the 128-block generation range. In
the seed `12345`, the carvers changed 251,611 blocks. `check-data` now compares
the Rust Nether rule and carver with the data pack, and a unit test checks six
of these chunks.

## 4. Generate structure starts, references, and pieces

- [x] Wire up `StructureSource` and `StructureState` using the Nether
  biomes, base heights, and base columns. Reuse the existing structure
  definitions and placement sets. Compare start attempts and references,
  including weighted fortress/bastion selection and fallback after a biome
  rejection in the shared `nether_complexes` set.
- [x] Implement Nether fossil starts and template pieces. Reuse the
  template loader and `Beardifier` for the `beard_thin` terrain adjustment.
  Use noise-only columns for site selection and pass the resulting
  structure influence into chunk noise fill. Compare fossil positions,
  boxes, and the affected terrain before decoration.
- [x] Generate bastions using the existing jigsaw assembler, bundled
  templates, and bastion pools and processors. Verify assembly and block
  placement for bridge, hoglin stable, housing units, and treasure room
  variants, including loot, spawners, and any template entities.
- [x] Exercise the existing ruined portal start and piece path with the
  Nether setup. Fill any gaps in vertical placement, blackstone replacement,
  lava handling, and chest loot using the shared portal and processor code.
- [x] Port the fortress's procedural piece selection and placement. Reuse
  piece bounds, transforms, clipping, and region writes from existing
  structures. Check the piece graph and placement before comparing bridge
  supports, chests, blaze spawners, and postprocessing across chunk edges.
  [Structure starts](crates/scaffolding-vanilla/src/worldgen/structure/start.rs) · [Jigsaw assembler](crates/scaffolding-vanilla/src/worldgen/structure/jigsaw.rs) · [Terrain adaptation](crates/scaffolding-vanilla/src/worldgen/structure/beardifier.rs)
  · [Fortress pieces](crates/scaffolding-vanilla/src/worldgen/structure/fortress.rs) · [Nether generator](crates/scaffolding-vanilla/src/worldgen/nether.rs)

The structure tries, starts, and start boxes matched the vanilla structure dump
in all three seeds (37,249 chunks for each seed): 28,704 tries and 2,919 starts
in total, with 79 bastions, 80 fortresses, 68 ruined portals, and 2,692 fossils.
The references matched in all compared chunks. The fossil noise fill with the
beardifier of the candidate's own starts matched the vanilla noise stage (302
changed blocks). Vanilla's `RTree` keeps the last biome of each thread, and that
biome decides an exact tie of two biomes. One fossil start in the seed `12345`
had such a tie, so the structure biome check now keeps the last result of the
thread too.

The Nether has no features yet, so the comparison checks the blocks in the piece
boxes of the finished vanilla chunks and explains each difference. A difference
is explained if vanilla has a block of a Nether feature, nylium that a random
tick turned into netherrack, or a fence that connects to a feature block. Two
reference areas in the seed `12345` cover the treasure room and the hoglin stable
bastions, so the areas cover all four bastion types. Of 251,385 blocks, 1,456
differ, and all of them are explained. The block entity types, the 18 chest
loot tables with their seeds, and the blaze spawners matched. The reference
server ticked the chunks, so the mobs moved. Over the full box of each bastion,
the hoglins and the piglin brutes matched. The piglins matched in three
bastions, and the bridge bastion had one more piglin than vanilla. No fortress
chest is in a reference area yet. A unit test checks the boxes of two fortresses.

## 5. Add decoration and generation postprocessing

- [x] Register the exact ordered placed-feature lists for all five biomes
  and run them through `FeatureStage`, the feature sorter, and the existing
  placement modifiers. Compare the lists and step membership with the
  data pack before debugging decoration. Feature indices affect the
  random seed of later features in the same step. Preserve vanilla's
  structure placement order within each decoration step.
- [x] Reuse ore and scattered-ore placement, springs, state providers,
  block predicates, and simple patches. Cover quartz, Nether gold, ancient
  debris, magma, rock deposits, fire, mushrooms, and lava springs first.
  Add Nether-specific algorithms where needed for glowstone, basalt
  pillars and columns, deltas and blobs, huge fungi, forest vegetation,
  sprouts, and twisting and weeping vines. Compare each new algorithm
  against the Java reference on a controlled terrain fixture, checking
  both the blocks placed and random draw order.
- [x] Reuse `TerrainSource`, the neighboring chunk region, and generation
  postprocessing. Verify lava updates and plant and structure shape
  updates using Nether rules. Compare decorated chunks before and after
  generation postprocessing where needed to distinguish generation
  differences from subsequent vanilla ticks.
  [Feature pipeline](crates/scaffolding-vanilla/src/worldgen/feature/mod.rs) · [Postprocessing](crates/scaffolding-vanilla/src/worldgen/feature/postprocess.rs)
  · [Nether features](crates/scaffolding-vanilla/src/worldgen/feature/nether.rs) · [Basalt features](crates/scaffolding-vanilla/src/worldgen/feature/basalt.rs)
  · [Huge fungi](crates/scaffolding-vanilla/src/worldgen/feature/fungus.rs) · [Feature dump](crates/scaffolding-vanilla/src/worldgen/testdata/FeatureDump.java)

`features.py` now also writes the Nether placed features and the biome lists
(`nether.rs`). `check-data` compares the feature lists of the Nether biomes with
the data pack, and they match. `FeatureDump.java` runs the vanilla features on a
fixed test terrain with a vanilla Nether generator. It writes the feature order
of each step, and for each new feature and each of six seeds the result, the
changed blocks, and the next random int. The Rust features give the same 60
results, and the order of the 10 steps is the same. The new features are
`delta_feature`, `replace_blobs`, the stepped column clusters of the basalt
columns, the single block pillars of the basalt pillar and the vines,
`patchy_square`, `neighbor_spread` (glowstone), and `huge_fungus`, with the
`count_on_every_layer` placement and the `height_range` predicate. A full cube
block now survives on any block, and a mushroom in a dimension with no skylight
survives on a solid block, as in vanilla.

The comparison of the finished Nether chunks explains each different block. The
features of neighbor chunks overlap, and a feature reads the blocks of the
features before it. `count_on_every_layer` counts the floors from the top, so a
hat of a neighbor fungus moves the fungi below it. The reference server
decorates the chunks on several threads, and for the light of the areas it also
decorates the three rings of chunks around them, so its order is not known. The
testbed generates the chunks again with other orders: shuffles, sweeps across
the areas, and the orders of the requests. A difference is explained if one of
these orders gives the vanilla block, or if a vanilla tick explains it: flowing
lava from a spring or a lake, covered nylium that turned into netherrack, or a
vine that grew. The postprocessing runs in the candidate before the comparison,
and no difference needed a comparison before and after the postprocessing.

| Seed | Different blocks | Explained | Decoration order | Lava flow | Nylium tick | Vine growth |
|---|---:|---:|---:|---:|---:|---:|
| `12345` | 28,314 | 99.72% | 27,103 | 955 | 172 | 6 |
| `1808671882` | 46,265 | 99.60% | 45,788 | 282 | 10 | 1 |
| `-8712331004995642117` | 10,151 | 97.73% | 9,547 | 215 | 108 | 51 |

The orders cannot give all the orders of the reference server, so the
comparison fails only below 97% of explained differences. Most of the rest are
fungi in other places, as with the decoration order. In the structure pieces, 1
of 72 differences is not explained: a red mushroom that vanilla does not have.
The block entities matched in all three seeds. The overworld rows of all three
seeds are the same as before the change.

## 6. Enable the generator and verify the full path

- [x] Add `NetherGenerator` to `vanilla_generator_with_templates` and mark
  the Nether as vanilla terrain through `has_vanilla_terrain`. Use the
  existing seeded `VanillaPlugin::open` path, template overrides, and chunk
  workers. Keep the explicit flat generator available. Exercise generation
  of missing chunks and loading of existing chunks through Anvil's
  `DIM-1` path, including a save and reopen of generated structure data.
- [x] Connect Nether biome and structure lookups through the same
  `ChunkGenerator` methods as the other dimensions. Verify `/locate` and
  entry into a fresh Nether through the `world_generation` example. Give
  the example's dimension transfer a usable arrival position inside the
  generated Nether and keep `ExampleTools` registered.
- [x] Run the commands below. Require exact biome, noise, surface, and
  carver comparisons on the stage fixtures and matching starts, references,
  and piece bounds in the structure fixtures. Compare finished block
  states, all four saved heightmaps, loot tables, spawners, and
  structure-generated entities in the targeted areas. Repeat with a fixed
  chunk order, then compare reversed order and worker counts using the
  existing benchmark. Investigate unexplained differences and record
  confirmed differences from later ticks or overlapping decorations.
  [Generator factory](crates/scaffolding-vanilla/src/lib.rs) · [World generation example](examples/world_generation.rs)

```sh
cargo run --release -p scaffolding-testbeds --bin worldgen_reference -- check-data
cargo run --release -p scaffolding-testbeds --bin worldgen_reference -- stages
cargo run --release -p scaffolding-testbeds --bin worldgen_reference -- compare --generator vanilla --dimension the_nether
cargo run --release -p scaffolding-testbeds --bin worldgen_reference -- compare --generator vanilla
cargo test --workspace
```

`vanilla_generator_with_templates` gives the Nether `NetherGenerator`, and
`has_vanilla_terrain` is true for it. The 26.3 level layout keeps the Nether
regions in `dimensions/minecraft/the_nether/region`, not in `DIM-1`, so the test
uses that folder. A unit test opens a level with the seed `12345` through
`VanillaPlugin::open`. It generates the fortress chunk `(6, -32)`, saves it, and
opens the level again. The chunk then comes from the region file with the same
blocks and block entities, and `/locate` with the loader finds the same
fortress. Another unit test finds each of the four Nether structures with
`locate_structure`. The `world_generation` example sends a player to the
generator's arrival position, the first place to stand near 0, 0 (`11, 81, 0`
for the seed `Scaffolding`).

`check-data` and `stages` passed. In the three seeds, the Nether biomes, the
noise, surface, and carvers stages, the four heightmaps of the finished chunks,
the structure tries, starts, start boxes, and references, the block entity
types, loot tables, and spawners matched. Of the different blocks in the
finished chunks, 99.7%, 97.7%, and 99.6% are explained, as in step 5. The one
unexplained block in the structure pieces is the red mushroom of step 5 at
`-294, 53, 261` of the seed `Scaffolding`. The mobs of the reference server moved
during the ticks, so the entity positions do not match. The overworld and End
rows did not change.

`bench --seed Scaffolding` now measures the Nether after the overworld
(`--dimension` selects one). The times for one chunk on one thread:

| Dimension | Biomes | Noise | Surface | Carvers | Finished | Finished, 4 workers |
|---|---:|---:|---:|---:|---:|---:|
| Overworld | 0.29 ms | 4.36 ms | 8.20 ms | 8.36 ms | 28.92 ms | 12.17 ms |
| Nether | 0.05 ms | 1.38 ms | 3.66 ms | 3.77 ms | 10.53 ms | 4.49 ms |

The stages of the Nether are the same in each order. With the reverse order,
133 blocks in 28 of the 64 Nether chunks are different (127 with 4 workers),
and no block entity or generated entity is different. These are the
overlapping decorations of step 5.

Run the workspace tests with `../ironcraft/sandstone` available. When adding
reference areas, regenerate the saved vanilla chunks with the existing
`generate` command after accepting the Minecraft EULA. Extend the existing
`bench` command to select the Nether and report per-stage and finished-chunk
costs alongside the Overworld baseline.
