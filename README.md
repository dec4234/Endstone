# Endstone

Endstone is a Rust library for building custom Minecraft Java Edition servers, such as minigames and lobbies. It targets Minecraft 26.3.

## Quick start

Run the example from the workspace root.

```sh
cargo run -p endstone-examples --example hello_world
```

Connect to `localhost:25565` with a Minecraft 26.3 client.

- [Examples](examples/README.md) demonstrate the public API with small servers.
- [Testbeds](testbeds/README.md) contain servers and headless clients for manual testing.

See [PLAN.md](PLAN.md) for project status and remaining work, and [PERFORMANCE.md](PERFORMANCE.md) for the scale benchmark.
