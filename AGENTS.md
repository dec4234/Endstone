# Endstone

Endstone is a Rust library for building custom Minecraft Java Edition servers, such as minigames and lobbies. Sandstone handles the protocol, packets, encryption, and login. Endstone targets one Minecraft version at a time.

## Workspace

- `endstone` is the server engine. Optional vanilla mechanics and Anvil storage live in `endstone-vanilla`.
- `endstone-admin`, `endstone-online`, and `endstone-skins` provide administration, online authentication, and skin support.
- `examples/` demonstrates the public API. `testbeds/` contains manual test servers and clients.

## Development

- Always register `ExampleTools` on every server built by an example or testbed. It includes `DebugScoreboardPlugin`. Headless client testbeds connect to a separate server.
- Keep game state on the game loop. Connection tasks exchange packets with it through channels.
- Keep the public API centered on Rust types, typed events, and attachments. Use generational IDs to refer to players, entities, and instances across ticks.
- Use the public API for normal plugin work and reserve raw packet hooks for protocol-level work.
- The workspace currently patches Sandstone to `../ironcraft/sandstone`. Run `cargo test --workspace` with that checkout available.
- See [PLAN.md](PLAN.md) for progress and remaining work.

## Coding Guidelines
- Only use LF line endings
- New functions must handle errors without panicking. Tests and example file main functions may panic.
