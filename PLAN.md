# Done

- Server startup, login, player transfers, proxy forwarding, packet limits, and tick metrics.
- Instances, attachments, plugins, events, scheduling, chat, and commands.
- Chunk streaming, block editing, lighting, and world and player saves.
- Chunk delivery: the spawn area first, then the view over the next ticks in server-wide prepare and byte budgets, with shared encoded chunk frames and worker threads for chunk reads and encodes.
- Map files, instance templates and resets, and Sponge schematic support.
- Entity tracking, physics, pathfinding, AI goals, and player NPCs.
- Inventories, item components, and custom menus.
- Optional vanilla survival, PvP, and mobs, plus admin, online authentication, and skin support.
- real Velocity forwarding

# TODO

- Add a reusable headless test client, integration tests, and CI.
- Verify two-client chat, survival breaking, and WorldEdit schematic pasting.
- Finish survival break timing, vanilla block rules, and remaining gameplay modules.
- Improve chunk unloading, lighting persistence and updates, and resets for saved chunks.
- Add block entity and entity persistence, and preserve heightmaps and schematic data.
- Add vehicle controls and passenger movement.
- Improve item component persistence and packet support. Add recipes, more menu types, and a swap-hands event.
- Improve kick message delivery during packet floods.
- See [PLAN2.md](PLAN2.md) and [TODO.md](TODO.md) for the extended backlog.
