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
- Status effects for viewers and movement, all vanilla potions (drink, splash, lingering clouds), chorus fruit, Respiration, Frost Walker, rain, powder snow, and instance weather.
- Bed and respawn-anchor spawn points, and the last death location for recovery compasses.
- A repeatable two-client duel test for modern and legacy combat, checked with a vanilla client for melee damage, attack cooldown, critical hits, and arrows.
- Optional reach and attack-rate checks, and movement samples for validation plugins.
- Scoreboards, teams, boss bars, titles, tab lists, sounds, particles, dialogs, and display entities.
- Multi-block placement and vanilla rules for directional, connected, and attached blocks.
- Admin commands, online authentication, and skin support.
- Swim, fly, float, and climb navigation (ladders, vines, and spider walls) with fluid and climbing physics, the core `Float` and `CloseDoors` goals, and a cancellable `MobTargetChange` event.
- NPC name tags through teams (prefix, suffix, hidden) and text displays, checked with a vanilla client in the AI testbed.
- Husks, strays, villagers, and zombie villagers; random mob equipment; zombie door breaking in hard difficulty; villager infection; lightning and charged creepers with head drops; experience orbs and player levels; and explosion block drops.

# TODO

- Add a reusable headless test client, integration tests, and CI.
- Verify two-client chat, survival breaking, and WorldEdit schematic pasting.
- Finish survival break timing, vanilla block rules, and remaining gameplay modules.
- Improve chunk unloading, lighting persistence and updates, and resets for saved chunks.
- Add block entity and entity persistence, and preserve heightmaps and schematic data.
- Add vehicle controls and passenger movement.
- Check player knockback and legacy combat with two vanilla clients. Send a new projectile to viewers before it can hit in its first tick.
- Use the biome for rain (no rain in deserts) and the light level for frosted ice melt.
- Improve item component persistence and packet support. Add recipes and more menu types.
- Improve kick message delivery during packet floods.
- See [PLAN2.md](PLAN2.md) and [TODO.md](TODO.md) for the extended backlog.
