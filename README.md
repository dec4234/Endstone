# Scaffolding

Scaffolding is a Rust library for building custom Minecraft Java Edition servers, such as minigames and lobbies. It targets Minecraft 26.3.

## Quick start

Run the example from the workspace root.

```sh
cargo run --example hello_world
```

Connect to `localhost:25565` with a Minecraft 26.3 client.

- [Examples](examples/README.md) demonstrate the public API with small servers.
- `crates/scaffolding-core` is the engine. The other crates in `crates/` are bundled plugins: `scaffolding-vanilla`, `scaffolding-admin`, `scaffolding-online`, `scaffolding-skins`, `scaffolding-daylight`, `scaffolding-pictures` and `scaffolding-debug`.
- [Testbeds](tools/testbeds/README.md) contain servers and headless clients for manual testing.

## Crate features

Add `scaffolding` to your server. The engine is always on. Turn on other parts with crate features:

| Feature | What it adds |
| --- | --- |
| `velocity` (default) | Velocity modern forwarding. |
| `timings` (default) | `/timings`, the HTML timings reports, and the timings web server (report viewer, HTTP API). |
| `debug` (default) | `scaffolding::debug`: the debug scoreboard. |
| `rcon` | The RCON server and the query server. |
| `admin` | `scaffolding::admin`: the operator commands that vanilla does not have (`/broadcast`, `/tempban`). |
| `online` | `scaffolding::online`: online mode with Mojang authentication. |
| `skins` | `scaffolding::skins`: skins for players and NPCs. |
| `daylight` | `scaffolding::daylight`: a daylight cycle with a day length and a night length that you set. |
| `pictures` | `scaffolding::pictures`: `/picture`, maps with custom images and images from URLs. |
| `vanilla` | `scaffolding::vanilla`: the vanilla folder layout, Anvil storage, player data, and survival. |
| `world-generation` | Vanilla terrain, biomes, features, structures, and `/locate`. |
| `mobs` | Vanilla mobs, their AI and spawning. |
| `blocks` | Vanilla block placement rules. |
| `pvp` | Vanilla combat, armor, and projectiles. |
| `testing` | `scaffolding::testing`: tools for plugin tests. |
| `full` | All of the above. |

See [PLAN.md](PLAN.md) for project status and remaining work, and [PERFORMANCE.md](PERFORMANCE.md) for the scale benchmark.
