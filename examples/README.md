# Endstone examples

These small servers introduce Endstone's public API. Start with [hello_world.rs](hello_world.rs) for the server and plugin setup.

Run from the workspace root and connect with a supported Minecraft Java Edition client to the address in `endstone.toml` (localhost port 25565 by default).

```sh
cargo run -p endstone-examples --example hello_world
```

| Example | What it demonstrates |
| --- | --- |
| [hello_world](hello_world.rs) | Start a server with a flat world and welcome players. |
| [events](events.rs) | Filter and cancel events, set listener priorities, store player data, and schedule a welcome message. |
| [commands](commands.rs) | Register commands with typed arguments, suggestions, errors, and clickable chat text. |
| [instances](instances.rs) | Move between a lobby, an arena, and the End, and inspect the current world with `/where`. |
| [blocks](blocks.rs) | Set blocks, protect an area, orient placed logs, and inspect chunk streaming with `/chunks`. |
| [vanilla](vanilla.rs) | Open a vanilla-style world with persistent data and vanilla commands. |
| [server_plugins](server_plugins.rs) | Add administration, optional online authentication, and player and NPC skins. |
| [world_generation](world_generation.rs) | Generate the vanilla dimensions from a world seed with the vanilla generators (now the End terrain), and move between them. |
| [player_ui](player_ui.rs) | Show a sidebar, a boss bar countdown, titles, the tab list, teams, sounds, particles, holograms and a dialog form. |

See the [testbeds](../testbeds/README.md) for manual scenarios and headless clients.
