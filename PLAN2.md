# Endstone extended plan

See [PLAN.md](PLAN.md) for shipped features and the short backlog. Milestone numbers are kept
for reference. Milestones 13 (physics) and 18 (player UI) have moved into PLAN.md.

Keep game state on the game loop and expose Rust types, typed events, IDs, and attachments to
plugins. Put optional vanilla mechanics in `endstone-vanilla`.

Start with repeatable verification (24) and persistent worlds (25). The minigame toolkit (21)
can build on existing templates and UI while those milestones proceed. Use the verification
harness to establish a baseline before pursuing scale (22). World generation (16), remote
administration (17), custom content (19), and permissions (20) can proceed independently.

## Milestone 14: Damage, survival, and PvP follow-ups

- Finish status-effect behavior for viewers and movement, and add potions, chorus fruit,
  Respiration, Frost Walker, rain, and powder snow interactions.
- Add bed and respawn-anchor spawn points, and send the last death location for recovery compasses.
- Verify modern and legacy melee, shields, projectiles, and death in a repeatable two-client duel.
  Compare damage, knockback, critical hits, and cooldowns with the supported vanilla client.
- Add optional reach and attack-rate helpers and expose movement samples for validation plugins.

## Milestone 15: Entity AI and NPC follow-ups

- Add swimming, flying, and climbing navigation, including floating and door-closing goals.
- Fire a typed event when a mob changes targets.
- Expand biome-specific mobs, equipment, and special behaviors such as zombie door breaking,
  villager conversion, and charged creepers. Add experience and explosion block drops.
- Add NPC name-tag customization through teams and display entities, and verify it in the NPC testbed.
- Persist mobs through milestone 25 and drive spawning light rules from world time in milestone 28.

## Milestone 16: World generation plugin

The core has `ChunkGenerator`, `FlatGenerator`, and `VoidGenerator`. Add a real terrain generator as an optional
crate or module (for example `endstone-worldgen`). It does not need to match vanilla. Most
custom servers want good-looking terrain that is fast, not the same seeds as vanilla.

### 16.1 Generation off the game thread

1. Generate chunks on a thread pool (rayon or tokio blocking tasks). The game loop receives the
   finished chunks through a channel, as the chunk loader already does for disk loads.
2. Generators must be `Send + Sync` and deterministic for a seed and a chunk position.
3. Add a pre-generation command (`/pregen <radius>`) with progress output.

### 16.2 Noise terrain

1. Add a noise library (for example `noise` or `fastnoise-lite`). Use 2D noise for height and 3D
   noise for overhangs and caves.
2. Use a density function model: a tree of noise, math and spline nodes. This model is the same
   idea as vanilla, so a developer can build terrain from parts.
3. Add a biome source (noise for temperature and humidity, then a lookup table). Blend the
   height at biome borders.
4. Surface rules for each biome (grass and dirt, sand, snow, stone).
5. Caves (3D noise "cheese" and "spaghetti" caves) and aquifers (water level).

### 16.3 Features and structures

1. Ores (veins and blobs), with a height range for each ore.
2. Trees and plants, placed in a second pass so that they can cross chunk borders. Use a
   "feature can write to neighbor chunks" step, or generate a chunk with a margin.
3. Structures from Sponge schematics: a plugin gives a
   list of schematics, a spacing and a biome filter.
4. Jigsaw-style structures (rooms joined at connectors) for dungeons. This is optional and can
   come later.

### 16.4 Presets and tools

1. Add islands, plains, and normal terrain presets.
2. A preview tool that writes a top-down PNG of a generator, so that terrain changes are fast to
   check without a client.
3. Later (optional, large): read the vanilla worldgen JSON from the data reports and run vanilla
   density functions, for servers that want the same terrain as a seed. Write down the cost
   before you start.

Done when: a player flies over generated terrain at sprint speed with view distance 12, and the
chunks load with no holes and no tick spikes. The same seed gives the same chunks after a
restart. Trees across chunk borders are not cut.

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
