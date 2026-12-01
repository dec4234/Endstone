# Done

- Server startup, login, transfers, Velocity and BungeeCord forwarding, packet limits, and tick metrics.
- Instances, attachments, plugins, events, scheduling, chat, and commands.
- Command permission levels and filtered command trees.
- Chunk streaming, block editing, lighting, and world and player saves.
- Spawn-first chunk delivery with shared encoding, worker threads, and per-tick budgets.
- Map files, instance templates and resets, and Sponge schematic support.
- Entity tracking, physics, ground pathfinding, AI goals, and player NPCs.
- Inventories, item components, and custom menus.
- Item drops and pickups with cancellable events and configurable lifetimes. Nearby item entities merge into one stack, as vanilla does.
- A cancellable swap-hands event (`PlayerSwapHands`).
- Health, damage, custom damage types, death, and respawn.
- Optional vanilla survival, modern and legacy PvP, projectiles, and basic mobs.
- Scoreboards, teams, boss bars, titles, tab lists, sounds, particles, dialogs, and display entities.
- Multi-block placement and vanilla rules for directional, connected, and attached blocks.
- Admin commands, online authentication, and skin support.

# TODO

- Add a reusable headless test client, integration tests, and CI.
- Verify two-client chat, survival breaking, and WorldEdit schematic pasting.
- Finish survival break timing, vanilla block rules, and remaining gameplay modules.
- Improve chunk unloading, lighting persistence and updates, and resets for saved chunks.
- Add block entity and entity persistence, and preserve heightmaps and schematic data.
- Add vehicle controls and passenger movement.
- Improve item component persistence and packet support. Add recipes and more menu types.
- Improve kick message delivery during packet floods.
- See [PLAN2.md](PLAN2.md) and [TODO.md](TODO.md) for the extended backlog.
