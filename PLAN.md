# Endstone implementation plan

Endstone is a Minecraft: Java Edition server framework. It uses
[sandstone](https://github.com/dec4234/sandstone) (from GitHub, not crates.io) for the protocol,
packets, encryption and login.

Do the steps in sequence. Each step has a "Done when" test. Do not start the next step until
the test passes.

## Architecture (step 0, done)

```
TcpListener (server.rs)
   |  one tokio task for each connection
   v
connection.rs: handshake -> status OR login + configuration -> play_loop
   |  Inbound (mpsc)                ^  Outbound (mpsc, through ConnectionHandle)
   v                                |
game/mod.rs: Game loop at config.tps (20). It owns all game state (GameContext).
   |-- game/join.rs: load player data, send Login (play), spawn point, position, chunks
   |-- plugin/ (PluginManager): on_enable, on_disable, on_tick, on_player_join, on_player_leave, on_packet
   |-- world/ (Worlds): one World for each dimension (overworld, the_nether, the_end by default)
   '-- storage/ (LevelStorage): vanilla folder layout, player data files
```

Rules for the architecture:

1. Only the game loop changes game state. Connection tasks only move packets.
2. Connection tasks and the game loop talk only through channels.
3. Do not call `CraftConnection::receive_packet` inside `select!`. It is not cancel safe.
   Use `readable()` and `try_receive_packet` (see `play_loop`).

Files:

| File | Purpose |
|---|---|
| `src/lib.rs` | The core library. Plugin crates and other binaries use it. |
| `src/main.rs` | The default binary: loads config, starts logging, adds plugins, runs the server. |
| `src/config.rs` | `ServerConfig`. Reads `endstone.toml`. Writes a default file if it is missing. |
| `src/server.rs` | `Server` and `ServerBuilder` (worlds, plugins). Accept loop, Ctrl+C and graceful shutdown. |
| `src/network/mod.rs` | `ConnectionId`, `ConnectionHandle`, `Inbound`, `Outbound`. |
| `src/network/connection.rs` | Per-connection task: handshake, status, login, play loop. |
| `src/network/login.rs` | LOGIN and CONFIGURATION: `GameProfile`, offline UUID, ban, whitelist, full and duplicate checks. |
| `src/game/mod.rs` | `Game` tick loop, `GameContext`, packet dispatch, movement, keep-alive, autosave. |
| `src/game/join.rs` | Puts a new player in the world (vanilla `placeNewPlayer`). |
| `src/game/player.rs` | `Player` state: position, rotation, dimension, game mode, teleport. |
| `src/game/gamemode.rs` | `GameMode`. |
| `src/plugin/` | `Plugin` trait, `PluginManager`, built-in plugins. See `docs/plugins.md`. |
| `src/world/mod.rs` | `World`, `Worlds`, `SpawnPoint`, chunk sending. |
| `src/world/dimension.rs` | `DimensionKey` and `DimensionType` (overworld, nether, end). |
| `src/world/generator.rs` | `ChunkGenerator` trait, `FlatGenerator`. |
| `src/storage/` | `LevelStorage` (vanilla 26.x folders), gzip NBT files, `PlayerData`. |

Save folder (`level_name`, default `world/`), the same layout as vanilla 26.x:

```
world/dimensions/<namespace>/<path>/   one folder for each dimension (region files: step 5)
world/players/data/<uuid>.dat          player data: Pos, Rotation, Dimension, playerGameType, OnGround
```

Done when: `cargo run` starts the server, the server list shows the MOTD and player count, a
client can join a superflat world, and the client stays connected (keep-alive works).

## Step 1: Test tools and a clean base (not doing)

1. Add `cargo fmt`, `cargo clippy` and `cargo test` to a CI workflow (GitHub Actions).
2. Add a `rustfmt.toml` that matches sandstone (tabs).
3. Add an integration test that starts the server on a random port and uses a sandstone client
   (`CraftConnection::connect`) to do a status ping.
4. Write a README with how to run and how to write a plugin.

Done when: CI passes and the status test passes.

## Step 2: Player identity and login control (done)

The sandstone `DefaultServerLoginHandler` does not return the player's name or UUID, and it
sends a random UUID in Login Success.

1. Write an Endstone login handler (`src/network/login.rs`). Use the sandstone handler as the
   model. Alternative: change sandstone so `handle_login` returns a `GameProfile`
   (name, UUID, properties). The upstream change is better because other projects can use it.
2. Use the Mojang UUID in online mode. Use the offline UUID (`OfflinePlayer:<name>`, UUID v3)
   in offline mode.
3. Add `name`, `uuid` and `properties` (skin) to `Player`. Send them in `Inbound::Joined`.
4. Before login completes, refuse the player if the server is full, the player is banned, or the
   player is not on the whitelist. Send a Login Disconnect packet with the reason.
5. Refuse a second login with the same UUID (or kick the old session).
6. Add `Player::kick(reason)` that sends `DisconnectPlay` and then `Outbound::Disconnect`.

Done when: the log shows the correct name and UUID, and full, banned and duplicate logins get a
clear message.

## Step 3: Chat and commands

1. Handle chat packets. Broadcast the message as a `SystemChatMessage` to all players.
   (Signed chat is not necessary for a first version.)
2. Add a command system (`src/command/`): a registry of commands with names, arguments,
   permissions and a handler. Let plugins register commands in `on_enable`.
3. Send the command tree (Commands packet) so the client can tab-complete.
4. Add a console command reader (stdin) that uses the same command system.
5. Add built-in commands: `/help`, `/list`, `/kick`, `/stop`, `/tp`, `/gamemode`.
6. Add join and leave messages.

Done when: two clients can chat, and `/list` works from the game and from the console.

## Step 4: Player movement and chunk streaming

1. Add position, rotation, on-ground and gamemode to `Player`.
2. Send Synchronize Player Position at spawn. Handle Confirm Teleportation.
3. Handle the movement packets. Validate them (speed limit, no NaN values).
4. Track the chunks each player has loaded. When a player goes into a new chunk, send
   Set Center Chunk, send new chunks and unload old chunks.
5. Use the client "chunks per tick" answer (Chunk Batch Received) to limit chunk sending speed.
6. Support game mode changes (Game Event packet).

Done when: a player can fly far in any direction and the world keeps loading with no gaps.

## Step 5: World model and storage

Done: `World` and `Worlds` with one world for each dimension; the three vanilla dimensions are
loaded by default and all are sent in Login (play). Player data (position, rotation, dimension,
game mode) is saved at leave, every 6000 ticks and at shutdown, and is used again at join.

1. Make `World` hold loaded chunks in memory (`HashMap<ChunkPos, Chunk>`), with
   `get_block` and `set_block`.
2. Make `ChunkProvider` (or a new `WorldGenerator` trait) generate chunks that are not loaded.
3. Add Anvil (region file) read and write. Note: sandstone lists sNBT and Anvil as TODO. Put the
   NBT and region code in sandstone if possible.
4. Save chunks that changed, at an interval and at shutdown.
5. Move a player between dimensions with the Respawn packet (`Player::change_dimension`).
6. Save a `level.dat` with the world spawn point.

Done when: a world from vanilla loads, and a block change stays after a restart.

## Step 6: Entities and other players

1. Add an entity ID allocator and an `Entity` model (position, velocity, type, metadata).
   Think about an ECS (for example `bevy_ecs` or `hecs`) now, before entity code gets large.
2. Show players to each other: Player Info Update, Spawn Entity, movement, head rotation,
   Remove Entities.
3. Track which players can see which entities (view distance).
4. Send animations (arm swing) and equipment.

Done when: two clients can see each other move.

## Step 7: Blocks and inventory

1. Handle block break (Player Action) and block place (Use Item On). Send Block Update to all
   players that can see the chunk.
2. Add player inventory: slots, held item, creative inventory action, click container.
3. Add item drops and item pickup.
4. Add survival break timing and tool rules later.

Done when: a creative player can build and break blocks, and other players see the changes.

## Step 8: Server life cycle and operations

1. Graceful shutdown: kick players with a message, save worlds, stop plugins (`on_disable`).
2. Watch the tick time. Log a warning when a tick takes too long.
3. Add a `/tps` command and simple metrics.
4. Add config reload.
5. Add operator and permission data files (ops, bans, whitelist).

Done when: Ctrl+C saves the world with no data loss.

## Step 9: Plugin API growth

1. Add more events: chat, command, block break, block place, move, damage. Each event that
   changes state must be possible to cancel.
2. Add a scheduler for plugins (run a task after N ticks, or every N ticks).
3. Give plugins a safe API (`ctx.broadcast`, `ctx.player(id).send_message`) so they do not
   build raw packets.
4. Plugin model: see the investigation in `docs/plugins.md`. Recommended order: stable typed
   Rust API, then a Lua host (`mlua`, Luau sandbox), then optional WASM.

Done when: an example plugin (spawn protection, for example) works with only the public API.

## Step 10: Game mechanics

Add vanilla mechanics in order of value: gravity and collision, health and damage, hunger,
day and night cycle, weather, mobs, redstone, world generation with terrain. Each one is a
large project. Do them one at a time.

## Work that belongs in sandstone

Keep a list of gaps that Endstone finds in sandstone. Fix them upstream when possible:

- `ServerLoginHandler::handle_login` does not return the player profile, and it has no hook to
  refuse a player before Login Success. Endstone has its own copy in `src/network/login.rs`. An
  upstream fix (for example, split `handle_login` into login, configuration and play-entry parts)
  would remove the copy.
- Login Success in `DefaultServerLoginHandler` uses a random UUID.
- `LoginSuccessPacket` has a `session_id` field that is not in the protocol.
- `mojang_api` types (such as `HasJoinedResponse`) are not re-exported from sandstone.
- `receive_packet` is not cancel safe (Endstone uses `try_receive_packet` to avoid this).
- sNBT and Anvil format are not available yet (step 5).
- `CraftConnection` cannot split into read and write halves. A split would let reads and writes
  run in separate tasks.

To use a local sandstone copy while you change it, add this to `Cargo.toml`:

```toml
[patch."https://github.com/dec4234/sandstone"]
sandstone = { path = "../sandstone/sandstone" }
```
