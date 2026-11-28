# Endstone implementation plan

Endstone is a framework for building custom Minecraft: Java Edition servers in Rust. It uses
[sandstone](https://github.com/dec4234/sandstone) (from GitHub, not crates.io) for the protocol,
packets, encryption and login.

Do the milestones in sequence. Each milestone has a "Done when" test. Do not start the next
milestone until the test passes.

## Objective

Endstone is a **server engine, not a vanilla server**. It is the same type of project as
[Minestom](https://github.com/Minestom/Minestom) (Java), [Valence](https://github.com/valence-rs/valence)
and [ChunkEdge](https://github.com/ChunkEdge/ChunkEdge) (Rust). By default it does very little. A
developer adds Endstone as a crate, writes the game logic, and gets a server for minigames,
lobbies, creative hubs or other custom experiences.

### Why this niche

| Project | Type | Problem for this use |
|---|---|---|
| Pumpkin | Vanilla server replacement | GPL-3.0. It copies vanilla behavior. It is not a library. |
| FerrumC | Vanilla-style server | Alpha. One old game version (1.21.8). |
| Valence | Framework (Bevy ECS) | Stopped in 2024 on 1.20.1. Its lead left during a rewrite. |
| ChunkEdge | Framework (Bevy ECS), fork of Valence | Active and on 26.3. It needs Bevy, so a user must write all logic as ECS systems. It has no cancelable events, no command API and no lighting yet. |

Endstone targets the users that ChunkEdge does not serve well:

1. **No ECS.** The API is plain Rust: structs, methods, typed events and handlers. A developer
   who knows Minestom, Bukkit or normal Rust can use it with no new model to learn.
2. **Cancelable typed events** with priorities, from the first version.
3. **Library-first.** `endstone` is a crate that you put in your own `main.rs`. The default
   binary is only an example.
4. **Fast version updates.** Generated protocol data in sandstone, so an update takes days.
5. **Minigame tools in the core:** instances, fast world templates, fast resets, proxy support.
6. **Testing tools:** a headless client for automated tests of game logic.
7. **MIT or Apache-2.0** so that closed-source networks can embed it.

### What Endstone does not do

- It does not copy vanilla by default. Vanilla mechanics are optional modules (milestone 11).
- It supports one game version at a time: the newest stable version that sandstone supports
  (now 26.3). Older and newer clients connect through ViaProxy and Velocity.
- It does not load Bukkit, Spigot or Paper plugins.

## Design without ECS

Minestom is not an ECS, and it is the most used engine of this type. Thus an ECS is not
necessary. An ECS does solve some real problems, so Endstone must solve those problems in a
different way. The table gives each problem and the solution.

| Problem that an ECS solves | Endstone solution |
|---|---|
| Plugins add their own data to players and entities. | `Attachments`: a type map (`TypeId` to `Box<dyn Any + Send>`) on each player, entity and instance. API: `player.attach(MyData { .. })`, `player.get::<MyData>()`, `player.get_mut::<MyData>()`. |
| Global data (ECS resources). | `ctx.resources`: one `Attachments` on `GameContext`. Listeners are closures that cannot borrow their plugin, so shared plugin state goes here (example: `VanillaLevel`). |
| Many entity types share some behavior and not other behavior. | One `Entity` struct with the common fields (ID, UUID, type, position, velocity, metadata, viewers, attachments). Behavior is optional: `Box<dyn EntityBehavior>` with `tick()` and event methods. |
| The borrow checker stops a handler that changes two objects at once. | Handlers get IDs (generational keys from `slotmap`), not references. `GameContext` gives `get_disjoint_mut` for two or more IDs. Actions that change the structure (spawn, despawn, move to another instance) go into a command queue. The game loop applies the queue after the handler returns. |
| Change detection for network sync (`Changed<T>`). | Fields are private, and setters mark the field dirty. A sync pass at the end of each tick sends only the changed data to the viewers. |
| A system acts on all entities with a property (physics, AI). | Each instance keeps its entities in a `SlotMap`. A system iterates over it. Minecraft servers have thousands of entities, not millions, so this speed is sufficient. |
| Spatial queries (entities near a point). | Each instance has a grid index with one bucket for each chunk. It is updated when an entity moves to a new chunk. |
| Parallel work. | Instances do not share state. Start with one game thread. Later, run each instance on its own thread (Minestom does this). |

Rules:

1. **The public API has no ECS types.** Plugins see `Player`, `Entity`, `Instance`, events and
   IDs only. If one of the problems above becomes too hard, an ECS (for example `hecs`) can go
   inside the core later, and the public API does not change.
2. **Use IDs across ticks, not references.** `PlayerId`, `EntityId` and `InstanceId` are
   generational keys. A removed object gives `None`, not a wrong object.
3. **Measure before you change the design.** Milestone 5 has a benchmark (1000 moving
   entities). If the design fails the benchmark, write down why before you add an ECS.

## Architecture

### Current architecture (done)

```
CraftListener (server.rs)
   |  one tokio task for each connection
   v
connection.rs: handshake -> status OR login + configuration -> play_loop
   |  Inbound (mpsc)                ^  Outbound (mpsc, through ConnectionHandle)
   v                                |
game/mod.rs: Game loop at config.tps (20). It owns all game state (GameContext).
   |-- game/join.rs: send Login (play), spawn point, position, chunks
   |-- game/save.rs: chunk and player saves off the game thread, autosave, wait at shutdown
   |-- event/ (EventBus, ctx.events): typed events, priorities, cancel, player and instance filters
   |-- scheduler.rs (ctx.scheduler): run_later, run_every, spawn_async
   |-- plugin/ (PluginManager): on_enable (adds listeners and tasks), on_disable
   '-- instance/ (Instances): many instances, each with a dimension type and a generator
```

### Target architecture

```
Network layer (no change): connection tasks only move packets, through channels.
   |
   v
Game loop (one thread now; one thread for each instance later)
   |-- Instances: SlotMap<InstanceId, Instance>
   |     each Instance: dimension type, chunks, ChunkLoader, entities (SlotMap<EntityId, Entity>),
   |     spatial grid, time, weather, world border, attachments
   |-- Players: SlotMap<PlayerId, Player>. A player is in one instance. It has a connection,
   |     a profile, an inventory and attachments.
   |-- EventBus: typed events, priorities, cancel, filters (instance, player)
   |-- Scheduler: run_later(ticks), run_every(ticks), async results back on the game loop
   |-- Commands: Brigadier-style tree, used by players and the console
   |-- Command queue: spawn, despawn, transfer. Applied after each handler.
   '-- Sync pass: at the end of the tick, send the dirty data to the viewers
```

### Crate layout (target, milestone 1)

| Crate | Purpose |
|---|---|
| `endstone` | The engine. No vanilla mechanics. No file format except what milestone 7 needs. |
| `endstone-vanilla` | Optional: vanilla folder layout, player data, `level.dat`, Anvil read and write, vanilla mechanics. The current `storage/` and `Worlds::vanilla()` code moves here. |
| `endstone-test` | Optional: headless test client and test helpers (milestone 10). |
| `examples/` | Short examples for users. Each one shows one part of the API, with comments. |
| `testbeds/` | The manual milestone test servers and the headless clients. Not examples: they test many features at once. |

### Architecture rules

1. Only the game loop changes game state. Connection tasks only move packets.
2. Connection tasks and the game loop talk only through channels.
3. `play_loop` splits the connection (`CraftConnection::into_split`), so reads and writes do not
   wait for each other. The read half is cancel safe, so it can go in a `select!`.
4. The core has no vanilla behavior. If a feature is "what vanilla does", it goes in
   `endstone-vanilla` or in an example.
5. Plugins do not build raw packets for normal work. A raw packet hook stays for advanced use.

## Current files

| File | Purpose |
|---|---|
| `Cargo.toml` | The workspace: `endstone`, `endstone-vanilla`, `examples`, `testbeds`. Shared dependency versions. |
| `endstone/src/lib.rs` | The core library and its public re-exports. |
| `endstone/src/config.rs` | `ServerConfig`. Reads `endstone.toml`. Writes a default file if it is missing. `[proxy]` (`ProxyConfig`, `ForwardingMode`), `[limits]` (`NetworkLimits`), `accepts_transfers`, `slow_tick_warning_ms`. `NetworkLimits` includes `max_connections_per_ip` (default 64 per TCP peer IP, shared by clients behind the same proxy). |
| `endstone/src/server.rs` | `Server` and `ServerBuilder` (plugins). Accept loop, the console reader (stdin thread), Ctrl+C, `/stop` and graceful shutdown. |
| `endstone/src/attachment.rs` | `Attachments` (type map) and the `attach`/`get`/`get_mut`/`detach` methods on `Player`, `Instance` and `Entity`. |
| `endstone/src/entity/mod.rs` | `Entity`, `EntityId`, `EntityRef` (a player or an entity), `EntityType` (the generated registry), `Entities` (`ctx.entities`), `EntityBehavior`, `Equipment`, `Animation`, `SpatialGrid`, and `Tracked` (the sync state that players and entities share). |
| `endstone/src/entity/meta.rs` | `Metadata` (values and changed indexes), `EntityFlag`, `Pose`, the base metadata indexes. |
| `endstone/src/entity/track.rs` | The packets of the sync pass: Spawn Entity with metadata and equipment, movement deltas (1/4096 block, no drift), Entity Position Sync, head rotation, velocity, animations, swings. |
| `endstone/src/network/mod.rs` | `ConnectionId`, `ConnectionHandle`, `Inbound`, `Outbound`. |
| `endstone/src/network/connection.rs` | Per-connection task: handshake (also the transfer intent), status, login (with the login timeout), play loop (split read and write halves, the packet guard, the kick message, skip of packets that sandstone cannot read). |
| `endstone/src/network/login.rs` | LOGIN (the sandstone `begin_login` and `finish_login` steps, or the proxy forwarding) and CONFIGURATION: `GameProfile`, `Handshake`, transfer, name, ban, whitelist, full and duplicate checks. |
| `endstone/src/network/proxy.rs` | Velocity modern forwarding (HMAC-SHA256, version 1) and the legacy BungeeCord format: `parse_velocity`, `parse_legacy`, `encode_velocity` (for tests and test clients). |
| `endstone/src/network/guard.rs` | `PacketGuard` (packets and invalid packets in each second) and `validate` (positions, rotations, click positions, string lengths, plugin message and cookie sizes, with the vanilla limits): kick or drop. |
| `endstone/src/game/metrics.rs` | `TickMetrics` (`ctx.metrics()`): last, mean and longest tick time and TPS of the last 100 ticks, slow ticks, received packets. The "Can't keep up!" warning (at most one in 15 s). |
| `endstone/src/player/cookie.rs` | The Transfer and Cookie API on `Player`: `send_to_server`, `was_transferred`, `store_cookie`, `request_cookie`, `CookieError`. |
| `endstone/src/game/mod.rs` | `Game` tick loop, `GameContext` (`events`, `scheduler`, `resources`, `placement_rules`, `saved_attachments`), the command queue (`transfer`), packet dispatch, `PlayerMove`, keep-alive. Player data load before `PlayerPreJoin` and save at leave. The shutdown: disable plugins, `save_all`, kick, wait for the saves. |
| `endstone/src/game/save.rs` | `ctx.save_instance`, `ctx.save_players`, `ctx.save_all`, `ctx.set_player_store`, the autosave, `InstanceSave`/`InstanceSaved`. Copies on the game thread, writes on `spawn_blocking` (one job at a time for each instance), pending copies for loads during a save. |
| `endstone/src/game/block.rs` | Block break (`BlockBreak`) and place (`BlockPlace`) by players, reach checks, block change acknowledgements, `update_neighbors`. The end-of-tick passes: block sync, chunk view and chunk send, chunk unload. |
| `endstone/src/game/entity.rs` | `spawn_entity`, `remove_entity`, `transfer_entity`, `mount`, `dismount`, the protocol entity ID allocator, the behavior ticks, Player Info (join, leave, game mode, latency, list name), the entity packets from clients (Interact, Attack, Punch, Player Command, Player Input, Client Information), and the end-of-tick sync pass (visibility, spawn, remove, updates, `EntityEnterView`/`EntityLeaveView`). The milestone 5 benchmark test. |
| `endstone/src/game/inventory.rs` | `ctx.open_menu`, `ctx.close_menu`, the inventory packets from clients (Click Container, Close Container, Set Creative Mode Slot, Use Item, the drop and swap-hands keys), `InventoryClick`, `ItemUse` and `PlayerDropItem`, one item used for each survival block place, and the end-of-tick inventory pass (player equipment and changed slots). Tests in `game/inventory/tests.rs`. |
| `endstone/src/game/join.rs` | Puts a new player in its instance. `transfer`: Respawn for a new dimension type, or chunks, teleport and unload for the same type. |
| `endstone/src/player/mod.rs` | `Player`, `PlayerId`, `Players` (`SlotMap` and a `ConnectionId` map), `Vec3`, `Location`, `Hand`. The inventory, the open menu and the window sync state, `set_held_slot`, `item_in_hand`. The entity state of the player: metadata (sneak, sprint, skin parts), hand equipment, the visible and hidden players and entities, latency, list name. |
| `endstone/src/player/gamemode.rs` | `GameMode`. |
| `endstone/src/item.rs` | `ItemStack` (item, count, component patch) and the component API (name, item name, lore, glint, custom model data, item model, custom data, max stack size, raw components), stack sizes and equipment slots from the generated tables, the protocol form, the hashed compare, and the vanilla NBT form (some components only). |
| `endstone/src/inventory/mod.rs` | `PlayerInventory` (46 window slots, cursor, held slot, `add_item`, `count_items`, `remove_items`) and the `slot` constants. |
| `endstone/src/inventory/click.rs` | `ClickType`, `DragKind` and the vanilla click rules (pickup, shift-click, number keys, middle click, drop, drag, double click) for the player window and for menu windows. |
| `endstone/src/inventory/menu.rs` | `Menu` (chest 1 to 6 rows, 3x3, hopper; read-only; click and close handlers), `MenuKind`, `MenuClick`. |
| `endstone/src/inventory/sync.rs` | The slots that the client has (vanilla remote slots), state IDs, full and partial window sync. |
| `endstone/src/player/store.rs` | `PlayerStore` trait, `SavedPlayer`, `SavedAttachment` and `SavedAttachments` (the attachment types that the store saves). |
| `endstone/src/instance/mod.rs` | `Instance` (with its `entity_grid`), `InstanceId`, `Instances` (`SlotMap`, `by_name`), `SpawnPoint`, `SavePolicy`. Loaded chunks, `load_chunk` (pending saves first, then the loader, then the generator), `get_block`, `set_block`, block change packets, unload of unused chunks into a save batch. `with_lighting`, `sky_light`, `block_light`, the light of a chunk before its first send, Update Light packets. |
| `endstone/src/instance/chunk.rs` | `ChunkPos`, `Chunk` and `Section` (the block model), changed-block tracking (also the changes that can change the light), the save flag, chunk packet data (to and from). |
| `endstone/src/instance/light.rs` | The light engine: `Lighting` (`Calculated`, `FullBright`), the sky and block light of each lit chunk (`LightStore`), the first light of a chunk (sky columns, emitters, borders with lit neighbors), updates after block changes (remove, then add), the light data of chunk and Update Light packets. |
| `endstone/src/instance/block.rs` | `BlockPos`, faces, block state lookup (name, properties, `with_property`), item names and `block_for_item`. |
| `endstone/src/instance/view.rs` | `ChunkView` and `ChunkTracker`: the chunks of each client, and the vanilla chunk send speed (Chunk Batch Received). |
| `endstone/src/instance/map.rs` | The Endstone map format (`.emap`): a single file with block and biome palettes by name, zlib compressed. `encode`, `decode` (other dimension heights are cut or filled with air). |
| `endstone/src/instance/template.rs` | `InstanceTemplate`: a map in memory (from code, a map file, an instance or a loader). `read_map`, `write_map`, `set_block`. |
| `endstone/src/instance/schematic.rs` | `Schematic` (Sponge versions 1, 2 and 3, blocks only), `PasteOptions`, the `BlockWriter` trait (instances and templates). |
| `endstone/src/instance/loader.rs` | `ChunkLoader` trait (load on the game thread, save on a blocking thread, `&self`, `Sync`) and `MemoryChunkLoader`. |
| `endstone/src/instance/placement.rs` | `BlockPlacementRule` trait and `PlacementRules` (`ctx.placement_rules`). |
| `endstone/src/instance/dimension.rs` | `DimensionKey` and `DimensionType` (overworld, nether, end). |
| `endstone/src/instance/generator.rs` | `ChunkGenerator` trait (fills a `Chunk`), `FlatGenerator`, `VoidGenerator`. |
| `endstone/src/event/mod.rs` | `Event`, `Cancellable`, `EventBus` (`ctx.events`), `Priority`, `Filter`, `ListenerBuilder`, `GameContext::fire`. |
| `endstone/src/event/types.rs` | The core events: `PlayerPreJoin`, `PlayerJoin`, `PlayerLeave`, `PlayerMove`, `PlayerChat`, `PlayerCommand`, `PacketIn`, `BlockBreak`, `BlockPlace`, `InstanceTick`, `ServerTick`, `InstanceSave`, `InstanceSaved`, `AsyncComplete<T>`, `EntityEnterView`, `EntityLeaveView`, `PlayerInteractEntity`, `PlayerAttackEntity`, `PlayerSwing`, `PlayerToggleSneak`, `PlayerToggleSprint`, `InventoryClick`, `ItemUse`, `PlayerDropItem`, `CookieReceived`. |
| `endstone/src/command/mod.rs` | `Commands` (`ctx.commands`): the command tree, `literal`/`argument` builder, permissions, parse, suggestions, the Commands packet for each player, `execute_command`, `set_permission_level`. |
| `endstone/src/command/argument.rs` | `ArgumentType` (bool, integer, float, word, quoted, greedy, player, position, enum): read, client parser, default suggestions. |
| `endstone/src/command/builtin.rs` | The engine commands: `/list`, `/kick`, `/stop`, `/tps`. |
| `endstone/src/text.rs` | The text API: re-exports the sandstone `TextComponent` (with its builder methods), `TextColor`, `ClickEvent` and `HoverEvent`. |
| `endstone/src/scheduler.rs` | `Scheduler` (`ctx.scheduler`): `run_later`, `run_every`, `cancel`, `spawn_async`, `spawn_async_then`. |
| `endstone/src/plugin/` | `Plugin` trait (`on_enable`, `on_disable`), `PluginManager`, `LoggingPlugin`. |
| `endstone-vanilla/src/lib.rs` | `VanillaPlugin::open` (holds `session.lock`, reads `level.dat`) and the `VanillaLevel` resource: the three vanilla dimensions as instances with Anvil loaders, names and `SavePolicy::Autosave`, the player store, `level.dat` at each save of the overworld and at stop. |
| `endstone-vanilla/src/commands.rs` | The vanilla `/tp` and `/gamemode` commands. `VanillaPlugin` adds them. |
| `endstone-vanilla/src/storage/mod.rs` | `LevelStorage` (vanilla 26.x folders), gzip NBT files (temporary file, then rename). |
| `endstone-vanilla/src/storage/anvil.rs` | `AnvilChunkLoader`: region files through the sandstone Anvil code. A save keeps unknown tags and unchanged block entities of the old chunk. |
| `endstone-vanilla/src/storage/level_dat.rs` | `LevelData` (spawn, time, seed, other tags kept) and `SessionLock`. |
| `endstone-vanilla/src/storage/player_data.rs` | `PlayerData` (vanilla tags, the inventory as `Inventory`, `equipment` and `SelectedItemSlot`, other tags kept, `endstone:attachments`) and `PlayerDataStorage`, which is the vanilla `PlayerStore`. |
| `examples/hello_world.rs` | The smallest server: one flat instance and a welcome message. `cargo run --example hello_world`. |
| `examples/events.rs` | Listeners, cancel, priorities, instance and player filters, attachments, `run_later`. |
| `examples/commands.rs` | Literals, enum and player arguments, a greedy argument, command errors, clickable text. |
| `examples/instances.rs` | A lobby, an arena and an end-type instance, and `/join` to move between them. |
| `examples/blocks.rs` | `set_block`, a protected square (cancelled break and place), a log placement rule. |
| `examples/entities.rs` | A zombie with a behavior and equipment, a named armor stand, a chicken on a pig. |
| `examples/menus.rs` | A tagged compass that opens a read-only menu, click actions, a locked item. |
| `examples/templates.rs` | A map file, three instances from one template, `/reset`. |
| `examples/vanilla.rs` | `VanillaPlugin` and `LoggingPlugin`. `cargo run --example vanilla`. |
| `testbeds/two_instances.rs` | Milestone 1 and 3 test: `/go a`, `/go b` (same dimension type), `/go end` (other type), `/where`. `/go` uses an enum argument with server suggestions. |
| `testbeds/spawn_protection.rs` | Milestone 2 test: cancels moves out of a 16-block area. Also a MONITOR listener, a player-filtered chat listener and `run_later`. |
| `testbeds/blocks.rs` | Milestone 4 test: a protected square (cancelled break and place), a log placement rule, `/chunks`. |
| `testbeds/entities.rs` | Milestone 5 test: a zombie with a behavior (walks in a circle, glows on right-click, critical hit particles on hit), a named armor stand, a chicken on a pig, `/spawn <type>`, `/ride`, `/dismount` (and sneak), `/hide`, `/show`, `/entities`. |
| `testbeds/menus.rs` | Milestone 6 test: a compass that opens a read-only game selector (a click moves the player to another instance, also one with another dimension type), `/kits` (a read-only menu that gives copies), `/box` (an editable hopper menu that keeps its items for each player), a compass that cannot move or drop. |
| `testbeds/templates.rs` | Milestone 7 test: builds an arena template, writes and reads `maps/arena.emap` (and pastes `maps/arena.schem` if it is there), 50 instances, `/arena <1-50>`, `/reset`, `/paste <file>`, `/savemap <name>`, `/where`. |
| `testbeds/lighting.rs` | Milestone 9 test: a closed stone room, a stone roof and a glass roof, `/room`, `/out`, `/torch`, `/light` (the server light at your feet), `/go calc|bright` (the same map with `Lighting::FullBright`). |
| `testbeds/walker_bot.rs` | A headless offline test client (sandstone): joins, walks in a circle, sneaks and punches, and logs the players that it sees and their movement packets. |
| `testbeds/status_ping.rs` | Pings a server and prints the status. |
| `testbeds/network.rs` | Milestone 8 test server: `/info` (address, UUID, skin, transferred), `/send <host> <port>`, `/cookie set|get`, `/lag <ms>`. Port and `--no-transfers` from the arguments. |
| `testbeds/bad_client.rs` | Milestone 8 test client: modes `flood`, `nan`, `far`, `garbage`, `big`, `bomb`, `good`, `slow`, `badname`, `transfer`, and a fake proxy (`velocity <secret>`, `legacy`). Prints a `RESULT` line. |
| `testbeds/Cargo.toml` | One binary for each test: `cargo run -p endstone-testbeds --bin <name>`. |

## Done work

- **Base (old step 0).** `cargo run` starts the server. The server list shows the MOTD and the
  player count. A client can join a superflat world and stays connected (keep-alive works).
- **Player identity and login control (old step 2).** Mojang UUID in online mode, offline UUID
  (`OfflinePlayer:<name>`, UUID v3) in offline mode. Full, banned, not-whitelisted and
  duplicate logins get a clear Login Disconnect message. `Player::kick(reason)` works.
- **Worlds and player data (part of old step 5).** One `World` for each dimension. The three
  vanilla dimensions are sent in Login (play). Player data is saved at leave, every 6000 ticks
  and at shutdown, and is used again at join. Milestone 1 changes `World` into `Instance` and
  moves the vanilla part to `endstone-vanilla`.
- **Milestone 1: Core model.** Done 2026-11-26. Workspace with `endstone`, `endstone-vanilla` and
  `examples`. `Instances` and `Players` are `SlotMap`s with generational IDs. `Attachments` on
  `Player` and `Instance`. A command queue with `ctx.transfer`. The `on_player_pre_join` hook
  selects the first instance; the core has no default world. Tested with a real 26.3 client:
  `/go a`, `/go b`, `/go end` and back, with no client errors.
- **Milestone 2: Events and scheduler.** Done 2026-11-26. `EventBus` in `ctx.events` with
  priorities, cancel, player and instance filters, and add or remove during an event. Player
  listeners are removed at leave. The old `Plugin` event methods are removed. Scheduler with
  `run_later`, `run_every`, cancel and `spawn_async`. Tests check the priority order, cancel,
  filters, `PlayerMove` cancel and the scheduler. Tested with a real 26.3 client: the
  `spawn_protection` example stops the player at 16 blocks, and the player can walk back.

- **Milestone 3: Chat and commands.** Code done 2026-11-27. Chat with `PlayerChat` (recipients,
  display text, cancel), vanilla chat checks (length, illegal characters). Command tree in
  `ctx.commands` with typed arguments, permissions (`ServerConfig::operators`, levels 0 to 4),
  server suggestions and the Commands packet for each player. `PlayerCommand` event. Console
  commands from stdin. `/list`, `/kick`, `/stop` in the core, `/tp` and `/gamemode` in
  `endstone-vanilla`. Text API. Tested with one real 26.3 client: chat, `/list` from the game
  and the console, tab-completion of `/go`, red argument errors, `/stop` from the console.
  Click actions and hover text (text, item, entity) use the sandstone fields; tested with a
  real client (hover tooltip, click puts the command in the chat input). Open: the chat test with
  two real clients (unit tests cover two players).

- **Milestone 4: Chunks and blocks.** Done 2026-11-27. Chunks in each instance (`Chunk`,
  `get_block`, `set_block`), a `ChunkLoader` trait, generators that fill a `Chunk`. A sync pass
  at the end of the tick sends Block Update or Update Section Blocks to the players that have the
  chunk, then the block change acknowledgements. Each player has a chunk view that moves with
  the player, with the vanilla send speed (Chunk Batch Received). Chunks that no player uses
  unload every 20 ticks, but a changed chunk stays loaded until milestone 4.5 saves it.
  `BlockBreak` and `BlockPlace` (cancelable, with reach checks). `BlockPlacementRule` and
  `ctx.placement_rules`, with neighbor updates. Tested with a real 26.3 client (`blocks`
  example): flights of 425 blocks east and diagonal into negative X and Z with no gaps (441 of
  441 chunks), old chunks unload on the server, cancelled break and place leave no ghost block,
  the log rule sets the axis, and the changes are still there after the client unloads and
  gets the chunks again. Later (2026-11-27, with the sandstone block hardness and collision
  shapes): survival breaks hardness 0 blocks at once and never breaks hardness -1 blocks, and a
  block with no collision (a torch) can go in a player. Open: the dig time is not checked
  (hardness, tool, Efficiency, Haste), vanilla rules in `endstone-vanilla`.

- **Milestone 4.5: World, chunk and player saving.** Done 2026-11-27. A save flag on each chunk
  (separate from the sync changes). `SavePolicy` (`Never` default, `OnUnload`, `Autosave`). The
  game loop copies changed chunks, and `spawn_blocking` writes them, one job at a time for each
  instance. Loads read pending copies first. A failed save keeps the flag (an unloaded chunk comes
  back into memory). A chunk that did not load is never saved. `ctx.save_instance` (in place of
  `instance.save()`, because a save needs the scheduler) and `ctx.save_all`, `InstanceSave` and
  `InstanceSaved`. The shutdown saves and waits. `PlayerStore` in the core with
  `SavedAttachment`; an instance has a `name` that the store saves. `endstone-vanilla`:
  `AnvilChunkLoader` (sandstone region code), `level.dat`, `session.lock`, the vanilla player
  data as the `PlayerStore`. `MemoryChunkLoader` for tests. Tested with a real 26.3 client
  (`vanilla` example, test folder): break and place blocks in 3 chunks, `/tp` 400 blocks away
  (3 chunks saved at unload), `/stop`, restart: the blocks, the position, the rotation and creative
  mode were the same. Only the overworld region files were written. A unit test checks that the
  autosave of 1024 changed chunks takes less than 50 ms of the tick. Open: a `Never` instance keeps
  its changed chunks in memory (they do not unload); light and heightmaps are not saved (vanilla
  calculates them); block entities are not in the Endstone block model.

- **Milestone 5: Entities and visibility.** Done 2026-11-27. One `Entity` struct with private
  fields and setters, `EntityBehavior` (tick, interact, attack), `Attachments` on entities. All
  entities are in one `ctx.entities` `SlotMap` (not one map for each instance, as "Design without
  ECS" said), so an `EntityId` stays the same when an entity moves to another instance; each
  instance has a `SpatialGrid` with one bucket for each chunk (players and entities). One protocol
  entity ID allocator for players and entities (IDs are never used again). An `EntityRef` is a
  player or an entity, so visibility, passengers and events treat both the same. The sync pass
  at the end of the tick: each player sees the targets in the same instance whose chunk the client
  has and that are at most `min(target view distance, server view distance)` chunks away, and that
  it did not `hide`. New targets get Spawn Entity, metadata and equipment in a bundle, then the
  passengers; old targets get Remove Entities; the others get only their changes (movement deltas
  in 1/4096 block with no drift, Entity Position Sync for far moves and teleports, head rotation,
  velocity, metadata, equipment, animations, swings, passengers). `EntityEnterView` and
  `EntityLeaveView`. Player Info Update at join (all players to the new player, the new player to
  all), game mode, latency (from keep-alive) and list name changes, Player Info Remove and
  Remove Entities at once at leave. Sneak (Player Input), sprint (Player Command), swing (Punch),
  skin parts (Client Information, also the one from CONFIGURATION), hand items as equipment.
  `PlayerInteractEntity`, `PlayerAttackEntity` (cancelable; reach checked), `mount`/`dismount`.
  Benchmark (unit test `benchmark_1000_entities_20_viewers`): 1000 entities that move and turn
  each tick, 20 viewers, 40 000 packets each tick. Release build: average 9.5 ms, slowest 17 ms of
  game thread time for each tick, so 20 TPS holds. A debug build needs about 50 ms. The main cost
  is the copy of each `Packet` (600 bytes) into the channels; if it becomes a problem, make the
  large packet variants smaller in sandstone or send shared packets (`Arc`), before any ECS.
  Tested with a real 26.3 client and the `walker_bot` client (`entities` example): each sees the
  other join, move, turn, sneak, sprint and swing; the bot left and the client removed it and its
  player list entry; the real client saw the zombie walk with its helmet and sword, the armor
  stand name, the chicken on the pig, rode the pig with `/ride`, `/hide` and `/show` worked, and a
  right-click and a hit on a villager gave the events. No warnings in the client log. Open: the
  core does not move passengers with their vehicle and has no vehicle controls; entities are not
  saved; no physics or collision for entities; the entity equipment uses item IDs only (milestone
  6).

- **Milestone 6: Inventories and menus.** Done 2026-11-27. `ItemStack` with a component patch and
  a component API (name, item name, lore, glint, custom model data, item model, custom data, max
  stack size, raw components). Stack sizes and armor slots come from new generated tables in
  sandstone (`ITEM_MAX_STACK_SIZES`, `ITEM_EQUIPMENT_SLOTS`, from the 26.3 component report).
  `PlayerInventory` with the 46 window slots, the cursor and the held slot. The server does each
  click with the vanilla rules (pickup, shift-click with armor, number keys and off hand, middle
  click, drop, drag, double click), then compares with the prediction of the client (the vanilla
  remote slots; item, count and component types, because the server cannot make the component
  hashes) and sends only the slots that are different. An old state ID or a cancelled click sends
  the whole window. `Menu` (chest 1 to 6 rows, 3x3, hopper) with a click handler, a close handler
  and a read-only option. `InventoryClick`, `ItemUse` and `PlayerDropItem` (cancelable). Creative
  slots (count checked), the drop and swap-hands keys, one item used for each survival block
  place, crafting grid and cursor back into the inventory at close and at leave, player equipment
  (hands and armor) from the inventory, the inventory sent again after a Respawn. The inventory
  and the held slot are in `SavedPlayer` and in the vanilla player data. Tested with a real 26.3
  client (`menus` example): the compass opened the read-only selector, a click moved the player to
  Arena A and then to Arena B (end type, Respawn) with an empty cursor and the same inventory.
  Kits, right-click split, drag over three slots, double click, shift-click to the head slot,
  number key swap, Q, F, a cancelled click and a cancelled drop all ended with the same items on
  the client and the server. The `/box` menu kept its items. No warnings in the client log. Found
  and fixed in sandstone: the item component IDs, the hashed slot format of Click Container, and
  the Player Action status IDs (26.3 added two values, so the drop and swap keys and the survival
  break status were read wrong). Open: only some components go to NBT (the others are lost at
  save); sandstone cannot read some components (for example `use_effects`), and a packet that
  sandstone cannot read closes the connection (milestone 8); no recipes, so the crafting result is
  always empty; the swap-hands key has no event; menus of other types (anvil, furnace, merchant)
  are not in the core; survival block breaking must be tested again with the new status IDs.

- **Milestone 7: World formats and templates.** Done 2026-11-27. A full section is an
  `Arc<[u16; 4096]>` (copy on write), so a chunk copy shares the block arrays, and the first change
  copies one section (this also makes the save copies cheap). The Endstone map format (`.emap`,
  `instance::map`): block states and biomes by name (so a map stays correct after a version update),
  one value for a uniform section, local palettes with byte indices, zlib. `InstanceTemplate` from
  code, a map file, an instance or a loader (an Anvil world through `AnvilChunkLoader`).
  `Instance::from_template` and `with_template`: the load order is pending saves, loader, template,
  generator. `Instance::reset` makes each loaded chunk the same as the template (or the generator)
  and records only the blocks that are different, so the sync pass sends them; sections that still
  share the template array are not compared. Sponge schematics (versions 1, 2, 3; blocks only;
  unknown blocks become air and are listed) with `paste` into an instance or a template. Unit tests:
  50 instances of a 256-chunk template with all chunks loaded in 28 ms (debug) and 11 ms (release);
  2000 changes and a reset give the template blocks back and the same number of block changes for
  the clients; a 256-chunk map (17 KB) reads in 2 ms (release). Tested with a real 26.3 client
  (`templates` testbed): the client got the template blocks, 80 broken blocks came back at `/reset`
  (1 ms) with no air left on the client, arena 2 had none of the changes of arena 1, and arena 1 kept
  its 48 changes after the player left until its reset; `/savemap` wrote 441 chunks. No warnings in
  the client log. Open: block entities, entities and light are not in the map format or in
  schematics; a reset does not change chunks that a loader saved; `/paste` of a real WorldEdit file
  was not tested with a client (unit tests build v2 and v3 files).

- **Milestone 8: Network safety and proxy support.** Code done 2026-11-28. Velocity modern
  forwarding (the server sends a Login Plugin Request on `velocity:player_info`, checks the
  HMAC-SHA256 signature with `proxy.velocity_secret`, and uses the forwarded address, UUID and
  properties) and the legacy BungeeCord format (the handshake address). With forwarding, the
  authenticator is not used. A direct client on a forwarding server gets the Velocity or BungeeCord
  message. Limits for each connection (`[limits]`): 500 packets in one second, 8 MiB for one packet
  after decompression (sandstone `set_max_packet_size`; a compressed packet must have the length in
  its Data Length field, so a zlib bomb is refused), 10 invalid packets in one second, a 30 s login
  timeout. A packet that sandstone cannot read is now dropped (its frame was read in full), not the
  end of the connection (the open item of milestone 6). The guard on the connection task kicks for
  NaN or very large positions and rotations, and for strings and data longer than the vanilla
  decoders allow (sign lines, books, locale, suggestions, plugin messages, cookies); it drops click
  positions outside the block and long renames. The vanilla name check (1 to 16 characters, no
  spaces or control characters). Transfers: `accepts_transfers` (default false, "Transfers are
  disabled"), `Player::send_to_server`, `was_transferred`. Cookies: `store_cookie`, `request_cookie`
  and `CookieReceived`. Graceful shutdown was already done (milestone 4.5: plugins disabled, save,
  "Server closed", wait for the saves). `TickMetrics` and the "Can't keep up!" warning, `/tps`.
  Tested with the `network` testbed and `bad_client`: flood, garbage, NaN, far, big and bomb were
  kicked with the correct reason in the server log, while a good client stayed connected for 60 s;
  a client that stops after the handshake was closed at the login timeout; a bad name and a
  transfer to a server with no transfers were refused. The fake proxy: the right secret joined with
  the forwarded address (203.0.113.9) and UUID, a wrong secret and a direct client were refused;
  legacy forwarding gave 198.51.100.4. With a real 26.3 client: `/cookie set`, `/cookie get`, then
  `/send` to a second server, which showed "Transferred: true" and gave the same cookie back; `/lag
  300` gave the warning. Open: the test behind a real Velocity proxy (the "Done when" test); a
  kicked client that still sends can lose the kick message (the server closes with unread data, so
  the OS resets the connection).

- **Milestone 9: Lighting.** Done 2026-11-28. Sandstone has the light data of each block state
  now: `BlockPhysics.java` reads the light emission, the light dampening, the sky flag and the
  faces that stop light (16 x 16 cells for each face) from the vanilla classes, and the generator
  writes `STATE_LIGHT`, `LIGHT_OCCLUSION_SHAPES` and `STATE_LIGHT_OCCLUSION`
  (`block_physics::light_emission`, `light_dampening`, `propagates_skylight_down`,
  `light_occlusion`). The engine (`instance::light`) uses the vanilla rules: one level less for each
  step (`max(1, dampening)`), sky light 15 goes down with no loss through blocks with dampening 0,
  and two faces that together cover the face stop the light (slabs, stairs). `Lighting::Calculated`
  is the default; `Lighting::FullBright` calculates nothing (sky light 15, or block light 15 in a
  dimension with no sky). A chunk gets its light just before its first send; light goes only into
  lit chunks, and the light at the borders goes across when a neighbor gets its light. Block
  changes (also `reset`) are collected and processed together at the end of the tick; the changed
  sections go to the viewers in Update Light packets after the block packets. Unit tests: a dark
  room lit by a torch and dark again, shadows, glass, leaves, slabs, chunk borders in any order,
  and 1000 random changes in 40 batches give the same light as a full calculation (overworld and
  nether). 441 chunks get their light in 17 ms (flat) and 97 ms (caves with torches) in release.
  Tested with a real 26.3 client (`lighting` testbed): the room had 0 light on the server and on
  the client (F3); with a torch, both had block light 14 and the room was lit; after F3 + A and
  after a rejoin, the screenshots were the same (0 changed pixels); after the torch was broken by
  hand, the server had 0 again; `FullBright` showed the room at full light. No warnings in the
  client log. Open: two faces that each cover only part of one cell are not combined (the vanilla
  engine combines the exact shapes); light that a chunk gave to a neighbor stays after the chunk
  unloads; a chunk that a loader or a template gives has no saved light, so it is calculated each
  time; `set_lighting` after players joined changes only the chunks that they get later.

## Milestone 1: Core model (instances, IDs, attachments) (done)

1. Change the package into a Cargo workspace with `endstone` and `endstone-vanilla`. Move
   `storage/`, `Worlds::vanilla()` and the vanilla join logic to `endstone-vanilla`.
2. Replace `World` and `Worlds` with `Instance` and `Instances` (`SlotMap<InstanceId, Instance>`).
   Many instances can use the same dimension type. A `DimensionKey` is a property of an
   instance, not its ID.
3. Change `players: HashMap<ConnectionId, Player>` to `SlotMap<PlayerId, Player>`, with a map
   from `ConnectionId` to `PlayerId`.
4. Add `Attachments` to `Player` and `Instance`.
5. Add the command queue. Add `ctx.transfer(player, instance, position)`. It uses the Respawn
   packet when the dimension type changes, and a teleport and chunk resend when it does not.
6. Add a join hook: the developer selects the first instance and the spawn position for each
   player (Minestom `AsyncPlayerConfigurationEvent`). There is no default world.

Done when: the `two_instances` example has two flat instances, and a command moves a player
between them with no client errors.

## Milestone 2: Events and scheduler (done)

Note: the bus is a field of `GameContext` (`ctx.events`), so `on_enable(ctx)` registers handlers
with `ctx.events`, and there is no separate `bus` argument. This lets a listener add listeners
while the game runs (for example, a player filter at join).

1. Add an `EventBus` with typed events (`impl Event for PlayerJoin`). A handler has a priority.
   A cancelable event has `cancel()` and `is_cancelled()`. A later handler can see that an
   earlier handler cancelled the event.
2. Let handlers register for one instance or one player only (filters), like a Minestom
   `EventNode`.
3. First events: `PlayerPreJoin` (select the instance), `PlayerJoin`, `PlayerLeave`,
   `PlayerMove` (cancelable), `PlayerChat` (cancelable), `PacketIn` (cancelable, raw),
   `InstanceTick`, `ServerTick`.
4. Change the `Plugin` trait: `on_enable(ctx, bus)` registers handlers. Keep the old methods
   only while they are necessary, then remove them.
5. Add a scheduler: `run_later(ticks, f)`, `run_every(ticks, f)`, cancel by task ID, and
   `spawn_async(future)` that sends its result back to the game loop as an event.

Done when: the `spawn_protection` example cancels moves out of an area with only the public API,
and a test checks the priority order.

## Milestone 3: Chat and commands (code done; see "Done work")

1. Handle chat packets. Fire `PlayerChat`. The default handler broadcasts a
   `SystemChatMessage`. Signed chat is not in scope for now.
2. Add a command system (`command/`): a Brigadier-style tree with literals, typed arguments
   (int, float, string, player, position, enum), suggestions, permissions and a handler.
3. Send the Commands packet so that the client shows tab-completion and argument errors.
4. Add a console reader (stdin) that uses the same command tree.
5. Add only the commands that an engine needs: `/stop`, `/list`, `/kick`. Put `/tp` and
   `/gamemode` in an example or in `endstone-vanilla`.
6. Add a text API (components with color, style, click and hover) for messages.

Done when: two clients can chat, tab-completion works for a plugin command with arguments, and
`/list` works from the game and from the console.

## Milestone 4: Chunks and blocks (done; see "Done work")

1. Add a `ChunkLoader` trait (load and save) and keep `ChunkGenerator` for new chunks. An
   instance has one loader and one generator.
2. Store loaded chunks in the instance (`HashMap<ChunkPos, Chunk>`) with `get_block` and
   `set_block`. `set_block` marks the section dirty. The sync pass sends Block Update or Section
   Blocks Update to the viewers.
3. Track the chunks that each player has loaded. When a player goes into a new chunk, send Set
   Center Chunk, send new chunks and unload old chunks. Use Chunk Batch Received to control the
   speed.
4. Handle block break and block place. Fire `BlockBreak` and `BlockPlace` (cancelable). On
   cancel, send the old block again so that the client does not desync.
5. Add a `BlockPlacementRule` trait for blocks whose state depends on their neighbors (walls,
   fences, stairs). The core has the trait only. The rules go in `endstone-vanilla`.

Done when: a player can fly far in any direction with no gaps, and a cancelled block break does
not leave a ghost block.

## Milestone 4.5: World, chunk and player saving (done; see "Done work")

Milestone 4 adds `ChunkLoader::save`, but nothing calls it yet. The player data save (see "Done
work") is in `endstone-vanilla` only. This milestone makes saving a full system. Minigame
instances often must not save, so saving is optional for each instance.

1. Add a save flag for each chunk. `set_block` sets it. (This flag is not the section dirty flag
   for the sync pass. The sync pass clears its flag each tick; the save flag stays set until
   a save.)
2. Add `SavePolicy` to `Instance`: `Never` (default for minigames), `OnUnload`, or `Autosave`
   (with an interval in ticks). When a chunk with the save flag unloads, give it to the loader
   before you remove it.
3. Do the save work off the game thread. The game loop makes a copy of each changed chunk and
   sends the copies to `ctx.scheduler.spawn_async`. A chunk that is in a save must not load
   again from the old file (keep a list of pending saves and read from it first).
4. Add `instance.save()` and `ctx.save_all()`. At shutdown, call `ctx.save_all()` and wait for
   all pending saves to complete before the process stops. Fire `InstanceSave` (before and after)
   so that plugins can save their own data with it.
5. Add a `PlayerStore` trait in the core (load at pre-join, save at leave, autosave and stop).
   Move the current vanilla player data code behind this trait. Save the position, rotation,
   instance, game mode and attachments that a plugin marks as saved. Milestone 6 adds the
   inventory to the same save.
6. In `endstone-vanilla`: all Anvil work. Anvil region read and write (`.mca`,
   `region/r.X.Z.mca`) as a `ChunkLoader`, a `level.dat` with spawn, time and seed, and
   `session.lock`. Put NBT and region code in sandstone if possible. Also add
   `MemoryChunkLoader` in the core for unit tests.
7. Write each file to a temporary file, then rename it, so that a crash does not leave a
   broken file. Log a save error and keep the chunk flag set, so that the next save tries
   again.

Done when: a player breaks and places blocks in a vanilla (Anvil) world, goes far away so that the
chunks unload, then stops the server. After a restart, all block changes, the player position
and the game mode are the same. An autosave does not make a tick longer than 50 ms. An instance
with `SavePolicy::Never` writes no files.

## Milestone 5: Entities and visibility (done; see "Done work")

1. Add the `Entity` struct, the entity ID allocator, `EntityBehavior`, the spatial grid and
   dirty-flag sync, as in "Design without ECS".
2. Show players to each other: Player Info Update, Spawn Entity, movement, head rotation,
   Remove Entities.
3. Add a view distance for each entity, and `EntityEnterView` and `EntityLeaveView` events.
4. Send metadata, equipment, animations and passengers.
5. Add a benchmark: 1000 entities that move each tick in one instance, with 20 viewers.

Done when: two clients can see each other move, and the benchmark keeps 20 TPS. If it does not,
write down the reason before you change the design.

## Milestone 6: Inventories and menus (done; see "Done work")

1. Add the player inventory: slots, held item, creative inventory action, click container.
   Validate clicks on the server and resync on error.
2. Add `Menu`: a custom inventory window with a handler for each click and an option to make
   it read only. Minigame servers use menus for kits, shops and selectors.
3. Add the item component API (name, lore, custom model data, enchantment glint, custom data).
4. Fire `InventoryClick` and `ItemUse` (cancelable).

Done when: an example shows a read-only selector menu, and a click on an item moves the player
to an instance with no inventory desync.

## Milestone 7: World formats and templates (done; see "Done work")

1. Make a fast single-file format for small maps (similar to Minestom Polar). It loads a full
   map into memory in milliseconds.
2. Add instance templates: load a map once, then make many instances from it with copy on
   write. Add `instance.reset()` to go back to the template.
3. Add schematic read and paste (Sponge schematic format).

Note: Anvil read and write is in milestone 4.5.

Done when: a server makes 50 instances from one template in less than one second, and a reset
removes all block changes.

## Milestone 8: Network safety and proxy support (code done; see "Done work")

1. Add Velocity modern forwarding (and the legacy BungeeCord format) for servers behind a proxy.
2. Add packet rate limits and packet size limits for each connection. Kick a client that sends
   too much.
3. Validate strings (UTF-8, length) and positions (no NaN, no very large values).
4. Add the Transfer and Cookie API, so that a server can send a player to another server.
5. Add a graceful shutdown: kick players with a message, save, call `on_disable`.
6. Watch the tick time. Log a warning when a tick takes too long. Add simple metrics.

Done when: the server works behind Velocity, and a test client that sends invalid or too many
packets is kicked and does not affect other players.

## Milestone 9: Lighting (done; see "Done work")

1. Add an optional light engine (sky light and block light) that updates light when blocks
   change.
2. Let an instance turn off light calculation (full bright) for maps that do not need it.

Done when: a torch placed in a dark room lights the room, and the client shows the correct
light after a reload.

## Milestone 10: Test tools

1. Add `endstone-test` with a headless client made with sandstone: join, move, chat, click,
   break and place blocks, and read the packets that it receives.
2. Add a helper that starts a server on a random port inside `cargo test`.
3. Write tests for the earlier milestones (events, commands, instances, menus).
4. Add CI (fmt, clippy, test) when the tests are stable.

Done when: `cargo test` joins two headless clients, and one client sees a block change that the
other client makes.

## Milestone 11: Optional vanilla modules

Put each module in `endstone-vanilla`. Each module is a plugin that a developer can add or leave
out. Order of value: gravity and collision, damage and death, item drops and pickup, block
placement rules, survival break timing, hunger, day and night cycle, weather, mobs, redstone,
terrain generation. Each one is a large project. Do them one at a time.

## Milestone 12: Script plugins

See the investigation in `docs/plugins.md`. Do this only after the Rust API is stable. Order:
a Lua host (`mlua`, Luau sandbox), then optional WASM. Script hosts use the same events and
actions as Rust plugins.

## Version update process

Endstone supports one game version at a time. To update quickly:

1. Generate packet IDs, registries, block states and item data from the vanilla data reports
   (`java -DbundlerMainClass=net.minecraft.data.Main -jar server.jar --all`). Keep the generator
   in sandstone. Do not use a Fabric mod for data that the reports already give.
2. Keep generated code out of hand-written code, so that an update is mostly "run the
   generator".
3. Write down each update in a short checklist (`docs/updating.md`), so that other people can
   do it. Valence stopped because only one person knew how to do the update.

## Work that belongs in sandstone

Keep a list of gaps that Endstone finds in sandstone. Fix them upstream when possible:

- sNBT is not available yet. The Anvil format is in sandstone (`world::anvil`) and Endstone uses it.
- A data generator from the vanilla data reports (see "Version update process").
- Many component bodies in sandstone are not checked against 26.3. Only the ones that Endstone
  uses (custom data, name, item name, lore, custom model data, glint, max stack size) are tested.

To use a local sandstone copy while you change it, add this to `Cargo.toml`:

```toml
[patch."https://github.com/dec4234/sandstone"]
sandstone = { path = "../ironcraft/sandstone" }
```
