# Scaffolding

Scaffolding is a Rust library for building custom Minecraft Java Edition servers, such as minigames and lobbies. Sandstone handles the protocol, packets, encryption, and login. Scaffolding targets one Minecraft version at a time.

## Workspace

- The root package `scaffolding` is the facade crate. It re-exports `scaffolding-core` and each bundled plugin crate as a module behind a crate feature (`debug`, `admin`, `online`, `skins`, `daylight`, `pictures`, `vanilla`). The `full` feature turns on all features.
- `crates/scaffolding-core` is the server engine. Keep it free of optional gameplay. Put engine options (`velocity`, `timings`, `rcon`, `testing`) behind its features.
- `crates/` also holds the bundled plugin crates. Each one uses only the public API of `scaffolding-core`:
  - `scaffolding-vanilla`: vanilla mechanics, Anvil storage, and the vanilla commands (with bans, operators and the whitelist), with the features `world-generation`, `mobs`, `blocks` and `pvp`.
  - `scaffolding-admin`, `scaffolding-online`, `scaffolding-skins`: operator commands that vanilla does not have, online authentication, and skin support.
  - `scaffolding-daylight`: the daylight cycle, with a day length and a night length that you set.
  - `scaffolding-pictures`: `/picture`, maps with custom images, walls of maps, live maps and images from URLs.
  - `scaffolding-debug`: the debug scoreboard.
- `examples/` are the examples of the root package and demonstrate the public API. Examples that need optional features list them in `required-features`.
- `tools/example-tools` has `ExampleTools`. `tools/testbeds/` contains manual test servers and clients.
- Add a new optional part as a crate feature, or as a new crate in `crates/` with a matching feature in the root `Cargo.toml`.

## Development

- Always register `ExampleTools` on every server built by an example or testbed. It includes `DebugScoreboardPlugin`. Headless client testbeds connect to a separate server.
- Keep game state on the game loop. Connection tasks exchange packets with it through channels.
- Keep the public API centered on Rust types, typed events, and attachments. Use generational IDs to refer to players, entities, and instances across ticks.
- Use the public API for normal plugin work and reserve raw packet hooks for protocol-level work.
- The workspace currently patches Sandstone to `../ironcraft/sandstone`. Run `cargo test --workspace` with that checkout available.
- To measure the performance of a running server, set `[timings] port` and use the timings HTTP API: `curl -X POST http://127.0.0.1:<port>/api/reset`, then `curl http://127.0.0.1:<port>/api/summary` or `/api/report` (JSON). See [PERFORMANCE.md](PERFORMANCE.md).
- See [PLAN.md](PLAN.md) for progress and remaining work.

## Coding Guidelines
- Only use LF line endings
- New functions must handle errors without panicking. Tests and example file main functions may panic.
