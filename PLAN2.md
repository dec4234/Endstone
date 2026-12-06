# Endstone extended plan

See [PLAN.md](PLAN.md) for shipped features and the short backlog. Milestone numbers are kept
for reference. Milestones 13 (physics), 14 (damage, survival, and PvP follow-ups), 15 (entity AI and NPC
follow-ups), and 18 (player UI) have moved into PLAN.md.

Keep game state on the game loop and expose Rust types, typed events, IDs, and attachments to
plugins. Put optional vanilla mechanics in `endstone-vanilla`.

Start with repeatable verification (24) and persistent worlds (25). The minigame toolkit (21)
can build on existing templates and UI while those milestones proceed. Use the verification
harness to establish a baseline before pursuing scale (22). World generation (16), remote
administration (17), custom content (19), and permissions (20) can proceed independently.

## Milestone 15: Entity AI and NPC follow-ups (remaining)

The main work is in PLAN.md. These parts are left:

- Persist mobs through milestone 25 and drive spawning light rules from world time in milestone 28.
- Wall climbing for wide mobs: a spider (1.4 wide) does not fit next to a wall on the block grid, so only narrow climbers get wall paths.
- Give the door-breaking ability to a random part of the zombies (vanilla), not to all of them.
- Cure zombie villagers (weakness and a golden apple), give the witch its own goals, and add drowned and aquatic natural spawning.
- Save player experience with the player data, and send it again after a respawn that keeps the inventory.

## Milestone 16: Vanilla world generation

Build an optional terrain generator in `endstone-vanilla` using the existing `ChunkGenerator`
interface. Aim for fresh worlds that match Minecraft Java Edition for the same version, seed,
preset, and dimension. Start with the default Overworld, then extend the same approach to the
Nether and End. Keep `FlatGenerator` and `VoidGenerator` available for custom servers.

### 16.1 Seed compatibility and reference worlds

1. Pin the reference to the Minecraft Java Edition version Endstone targets. Use that version's
   vanilla worldgen data for noise settings, density functions, biome parameters, surface rules,
   features, and structures where available. Port the generation logic those settings depend on.
2. Match Java's 64-bit seed handling, including negative seeds and text-to-seed conversion if
   seed strings are accepted. Reproduce the random sources, seed derivation, and random call
   order used by each generation stage.
3. Generate reference chunks with the matching vanilla server. Compare biome grids, heightmaps,
   block states, and structure starts at fixed seed and coordinate pairs. Include negative
   coordinates and neighboring chunks. Report differences by dimension and generation stage
   so each remaining gap is visible.

Status: done.

- `endstone_vanilla::worldgen::random` ports `LegacyRandomSource`, `XoroshiroRandomSource`,
  `WorldgenRandom`, `PositionalRandomFactory`, and `RandomSupport`. `worldgen::seed` ports
  `WorldOptions.parseSeed` (with Java trim and Unicode digits), `BiomeManager.obfuscateSeed`,
  and the stage seeds of `RandomState` (noises, named sources, aquifer and other positional
  factories, end islands, carvers, structure starts and regions, features, original mobs).
  Unit tests check them against `worldgen/testdata/vectors_26.3.txt`, which
  `worldgen/testdata/Vectors.java` prints from the vanilla 26.3 classes. All values match.
- `worldgen::reference` defines the reference seeds and chunk areas (negative coordinates and
  full neighbor squares in each dimension) and compares a generator by stage: biomes, the four
  saved heightmaps, terrain shape, block states, and structure starts. In 26.3 the heightmaps
  use the block tags `blocks_motion_in_heightmap` and `blocks_motion_in_heightmap_no_leaves`, so
  the comparison reads them from the vanilla data, and a rules check against the saved
  heightmaps verifies the comparison itself.
- The `worldgen_reference` testbed downloads the 26.3 server jar (SHA-1 checked), extracts the
  worldgen data, tags, and dimension types, runs the vanilla server for each seed with forced
  chunks, and writes Markdown reports to `target/worldgen-reference/26.3/reports/`. The vanilla
  data is not committed; `fetch` extracts it.
- The reference worlds are made for the three seeds (52 overworld, 18 nether, and 43 end
  chunks, all finished). `parse_seed` gives the seed that vanilla saved for all three, which
  includes the text seed. The heightmap rules check is 100% in each dimension. The flat
  generator baseline is recorded in the reports, with 0% on all heightmaps as expected.
- Since 26.1, vanilla keeps the seed in `data/minecraft/world_gen_settings.dat`. `LevelData::read`
  now reads it from there first, and `LevelData::write` sets the seed in that file. A new file
  gets the vanilla 26.3 default settings (noise generators for the three dimensions), so vanilla
  opens a world that Endstone made with the same seed.

### 16.2 Terrain, biomes, and caves

1. Implement vanilla's Perlin-based noise samplers and octave combinations where used. Match
   their seeding, sampling coordinates, interpolation, and arithmetic against reference values.
2. Evaluate the target version's density functions, noise router, and splines. Match base
   terrain and biome placement using the vanilla climate parameters and biome selection rules.
3. Match surface rules, noise caves, carvers, and aquifers. Compare full columns as well as
   heightmaps so underground mismatches show up in the reference checks.
4. Verify the Overworld stages first, then apply the dimension-specific settings and algorithms
   for the Nether and End.

Status: the End and the overworld are done. The nether is not started. See
[OVERWORLD.md](OVERWORLD.md) for the overworld plan (O0 to O8) and the status of each part.

- `vanilla_generator(dimension, seed)` gives the vanilla overworld (`OverworldGenerator`): the
  vanilla biomes, the noise fill with the aquifers, the surface rules with the ore veins, the
  cave and canyon carvers, and the vanilla world spawn (`ChunkGenerator::spawn_point`). It has no
  features and no structures (16.3).
- Overworld reference results for the three seeds (`compare --generator vanilla`, 133 chunks for
  each seed): biomes 100%, and each stage reference (biomes, noise, surface, and carvers) 100% on
  each row. Finished chunks: terrain shape 99.36 to 99.64%, block states 93.42 to 94.10%. The row
  `finished: differences after the carvers stage` is 100%: each different block is the block of
  the vanilla carvers stage, so a feature, a structure, or a fluid update changed it in vanilla.
  The world spawn is the same as vanilla for two seeds. For the third, the column is the same,
  and vanilla is on the leaves of a tree.
- Speed: one overworld chunk takes approximately 8 ms in release mode on one thread
  (`worldgen_reference bench`). The generation runs on the game loop: at 9 chunks for each tick,
  it takes 83 ms for each tick. This is the baseline for 16.4.

- `worldgen::noise` ports the 26.3 noise samplers. Since 26.1 the density functions calculate in
  `float`, and chunk generation uses the volume path (`addToVolume`), so the port follows the
  bytecode of those paths: `SimplexNoise`, `SmearedPerlinNoise`, the `NoiseStack` octaves of
  `BlendedNoise.createFbm`, and `old_blended_noise` as `lerp(clamp(main + 0.5, 0, 1), min, max)`.
- `worldgen::end` has the `minecraft:end` noise router as code (the main island is now a
  `distance_to_point` function, and the outer islands are `end_outer_islands`), the
  `interpolated` fill of 8 x 4 x 8 cells, `squeeze`, and `TheEndBiomeSource`. `EndGenerator`
  is a `ChunkGenerator`.
- `vanilla_generator(dimension, seed)` gives the overworld and End terrain and flat layers for
  the nether. `VanillaPlugin::open` uses it with the level seed. The `world_generation` example
  shows each vanilla dimension through this function.
- Reference results for the three seeds (`compare --generator vanilla`): End biomes 100%,
  terrain shape 99.5 to 99.6%, block states 99.0 to 99.2%. Each remaining difference is a
  feature (obsidian spikes, chorus plants, and `end_island` in `small_end_islands`): no block
  where vanilla has air is end stone, and each missing end stone is in a `small_end_islands`
  chunk. The heightmaps (96.6 to 97.6%) differ for the same reason.

### 16.3 Features and structures

1. Match configured and placed features in stage order, starting with ores, trees, and
   vegetation. Reproduce placement filters, biome rules, and feature-specific randomness.
2. Match structure placement and piece generation, including spacing, biome checks, template
   pools, and jigsaw assembly where applicable.
3. Give generation stages access to the neighboring chunks they need. Verify that features and
   structures cross chunk borders consistently even when chunks are requested in a different
   order or generated concurrently.

Status: in progress. See [FEATURES.md](FEATURES.md) for the plan (F0 to F8, the Overworld and the
End; the nether is not part of it) and the status of each part.

- F0 and F1 are done: the feature stage (`worldgen::feature`: `ProtoChunk`, `Region`,
  `FeatureStage`, `FeatureSorter`, `FeaturePlacer`, and the placement modifiers) and all the End
  features. The End reference chunks match at 100% on block states and the four heightmaps for the
  three seeds (2,818,048 of 2,818,048 blocks each). The reference areas have no end city.
- F2 is done. The 56 Overworld biome feature lists match the data pack. The Overworld
  generator places ores, snow and ice, disks, lakes, springs, boulders, underwater magma,
  and icebergs. Finished Overworld block states match at 99.03%, 99.39%, and 99.21% for the
  three reference seeds. [FEATURES.md](FEATURES.md) records the remaining differences.
- F6 is done for the structure placements and starts (`worldgen::structure`). In a radius of 200
  chunks, each structure try, start, and stronghold ring position matches the vanilla start code
  (`StructureDump.java`) for the three seeds in the Overworld and the End.
- F7 is done, except the woodland mansions. The structures place their pieces (in code, from
  templates, and from jigsaw pools), the beardifier changes the terrain around them, and the
  fossils and the desert well use the template features. Finished Overworld block states match
  at 99.85%, 99.94%, and 99.88% for the three reference seeds.
- F8 is done. Generated chunks keep block entities (loot tables, spawners, bees, gateway exits)
  and entities (end crystals, structure mobs, minecarts), which the game loop spawns once. A
  finished chunk runs one vanilla postprocessing pass (fluid ticks, bubble columns, and shape
  updates). Finished Overworld block states match at 99.86%, 99.94%, and 99.89%, and the loot
  tables and spawners of the reference areas all match. A finished chunk takes 26.9 ms with
  one worker (seed `Endstone`), approximately 3% more than before F8.
- `EndGenerator` and `OverworldGenerator` now give finished chunks. A chunk is finished when it
  and its 8 neighbors are decorated, as in vanilla. A finished overworld chunk takes
  approximately 27 ms (8.7 ms for the terrain alone), so 16.4 is more important now.

### 16.4 Generation and pre-generation

1. Run generation on worker threads and return finished chunks through a channel. Keep world
   state on the game loop and preserve existing disk chunks when integrating generated chunks.
2. Add `/pregen <radius>` with progress reporting. Exercise both pre-generation and on-demand
   loading and verify they produce the same chunks for the same seed.

Done when: the agreed reference chunks match vanilla for Overworld biome grids, heightmaps, and
base terrain block states, including surfaces, caves, and aquifers. Verify feature and structure
placement against reference chunks and record any remaining differences, including Nether and End
coverage. Confirm the same chunks are generated across restarts, worker counts, and request orders.
During sprint flight at view distance 12, measure chunk delivery and tick times to check for
visible holes and generation-related tick spikes.

The worker pipeline and `/pregen` are implemented. Chunk streaming uses the `chunks.workers`
limit for reads and generation and the `chunks.encode_workers` limit for packet encodes. A
persistent worker pool takes jobs from bounded queues and puts results in a bounded result
queue, so workers keep going between ticks. Player loads go before pre-generation loads.
Explicit `Instance::load_chunk` calls are synchronous.
`ChunkGenerator` now requires `Sync` because workers share the generator.

`/pregen <radius>` requires operator level 4, chunk workers, and an instance with saving
enabled. It walks a square centered on the player's current chunk. The console uses the
Overworld spawn, falling back to the first instance's spawn. It reports progress and
preserves existing saved chunks. A console `pregen 3` in an Anvil world completed all 49
chunks. All four region files had identical hashes after a restart and repeat.

- The three 26.3 reference seeds matched the Overworld biome grids, four heightmaps, and
  block states through the carvers stage across 133 chunks per seed. Finished Overworld
  block states matched at 99.26%, 99.60%, and 99.38%. The seed `12345` reference still has
  an unmatched Overworld structure start. All 43 End reference chunks per seed matched
  on block states and heightmaps. The areas have no end city. The Nether uses flat terrain.
- `worldgen_reference bench --seed Endstone` measured 21.8–23.2 ms per finished chunk
  with one worker and 7.9–9.9 ms with four over the same 64 reverse-order requests.
  A fresh generator reproduced all chunks when given the original serial request order.
  Biome grids matched across the runs. Finished feature blocks and derived heightmaps
  still vary with request order and worker scheduling. This is tracked in 16.3.
- In the release `world_generation` example with four workers, seed `Endstone`, and
  view distance 12, a 20-second Creative sprint flight covered 426 blocks and delivered
  650 chunks. The client held 600 to 625 of 625 view chunks at the sampling points.
  Three screenshots during a further flight showed no visible holes inside the fog line.
  The server reported 20 TPS, mean tick times of 1.2 to 1.5 ms, a sampled maximum of 3.2 ms,
  and zero ticks over 50 ms.

## Milestone 17: Remote administration (RCON and Query)

RCON is useful because many hosting panels (Pterodactyl and others) and tools use it. It is
small. Make it an optional plugin, off by default.

1. RCON server: TCP, the Source RCON protocol (login, command, response, fragments for long
   responses).
2. Send RCON commands through the same command system as the console. Add a
   `CommandSender::Remote` so that a command can see where it came from and permission checks
   work.
3. Capture the command output (the messages that the command sends to the sender) and return it
   in the response.
4. Security: password required (refuse to start with an empty password), bind to localhost by
   default, limit failed logins for each IP address, log each command.
5. Query protocol (UDP, GameSpy 4) for server lists: MOTD, player count, player names, plugins.
   Off by default.
6. Optional: a small HTTP admin API (JSON) as an alternative to RCON, for web panels. Do this
   only if a user asks for it.

Done when: `mcrcon` connects with the password, runs `/list`, and gets the output. A wrong
password is refused, and five wrong passwords block the IP address for a time.

## Milestone 19: Custom content and registries

1. Extend configuration-phase registration beyond custom damage types to dimension types,
   biomes, chat types, enchantments, painting variants, wolf and cat variants, and trim materials
   and patterns.
2. Resource pack API: send one or more packs, require a pack, read the result (accepted, loaded,
   failed). Optional: a small HTTP server that hosts a pack from a folder.
3. Custom items: a helper that sets the item model, the components and a custom data ID, and
   finds the custom item again on use.
4. Server links (the pause menu links) and the server brand.

Done when: a plugin adds a custom biome with a custom sky color and a custom item with its own
model from a required resource pack.

## Milestone 20: Permissions

1. A small permission API in the core: `sender.has_permission("node")`, with wildcards.
2. A default provider: groups and players in a TOML file, op levels for the vanilla commands.
3. A trait so that a plugin can replace the provider (for example, with a database or LuckPerms
   over a proxy).
4. Use existing command requirements to enforce permission nodes and refresh the filtered
   command tree when group membership or grants change.

Done when: a player with no permission does not see or run `/gamemode`, and a group change
updates the command list with no rejoin.

## Milestone 21: Minigame toolkit (optional crate)

This shows the value of Endstone. Put it in an optional crate (for example `endstone-minigame`),
not in the core.

1. Arenas from instance templates: make an instance for each game, reset or remove it at
   the end.
2. Queues and matchmaking: join a queue, start when there are enough players, countdown.
3. Game states: waiting, starting, running, ending. Events for each change.
4. Teams with colors, spawn points and team chat.
5. Kits from menus.
6. Spectator mode for dead players.
7. A full example game (for example, a small team PvP or a parkour race) that uses all of these.

Done when: the example game runs three matches at the same time on one server, and each arena
resets after its match.

## Milestone 22: Performance and scale

1. Use the headless client from milestone 24 to benchmark movement, chat, and block breaking
   across instances. Record tick latency, memory, and chunk delivery latency.
2. Profile shared game-loop work and evaluate per-instance workers if measurements justify it.
   Define ownership for plugin state and cross-instance transfers before changing the tick model.
3. Metrics: a Prometheus endpoint (tick time, TPS, players, entities, loaded chunks, packets in
   and out). Optional, off by default.
4. A `/timings` style command that shows the time for each plugin listener and each system.
5. Packet batching and compression level options.

Done when: 300 bots in 10 instances keep 20 TPS on a normal desktop CPU.

## Milestone 23: Special block follow-ups

- Add scheduled block ticks for button release, entity contact for pressure plates, and sounds
  for opening, closing, and clicking.
- Add slabs and double slabs, hanging signs, cocoa, big dripleaf, and mushroom placement rules.
  Extend waterlogging to the remaining applicable placement rules.
- Drop items when attached blocks lose support and verify multi-block break updates on the client.
- Connect buttons, levers, and pressure plates to the redstone simulation in milestone 28.

Done when: a client can place and use doors, gates, trapdoors, buttons, plates, and slabs with
the expected state and timing, and breaking their supports leaves no ghost blocks.

## Milestone 24: Repeatable integration tests and CI

- Turn the status, packet guard, and walker testbeds into a reusable client harness for login,
  movement, packet assertions, and multiple concurrent clients.
- Cover chat, transfers, death and respawn, survival digging, inventory and item drops, and chunk
  delivery through normal server entry points. Add a real Velocity forwarding smoke check and
  a Sponge schematic interoperability fixture produced by WorldEdit.
- Run workspace tests and the headless scenarios in CI using a pinned Sandstone revision that
  resolves on a clean checkout. Verify kick messages under packet floods.

Done when: CI runs from a clean checkout and reports which server scenario failed.

## Milestone 25: World persistence and instance lifecycle

- Preserve block entities, entities, item components, and heightmaps in save and load paths.
  Preserve supported block entity and entity data when importing and exporting schematics.
- Persist light data and handle lighting changes as chunks load and unload. Cover saved chunk
  resets and prevent stale background work from reapplying data after a reset.
- Extend player saves for effects, exhaustion, abilities, and ender chest contents as the
  corresponding features become available.

Done when: an Anvil world with populated containers, dropped items, and mobs survives a
restart, and resetting a saved arena restores the template for connected players.

## Milestone 26: Survival inventory and progression

- Validate block break timing against hardness, tools, and effects. Add adventure-mode block
  predicates, tool durability, and block loot rules.
- Add recipes and crafting, then furnace processing and additional vanilla menus. Preserve
  item components through inventory moves, menus, and saves.
- Add experience pickup and progression.

Done when: a player can mine resources, craft tools, smelt an item, and store the result in a
container, with the same items and components after reconnecting.

## Milestone 27: Vehicles and passengers

- Route mounted inputs to the controlled vehicle and synchronize its movement and passengers
  for the rider and viewers.
- Implement boats, minecarts, and rideable mobs in the vanilla plugin. Handle dismount, vehicle
  removal, and instance transfers.

Done when: two clients agree on vehicle and passenger positions during travel, dismount,
and removal.

## Milestone 28: World simulation and redstone

- Expose instance time, weather, and world borders in the core. Add optional day/night and
  weather cycles in the vanilla plugin and connect them to spawning and environmental effects.
- Use scheduled block ticks for fluid flow and a bounded redstone simulation. Start with
  wires, torches, repeaters, pistons, and the controls from milestone 23.

Done when: a puzzle circuit and a water flow scenario behave consistently across chunk
boundaries, and a full day/night cycle changes spawning conditions.

## Other ideas (no milestone yet)

Write down an idea here before it becomes a milestone.

- **Map items**: draw custom images and dynamic data on in-game maps (map canvas API).
- **Books and signs**: open a book, read sign edits as text input.
- **Chat**: formatting API with MiniMessage-style tags, chat channels, secure chat (signed
  messages) option.
- **Bedrock players**: test with Geyser behind the proxy. Write down what breaks.
- **Hot reload**: reload script plugins with no restart.
- **Storage helpers**: a simple key-value store for player data in plugins (SQLite), so that
  each plugin does not write its own.
- **Replays**: record the packets of an instance and play them back to a spectator.
- **Documentation site**: an mdBook guide with a tutorial (first plugin, first minigame) and
  publish to crates.io when sandstone is on crates.io.
