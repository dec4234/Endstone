# Scaffolding testbeds

Testbeds are runnable servers and headless clients for manually checking Scaffolding behavior. Each linked source file starts with a scenario and the commands to try.

Run a server from the workspace root, then connect with a supported Minecraft Java Edition client at the address used by that testbed. The default port is 25565. Use a second client for multiplayer checks.

```sh
cargo run -p scaffolding-testbeds --bin entities
```

| Server | What to check |
| --- | --- |
| [ai](ai.rs) | Custom goals and controls, NPC facing and interactions, hostile mobs, and pets. |
| [entities](entities.rs) | Visibility, equipment, mounting, collision and knockback, damage, death, and respawn. |
| [lighting](lighting.rs) | Block light and skylight, chunk refreshes, and full-bright versus calculated lighting. |
| [menus](menus.rs) | A protected hotbar selector, read-only kit menus, and a per-player editable hopper menu. |
| [mobs](mobs.rs) | Vanilla mob goals, natural spawning, drops, breeding, and interactions. |
| [network](network.rs) | Proxy forwarding, transfer policy, cookies, and tick metrics. |
| [pathfinding](pathfinding.rs) | Maze and obstacle navigation, replanning after block changes, and search budgets. |
| [player_bots](player_bots.rs) | Server-side player NPC load test with an adjustable crowd. Use `--release` for timing. |
| [scale](scale.rs) | The scale benchmark: 10 flat instances, logs of TPS, tick time, memory, and CPU, the timings report, and the timings web server on port 9225 (the report viewer and the timings API). Use `--release`. See [PERFORMANCE.md](../../PERFORMANCE.md). |
| [pvp](pvp.rs) | Modern and legacy melee, projectiles, shields, and totems. |
| [survival](survival.rs) | Environmental damage, food, status effects, difficulty, and hurt cooldown. |
| [templates](templates.rs) | Map round-trips, schematic pasting, and resetting independent arena copies. |

| Headless client | What to check |
| --- | --- |
| [bad_client](bad_client.rs) | Login and packet rejection with the network testbed. |
| [bot_swarm](bot_swarm.rs) | Many bots that walk, chat, and break blocks, with login, chunk, chat, and block latency. Use it with `scale`. |
| [status_ping](status_ping.rs) | Server-list status response. |
| [walker_bot](walker_bot.rs) | Player movement and visibility with an offline test server such as `entities`. |

| Tool | What it does |
| --- | --- |
| [worldgen_reference](worldgen_reference.rs) | Downloads the vanilla 26.3 server, makes reference worlds at fixed seeds, and compares a generator (`flat`, `void`, or `vanilla`) with them stage by stage. Needs Java 25 or later and `--accept-eula`. `compare --dimension <name>` checks one dimension. `bench` measures generation and compares finished Overworld chunks across worker counts and request orders. |

For small public API demos, see the [examples](../../examples/README.md).
