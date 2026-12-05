# Features and structures (milestone 16.3)

This plan breaks milestone 16.3 in [PLAN2.md](PLAN2.md) into smaller milestones for the
Overworld and the End. The nether is not part of this plan. It follows the method of
[OVERWORLD.md](OVERWORLD.md):

1. Port the vanilla 26.3 code with the same random calls and the same order.
2. Write the features as Rust code. Use the vanilla data pack only to check them.
3. Verify each part against the finished vanilla chunks (`worldgen_reference compare`).
4. Record the results in the status of each milestone. Explain each remaining difference.

## Facts from the 26.3 code

- `ChunkStatus.FEATURES` needs the `TERRAIN` status (noise, surface, and carvers) in a radius of
  1 chunk, and it writes in a radius of 1 (`blockStateWriteRadius(1)`). `LIGHT` needs
  `INITIALIZE_LIGHT` (after `FEATURES`) in a radius of 1. Thus a chunk is finished only when it
  and its 8 neighbors are decorated, and no feature changes it after that.
- `applyBiomeDecoration` takes the biomes of all sections of the 3 x 3 chunks. For each step
  (11 steps), it places the structures of the step, then each placed feature of these biomes in
  the order of `FeatureSorter`. The random is a Xoroshiro `WorldgenRandom` with
  `setDecorationSeed` and then `setFeatureSeed(decorationSeed, index, step)`. The index of a
  feature is its place in the sorted list of its step, so a correct sort is necessary for each
  feature seed.
- `FeatureSorter.buildFeaturesPerStep` sorts the features of all possible biomes of the biome
  source in the order of `possibleBiomes` (a depth first search over the order of each biome's
  list).
- `FeaturePlacer` (new in 26.x) applies the placement modifiers depth first with a stack.
  `BiomeFilter` takes the zoomed biome at the position (`BiomeManager`), and checks that the
  biome has the placed feature in any step.
- Since 26.1, `Feature` is an interface with records, and the configured feature is the feature
  itself. `random_patch` is gone: a patch is a placed `simple_block` with `count`, `offset`, and
  `block_predicate_filter`. New types: `fallen_tree`, `speleothem_cluster`, `block_pile`,
  `random_neighbor_spread`, `end_platform`, and others.
- A `ProtoChunk` updates the heightmaps of its persisted status. After `TERRAIN`, these are the
  four final heightmaps. So during the features, `WORLD_SURFACE_WG` and `OCEAN_FLOOR_WG` stay as
  the terrain left them, and the final heightmaps follow each block. A final heightmap is primed
  at the first read or write, and `Heightmap.update` keeps it equal to a new scan of the blocks.
- Structure templates (end cities, villages, shipwrecks, and others) are NBT files in the server
  jar (`data/minecraft/structure/`, 1,511 files). They are data, not code.

## The decision about the decoration order

A feature of one chunk can write to its 8 neighbors. Vanilla decorates the chunks in the order of
its chunk loading, so the result of two overlapping features from different chunks depends on
this order. Endstone does the same: `FeatureStage` keeps the chunks after the terrain stage,
decorates each chunk once, and gives a chunk only when it and its 8 neighbors are decorated. It
decorates the neighbors of a requested chunk in a fixed order. Thus the same requests in the same
order give the same chunks. A different request order can change a block only where the features
of two chunks overlap, as in vanilla.

An order that gives the same chunks for each request order is possible (decorate in 9 classes of
chunks, so that two chunks of a class do not overlap), but the first chunk then needs the terrain
of approximately 35 x 35 chunks. This is too slow before milestone 16.4.

## The decision about the structure templates

Decision (changed): the build script of `endstone-vanilla` (`build.rs`) gets the 26.3 server
jar, checks its SHA-1, and puts all 1,511 templates in the binary. Thus a new checkout generates
the same world as vanilla with no manual step, and the repository has no templates (they are
Mojang data, see [NOTICE.md](NOTICE.md)). Pumpkin uses the same method for its vanilla data.

- The jar comes from `ENDSTONE_SERVER_JAR`, or else from `target/worldgen-reference/26.3/` of
  `worldgen_reference fetch`, or else from a download with `curl`. The first build with no
  local jar needs the network (approximately 60 MB). The build output keeps only the templates.
- `ENDSTONE_SKIP_TEMPLATES=1` builds with no templates (no network). Then the structures with
  templates do not generate.
- `StructureTemplates::vanilla` reads the templates, and the Overworld and End generators use
  them by default. A server can still use other templates (`StructureTemplates::from_jar`,
  `from_folder`, or `None` for no template structures).

The first decision read the templates from a jar path at run time. The second decision committed
the templates as a zip file. The build script replaced both.

## Milestones

### F0. The feature stage

1. `ProtoChunk` with the worldgen and the final heightmaps, and `Region` (the
   `WorldGenRegion` of a chunk and its 8 neighbors: blocks, heightmaps, and the zoomed biomes).
2. `FeatureStage`: the decoration of each chunk (`applyBiomeDecoration`) and a cache of the
   chunks that are not finished.
3. `FeatureSorter`, `FeaturePlacer`, the placement modifiers, and the value providers.
4. `compare --dimension <name>` checks one dimension.

Status: done.

- `worldgen::feature` has `ProtoChunk`, `Region`, `FeatureStage`, and the trait `TerrainSource`
  (the terrain chunk and the uncached noise biome of a generator). `worldgen::feature::sorter`
  ports `FeatureSorter`, and `worldgen::feature::placement` ports `FeaturePlacer` and the
  modifiers that the End uses (`biome`, `rarity_filter`, `in_square`, `heightmap`, `offset`,
  `count`, `height_range`, and `fixed_placement`).
- The cache keeps 1024 chunks (`FEATURE_CACHE_CHUNKS`) and removes the least recently used
  chunks first. When no chunk of the 3 x 3 area of a decorated chunk is in the cache, the stage
  forgets that the chunk was decorated, so an area that the player comes back to generates again
  as new chunks do. If the cache removed a chunk that is needed again while a cached chunk has
  features of its neighbors, the stage restores it: it decorates the decorated neighbors of the
  chunk again in a new cache and takes the chunk from there. (The first version removed finished
  chunks first and never forgot decorated chunks. After a long flight, each chunk of a return
  path was restored, at about 250 ms for each chunk, and the chunks stopped loading.) A unit test makes
  the End around the spikes with a cache of 25 chunks, in the opposite order, and gets the same
  chunks. This test found a bug in the first version (a removed chunk came back as plain
  terrain, with no spike).
- A `ProtoChunk` keeps `WORLD_SURFACE_WG` and `OCEAN_FLOOR_WG` from the terrain, and primes the
  four final heightmaps at the first read or write. `Region::set_block_raw` sets a block with no
  heightmap update, as the ores do (`LevelChunkSection.setBlockState`).
- `surface::zoom_biome` is the biome zoom of `BiomeManager` for any noise biome lookup. The
  surface stage and the feature stage use it.

### F1. The End features

The five features of the End biomes: `end_spike`, `end_gateway_return`, `chorus_plant`,
`end_island_decorated`, and `end_platform`.

Done when: the End reference chunks match at 100% on block states and heightmaps, except in
chunks with an end city.

Status: done.

- `worldgen::feature::end` ports `EndSpikeFeature` (the spike cache of the world seed, the iron
  bars of the guarded spikes, and the bedrock and fire of the crystal), `EndGatewayFeature`,
  `ChorusPlantFeature` with `ChorusFlowerBlock.generatePlant`, `EndIslandFeature`, and
  `EndPlatformFeature`, with their placed features and the feature lists of the five End biomes.
- `EndGenerator` now gives finished chunks through a `FeatureStage`. `terrain_chunk` gives the
  terrain only.
- The feature order of the End (`FeatureSorter`): step 0 `end_island_decorated`, step 4
  `end_gateway_return` then `end_spike`, step 9 `chorus_plant`, and step 10 `end_platform`.
- `compare --generator vanilla --dimension the_end`, 43 chunks for each seed: biomes, the four
  heightmaps, terrain shape, and block states are 100% (2,818,048 of 2,818,048 blocks) for the
  three seeds. The reference areas have no end city.
- F8 adds the end crystal entities and the exit of the return gateways (block entities).

### F2. Overworld feature lists and simple features

1. The feature lists of the 56 overworld biomes and the order of `possibleBiomes` of the
   overworld biome source, so that the sort gives each vanilla index. A feature that is not
   ported yet is in the lists with no placement, so that the indices are correct.
2. `OverworldGenerator` gives finished chunks through a `FeatureStage`.
3. The ores (`ore`, `scattered_ore`), `freeze_top_layer`, `disk`, `lake`, `spring_feature`,
   `block_blob`, `underwater_magma`, `blue_ice`, `iceberg`, and the placement modifiers that they
   use (`block_predicate_filter` with the block predicates, `surface_water_depth_filter`,
   `environment_scan`, `noise_threshold_count`, `noise_based_count`, and
   `surface_relative_threshold_filter`).
4. `check-data` compares the biome feature lists with the data pack.

Verify: the finished chunks, and a new report row that counts the different blocks by the block
of the vanilla chunk, so that the next features to port are visible.

Status: done.

- `feature::overworld` has the feature lists of the 56 overworld biomes and the 171 placed
  features. `testdata/features.py` writes it from the data pack: each placed feature that it can
  write in Rust (the feature, each modifier, and each provider), and `Feature::Unsupported` with
  no placement for the others. 46 of 171 are ported now. The order of the biomes for the sort is
  the order of the first entry of each biome in the parameter list (`possibleBiomes`).
- `check-data` matches all 61 biome feature lists and all 11 heightmap and feature block tags
  against the 26.3 data pack.
- `feature::ore` ports `OreFeature` and `ScatteredOreFeature`, with the rule tests `tag_match`,
  `block_match`, `height_match` (new in 26.x), `all_of`, `any_of`, and `not`
  (`feature::predicate`). `feature::simple` ports `SnowAndFreezeFeature` with `shouldFreeze`,
  `shouldSnow`, and the survival rule of snow layers. The remaining ports cover all five disks,
  both lava lakes, all three springs, forest boulders, underwater magma, blue ice, and both
  icebergs. Disks and lakes use constant or rule-based state providers. F8 adds the postprocessing
  marks of disks and lakes and the fluid tick of springs.
- `feature::placement` ports all the modifiers of the overworld placed features:
  `block_predicate_filter`, `surface_water_depth_filter`, `surface_relative_threshold_filter`,
  `environment_scan`, `noise_threshold_count`, and `noise_based_count`, and the height providers
  `trapezoid`, `very_biased_to_bottom`, and `constant`. F2 uses the `solid` block predicate
  for the grass disk. Survival, replaceability, and sturdy-face predicates belong with the
  features that use them.
- `OverworldGenerator::generate` gives finished chunks through a `FeatureStage`. The `TerrainSource`
  of the overworld is the carvers stage.
- The finished-chunk report totals mismatches by vanilla block and shows the most common
  vanilla and Endstone block pairs. It also counts differences that the candidate kept from the
  carvers stage.
- `compare --generator vanilla`, overworld, 133 chunks for each seed:

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | block states | 99.03% | 99.39% | 99.21% |
  | different blocks | 127,274 | 79,511 | 103,083 |
  | different blocks, before the last 15 placements | 131,992 | 84,635 | 113,880 |
  | heightmap WORLD_SURFACE | 87.83% | 79.25% | 74.74% |
  | heightmap MOTION_BLOCKING_NO_LEAVES | 98.81% | 98.05% | 97.78% |

  The biomes and each stage reference stay at 100%. The End stays at 100%.
- The largest remaining groups for the seed 12345: air where Endstone has deepslate (39,059, the
  ancient city of the deep dark area), the lush cave blocks (moss, clay, cave vines), sculk, the
  geodes (calcite, smooth basalt, amethyst), trees, kelp and seagrass, and grass. The largest
  packed-ice differences for seed `-8712331004995642117` occur in the ice spikes area (F5).
  Finished chunks also include fluid and shape updates (F8, one pass only), and overlapping
  features can differ with decoration order.
- Some ore blocks still differ (for the seed 12345, 637 coal ore blocks where vanilla has stone,
  and 630 the other way). They are in two groups of chunks: the deep dark area (an ancient city)
  and the sulfur caves area. `ore_coal_lower` has `discard_chance_on_air_exposure` 0.5, so the
  number of random calls depends on the blocks around each ore block. One block that a structure
  or an earlier feature changed in vanilla thus changes all later blobs of the feature in that
  chunk. In the other chunks the ores are the same.
- Speed with ores and freezing (`bench`, seed 12345, release, one thread): a finished chunk
  took 20.2 ms in a square of 8 x 8 chunks (the terrain of 12 x 12 chunks and the decoration
  of 10 x 10 chunks), against
  8.3 ms for the terrain alone. The decoration with the ores is approximately 1 ms for each
  chunk. The join at view distance 10 is now 125.5 ms of generation work for each tick on average
  (257.8 ms at most, for the first tick), against 83 ms before. The spawn search with the chunk
  search takes 277 ms, because the spawn chunk needs the terrain of 5 x 5 chunks.

### F3. Vegetation

`simple_block` patches (grass, flowers, ferns, and other plants), `block_column` (sugar cane,
cactus), `bamboo`, `vines`, `multiface_growth` (glow lichen), `vegetation_patch`,
`waterlogged_vegetation_patch`, `root_system`, `random_selector`, `weighted_random_selector`,
`simple_random_selector`, `random_boolean_selector`, `sequence`, and the block state providers.

Status: implemented. Finished-chunk differences remain.

- `feature::vegetation` places simple blocks and double plants, block columns, bamboo, and vines.
  `feature::multiface` places and spreads glow lichen and sculk vein. `feature::vegetation_patch`
  places dry and waterlogged ground patches and runs root systems around successful child features.
- Selectors and sequences run their child features through the existing placement stack. The
  generated Rust definitions retain all 171 placed-feature keys and biome lists. Of those, 157
  have an implemented top-level feature and placement. Some contain unsupported children,
  including azalea trees, coral shapes and overlays, sculk patches, and sulfur spring templates.
  The root system places roots only when its child succeeds.
- The block-state providers cover constants, rules, weighted states, randomized integer properties,
  noise, dual noise, and threshold noise. The flower forest sampler matches four vanilla 26.3
  samples bit for bit. `check-data` matches 61 biome feature lists and 31 heightmap and feature
  block tags.
- `compare --generator vanilla`, 133 finished Overworld chunks per seed:

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | block states | 99.24% | 99.55% | 99.27% |
  | different blocks | 99,823 | 59,272 | 95,850 |
  | fewer different blocks than F2 | 27,451 | 20,239 | 7,233 |
  | heightmap WORLD_SURFACE | 89.93% | 87.19% | 76.31% |
  | heightmap MOTION_BLOCKING_NO_LEAVES | 98.81% | 98.05% | 97.78% |

  The Overworld biome, noise, surface, and carvers references still match at 100%. The 43 finished
  End chunks per seed still match at 100% on block states and heightmaps.
- The largest remaining groups include tree blocks, tree-generated podzol and leaf litter (F4),
  geodes, dripstone, sculk and ice spikes (F5), and changes from missing structure pieces (F7).
  Missing trees and structures change the heights and available ground for later vegetation.
  Pending fluid, shape, and block tick updates (F8) also affect the saved chunks.
- Some vegetation differences remain unisolated. For seed `12345`, the report has 1,429 vanilla
  moss blocks, 723 cave vine blocks, 215 kelp or seagrass blocks, and 365 short or tall grass
  blocks that differ. Overlapping patches can vary with decoration order. The patch implementation
  follows Java hash bucket order for vegetation draws and assumes ordinary list buckets.

### F4. Trees

`tree` with the trunk placers, foliage placers, root placers, and decorators, `fallen_tree`, the
huge mushrooms, and the tree selectors of each biome.

Status: implemented. Finished-chunk differences remain.

- `feature::tree` ports the 26.3 trunk and foliage placers used in the Overworld, including poplar,
  cherry, mangrove, and azalea. It checks clearance, places mangrove roots, runs the decorators,
  and updates leaf distances during decoration. Fallen trees place the stump and the horizontal
  log separately. Both huge mushrooms use their vanilla cap shapes and face properties.
- The generated definitions wire the tree and mushroom variants into their biome selectors and the
  lush cave root system. All 171 placed-feature keys retain their indices. `check-data` matches all
  61 biome feature lists and 41 heightmap and feature tags.
- An isolated 26.3 comparison on flat dirt matched the block states and the next random draw in
  all 57 cases across 19 configured features. The workspace regression test checks an oak whose
  leaf distance is written twice during decoration.
- `compare --generator vanilla`, 133 finished Overworld chunks per seed:

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | block states | 99.26% | 99.60% | 99.38% |
  | different blocks | 96,405 | 52,211 | 80,446 |
  | fewer different blocks than F3 | 3,418 | 7,061 | 15,404 |
  | heightmap WORLD_SURFACE | 96.24% | 98.07% | 97.32% |
  | heightmap MOTION_BLOCKING_NO_LEAVES | 99.48% | 98.58% | 99.68% |

  All three Overworld spawn positions match. The Overworld terrain stages and the 43 finished
  End chunks per seed still match at 100% on the reference rows for blocks and heightmaps.
- The finished comparisons still show missing cave features (F5), structure pieces (F7), and
  differences in leaves and vegetation. Leaf distances during decoration can differ from those
  after vanilla's scheduled leaf ticks. F8 adds the fallen-log postprocessing marks and the
  beehive occupants. Overlapping trees and their decorators are sensitive to
  chunk order. Position sets follow Java's list bucket order and can differ when Java treeifies
  a bucket.

### F5. Cave features

`geode`, `speleothem_cluster` and `large_dripstone` (dripstone caves), `spike` (ice spikes),
`monster_room`, `fossil` (with templates, F7), `sculk` features of the deep dark, and the lush
cave features.

Status: implemented. The fossils came with the template features of F7. Finished-chunk
differences remain.

- The cave features place amethyst geode shells, cracks, and buds, ice spikes, and monster-room
  walls, floors, chests, and spawners. The speleothem ports cover individual formations and
  clusters for both dripstone and sulfur, plus the large dripstone columns. The deep-dark sculk
  patch runs the charge cursors, vein spreading, and sculk growth during decoration.
- Lush caves use the moss floor and ceiling patches, clay pools and dripleaves, and the azalea
  root system from F3 and F4. The isolated 26.3 comparison matched the return value, changed
  block states, and next random draw in 36 cases across 12 configured features, including the
  moss and clay patches. The workspace test checks those vectors.
- The generated table implements 168 of 171 top-level placed features and preserves all their
  indices. `check-data` matches all 61 biome feature lists and 48 heightmap and feature tags.
- `compare --generator vanilla`, 133 finished Overworld chunks per seed:

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | block states | 99.42% | 99.78% | 99.62% |
  | different blocks | 76,268 | 29,379 | 50,177 |
  | fewer different blocks than F4 | 20,137 | 22,832 | 30,269 |
  | heightmap WORLD_SURFACE | 96.24% | 99.40% | 97.32% |
  | heightmap MOTION_BLOCKING_NO_LEAVES | 99.48% | 99.95% | 99.68% |

  All three Overworld spawn positions match. The Overworld terrain stages and the 43 finished End
  chunks per seed still match at 100% on the block and heightmap reference rows.
- Remaining Overworld differences include missing structure pieces (F7), vegetation, sculk, and
  dripstone. More than 98% of the differing blocks in each seed are in chunks with a vanilla
  structure start. The ancient city contributes terrain and sculk of its own. Other differences,
  including some moss and pointed dripstone placements, remain unisolated. Decoration order can
  change the ground available to overlapping features.
- The fossils and the ancient cities use the structure templates of F7. F8 adds the monster-room loot and spawner
  data, the geode fluid ticks, and the multiface (sculk vein, glow lichen) postprocessing marks.

### F6. Structure placement and starts

1. `StructurePlacement` (`random_spread` with the spread types and the exclusion zone,
   `concentric_rings` for the strongholds), the structure sets, and the frequency reducers.
2. The structure start checks (biomes, heights) and `structure starts` in `compare` at 100% for
   the overworld and the End.
3. The structure references in a radius of 8 chunks.

Status: done for the starts and the placements. F7 adds the pieces.

- `worldgen::structure` ports `StructurePlacement` (`placement`): `random_spread` with the linear
  and triangular spread types, the four frequency reducers (with the salt order of
  `probabilityReducer`), the exclusion zone, and `concentric_rings` with the biome search of each
  ring position. `start` ports `findGenerationPoint` of each Overworld and End structure type and
  the biome check of the stub. `mineshaft` ports the piece layout of the mineshafts, because the
  start Y of a mineshaft comes from the box of its pieces. `StructureState::starts` is
  `createStructures` for one chunk (the weighted selection of each set), and
  `StructureState::references` is `createReferences` in a radius of 8 chunks.
- `testdata/structures.py` writes `structure/data.rs` (21 structure sets, 52 structures with the
  biome tags resolved, and the start pools of the jigsaw structures). `check-data` compares these
  102 entries with the data pack.
- The templates come from the vanilla server jar at run time (`template::StructureTemplates`,
  the decision above). The starts read the size and the jigsaw blocks of a template. Without the
  jar, the jigsaw structures and the ruined portals give `TryResult::NoTemplate` and do not start.
  `OverworldGenerator::set_structure_templates` and `EndGenerator::set_structure_templates` set
  the templates.
- The base heights of the starts come from the noise fill of one column with the aquifers
  (`iterateNoiseColumn`), as in vanilla. The End has `EndNoise::column_densities`, with the same
  values as the chunk densities.
- The biome search of the ring positions keeps the last result of the biome tree through one
  search, as vanilla does on one thread (`Climate.RTree.lastResult`). Without this, 5 of the 128
  ring positions of the seed 12345 were one chunk off.
- `StructureDump.java` runs the vanilla start code over a square of chunks and writes each try
  of `createStructures`. `worldgen_reference stages` runs it (`--structure-radius`, 96 chunks by
  default), and `compare --generator vanilla` compares each try of Endstone with it.
  In a radius of 200 chunks (160,801 chunks for each dimension):

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | Overworld ring positions | 128 of 128 | 128 of 128 | 128 of 128 |
  | Overworld tries | 7,616 of 7,616 | 7,784 of 7,784 | 7,693 of 7,693 |
  | Overworld starts | 1,227 of 1,227 | 1,299 of 1,299 | 1,323 of 1,323 |
  | Overworld boxes of the built pieces | 781 of 781 | 763 of 763 | 815 of 815 |
  | End tries | 400 of 400 | 403 of 403 | 402 of 402 |
  | End starts (end cities) | 38 of 38 | 34 of 34 | 38 of 38 |

  A start matches on the structure and on the stub position. The row `structure starts` of the
  reference areas is 100% in the Overworld and the End for the three seeds, and the row
  `structure references (known boxes)` is 100% (86, 45, and 47 checks).
- The tries of 160,801 chunks with the ring positions take less than 0.5 s (release, all
  threads).
- Not done:
  - F7 adds the pieces of the other structures, the pieces in the finished chunks, and the
    beardifier. The chunks do not save starts or references (not done in F8).
  - The nether structures are not ported (`TryResult::Unsupported`). In the Overworld,
    `ruined_portal_nether` is in the ruined portal set and always fails its biome check, as in
    vanilla.
  - The biome tree of vanilla keeps its last result for each thread across all lookups. A start
    check that has a biome at the same distance from two biome entries can differ from vanilla.
    No such case is in the tries above.

### F7. Structure pieces

1. Structures in code: mineshafts, strongholds, ocean monuments, desert and jungle temples,
   swamp huts, and buried treasure.
2. The template source (the vanilla server jar) and `StructureTemplate.placeInWorld` with the
   processors.
3. Template structures: end cities, igloos, shipwrecks, ocean ruins, ruined portals, fossils,
   and desert wells.
4. Jigsaw structures: villages, pillager outposts, ancient cities, trail ruins, trial chambers,
   and abandoned camps.
5. The beardifier: the terrain adaptation of the jigsaw structures in the noise fill.

Status: implemented. Finished-chunk differences remain.

- Structures in code: `structure::mineshaft`, `stronghold`, `monument`, and `scattered` place
  the mineshafts, the strongholds, the ocean monuments, the desert pyramids (with the
  suspicious sand), the jungle temples, the swamp huts, and the buried treasure during
  decoration.
- Templates: `structure::template` reads the full templates from the vanilla server jar.
  `structure::processor` ports `StructureTemplate.placeInWorld` with the processors, the
  waterlogging, the data markers, and the final states of the jigsaw blocks. A template can use
  the random of the feature that places it (`setRandom`).
- Template structures: `structure::templates` and `end_city` place the igloos, the shipwrecks,
  the ocean ruins (with the clusters), the ruined portals (with the netherrack, the vines, and
  the leaves), and the end cities.
- Jigsaw structures: `testdata/pools.py` writes `structure/pools.rs` from the data pack: 245
  template pools, 40 processor lists, and the pool aliases. `testdata/processors.py` has the
  processor code that `pools.py` and `features.py` share. `structure::jigsaw` follows vanilla,
  with the free-space check, the placement priorities, the expansion hack, the feature
  elements, and the junctions.
- Template features: `feature::template` ports `fossil`, `template`, and `overlay`, and
  `feature::predicate` adds `volume_match`. These give the fossils and the desert well. The
  decoration region gets the templates from the generator (`TerrainSource::structure_templates`).
  Without the jar, these features draw their first random values and place nothing. All 171
  top-level placed features of the Overworld now have an implemented feature. Some child
  features (the coral shapes and some simple blocks) are not ported yet.
- Beardifier: `structure::beardifier` changes the noise fill around the nearby structures with
  their terrain adaptation. It is off for the stage comparisons, because the vanilla stage dumps
  have no structures.
- Placement: the structure starts place their pieces in each decoration step in the vanilla
  order. A start keeps its pieces after its first chunk, because a piece changes when it is
  placed.
- `check-data` has a new group for `structure/pools.rs`: all 286 entries are the same as the
  data pack (40 processor lists, 245 pools, and the aliases of 1 structure). The pools include
  the processors of each element in full.
- An isolated 26.3 comparison (`TemplateOracle.java`, the harness of the F5 oracle with a
  structure template manager) matched the result, the changed blocks, and the next random value
  in all 9 cases of `fossil_coal`, `fossil_diamonds`, and `desert_well`. The test
  `template_features_match_vanilla` checks these vectors. It needs the vanilla jar, so it runs
  only with `--ignored`. The test `start_boxes_match_the_dump` (also `--ignored`) compares the
  boxes of the starts with the structure dump.
- `compare --generator vanilla`, 133 finished Overworld chunks per seed:

  | Row | `12345` | `-8712331004995642117` | `Endstone` |
  | --- | --- | --- | --- |
  | block states | 99.85% | 99.94% | 99.88% |
  | different blocks | 19,221 | 8,014 | 15,076 |
  | fewer different blocks than F5 | 57,047 | 21,365 | 35,101 |
  | heightmap WORLD_SURFACE | 96.50% | 99.40% | 98.56% |
  | heightmap MOTION_BLOCKING_NO_LEAVES | 99.74% | 99.95% | 99.83% |
  | start boxes in a radius of 200 chunks | 1,227 of 1,227 | 1,298 of 1,298 | 1,323 of 1,323 |
  | structure references (known boxes) | 98 of 98 | 59 of 59 | 65 of 65 |

  The start boxes include the villages, the ancient cities, the trial chambers, and the
  strongholds. All three Overworld spawn positions match, and the Overworld terrain stages
  still match at 100%. The report has a new table of the different blocks by the structures
  that reference each chunk.
- The reference chunks have no fossils and no desert wells, so the rows above did not change
  with the template features.
- Most of the remaining differences are not structure blocks: leaf distances, vegetation, ores,
  sculk, and fluid updates. For seed `12345`, 10,941 different blocks are in chunks that only a
  mineshaft references, and 2,139 are in chunks with no structure reference.
- Woodland mansions: `structure::mansion` ports `WoodlandMansionPieces` (the grid of the three
  floors, the corridors, the room IDs, the outer walls, the roofs, and the rooms of each floor)
  and `afterPlace` (the cobblestone below the pieces). The chest markers set the chest with its
  loot table. The mob markers become air and add the evokers, the vindicators, and the allays
  (F8).
  The one mansion of the dumps (seed `-8712331004995642117`, chunk -122, -144) matches the stub
  and the box of all pieces (`the_mansion_start_matches_vanilla`). The reference areas have no
  mansion, so the blocks of a mansion are not compared with vanilla yet.
- The build script gets the templates (see the decision above). The tests that needed the jar
  (`template_features_match_vanilla`) now run in `cargo test`, and the start tests check the
  boxes of an igloo, a shipwreck, a village, and an end city.
- Not done:
  - F8 adds the shape updates after a template is placed, and the block entities and the
    entities of the templates.

### F8. Integration

1. Block entities and entities from generation (chests, spawners, end crystals, gateway exits).
2. The fluid updates and the shape updates of the postprocessing list.
3. The world spawn on the finished chunks (the seed 12345 spawns on a tree).
4. Order checks: the same chunks for two request orders, except where features overlap. Count
   these blocks.
5. Speed, with the baseline of 16.2 (83 ms of generation for each tick at 9 chunks for each
   tick).

Status: done, with the limits below.

- Block entities. `Chunk` (engine) now keeps block entities (`BlockEntity`: the type and the
  saved data) and sends them in the chunk packets and in `BlockEntityData` updates. The Anvil
  storage loads and saves them. A world generation `Region` sets the default block entity of
  each block that has one (`worldgen::block_entity`, 191 blocks from the 26.3 registry), and
  keeps a block entity that a feature already filled when the same block type goes there again,
  as vanilla does. The sources:
  - loot tables with their seeds: monster rooms, desert pyramids, jungle temples (with the
    dispensers), strongholds, buried treasure, igloos, shipwrecks, ocean ruins, end cities, and
    mansions;
  - spawners: monster rooms, mineshaft cave spiders, and the stronghold silverfish;
  - template block entities (the data of the template, `LootTableSeed` for containers), and the
    `append_loot` rules of the processors (trail ruins, ocean ruins, the desert well);
  - suspicious sand of the desert pyramids (the seed is the packed position), beehive bees, and
    the exit of the End return gateways.
- Entities. A chunk keeps `GeneratedEntity` values (type, position, rotation, data). The game
  loop spawns them once for each chunk position and fires `GeneratedEntitySpawn`. The sources:
  the end crystals, the chest minecarts of mineshafts (with the loot table), the elder guardians,
  the witch and the black cat of the swamp huts, drowned (ocean ruins), shulkers and the elytra
  item frame (end cities), the mansion mobs, and the entities of the templates (villagers, golems,
  piglins, cushions, and others). Not done: `finalizeSpawn` (random equipment and variants), the
  `SPAWN` stage (the first animals), and the save of entities (milestone 25). Vanilla takes the
  allay count of a mansion from the random of the level; Endstone takes it from the position.
- Postprocessing (`feature::postprocess`). The terrain, the features, and the structures mark
  blocks as vanilla does (aquifer and carver fluids, mushrooms, soul sand and magma, lakes,
  disks, fallen trees, multiface growth, the shape check blocks and the fluids of structure
  pieces). Scheduled fluid ticks of the generation (springs, geode cracks) are marks too. When a
  chunk is finished, each mark gets one `postProcessGeneration` step: a fluid tick
  (`FlowingFluid.tick`, water and lava), the bubble column tick of water sources, or the shape
  update from the neighbors (fences, walls, panes, bars, stairs, blocks that hang on others,
  multiface blocks, and plants that lose their ground). The step writes only to the finished
  chunk. Templates without `knownShape` get their shape updates after the placement. The block
  rules of `endstone-vanilla::blocks` now read blocks through `BlockReader`, so the game and the
  generation use the same rules. Not done: the later scheduled ticks (vanilla ran the reference
  chunks for some time, so its fluids flowed further and its leaves updated), the block updates
  of new fluid blocks, and the light check of mushrooms.
- `compare --generator vanilla` now has the rows `block entities: type`, `block entities: loot
  table`, `block entities: spawner entity`, `entities: count by type`, and `entities: block
  position` (the entity types of `GENERATED_ENTITY_TYPES`).
  - Overworld block states: 99.86%, 99.94%, and 99.89% (seed `12345`: 18,524 different blocks,
    from 19,221). The bubble columns now match. Water where Endstone has air is 612 blocks for
    `12345` (628 before): vanilla ticked these fluids again and again.
  - Loot tables: 6 of 6, 9 of 9, and 17 of 17. Spawner entities: 3 of 3, 2 of 2, and 10 of 10.
  - Block entity types: 33 of 80 for `12345` (the first differences are sculk sensors and
    catalysts of the deep dark area, the sculk differences of F5), 22 of 23 for
    `-8712331004995642117` (a beehive of a different tree), and 40 of 40 for `Endstone`.
  - Entities: all match (the end crystals of the three End areas, 5 for each seed, and the
    Overworld types of the list). The End stays at 100% on block states.
  - The Nether uses flat terrain, so its rows do not count.
- World spawn: `initial_spawn` uses the finished chunks, so the postprocessing is part of it. All
  three seeds spawn at the vanilla position (seed `12345`: 96, 145, -32).
- Order check (`bench`, 8 x 8 chunks, seed `12345`): the same request order again gives the same
  chunks (0 different blocks, block entities, and entities). The reverse order gives 11,177
  different blocks in 61 of 64 chunks, 4 different block entities, and 0 different entities.
  Four workers give 10,765 blocks in 59 chunks. For the seed `Endstone`: 12,135 blocks (one
  worker) and 9,798 blocks (four workers). These are the overlapping features (16.3).
- Speed (`bench --seed Endstone`, release): 26.9 ms for each finished chunk with one worker
  (242 ms for 9 chunks), and 11.9 ms with four workers (107 ms for 9 chunks). The commit before
  F8 takes 26.1 ms and 12.2 ms on the same computer, so F8 costs approximately 3%. The
  postprocessing takes 0.1 to 0.2 ms for each chunk. This is slower than the 16.2 baseline of
  83 ms for each tick at 9 chunks, because the features and structures (F2 to F7) take most of
  the time. The speed work is 16.4.

## Risks

- The feature index. One missing or extra feature in a biome list changes the seed of each later
  feature of its step. Check the lists against the data pack.
- New 26.x feature code. Do not copy old ports without a check.
- Block entities. A structure without its chests is wrong for players, even if the blocks match.
