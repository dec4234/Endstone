# Performance and scale (milestone 22)

This file records the scale benchmark, the tools that measure the server, and the decision about the tick model.

## Tools

| Tool | What it does |
| --- | --- |
| `/timings` | Like the Paper command. It needs the `timings` crate feature (a default feature). Permission level 3. With no argument, it shows a short report in the chat. `on` starts and resets the timings, `off` stops them and writes the HTML report, `report` (or `paste`) writes the HTML report and keeps measuring, `reset` clears them, and `verbon` and `verboff` turn the packet type and entity type timings on and off. Timings are on by default (`[timings] enabled`). |
| HTML timings report | One file in `[timings] folder` (default `timings/`), with no external files. It has the time of each system, listener, scheduled task, command, packet type, and entity type: per tick, per call, the longest call, the longest tick, and the time in lag ticks (ticks longer than the slow tick limit). It also has the tick time chart and distribution, a history (TPS, tick time, lag ticks, players, entities, chunks, packets in and out, bytes out, memory, CPU) every `history_interval_secs` (default 60 s), a Network tab (packets and bytes in and out, packets per socket write, the encode and socket write times, the packets and bytes of each clientbound packet type, and the counters of each player), the time of each plugin, the worlds (entity types and the chunks with the most entities), the players, the system, and the config (passwords and secrets hidden). A system, task, command, packet, or entity time includes the listeners that it fires. A listener time is its own time only. |
| `[timings] port` | Empty by default: the reports are only local files. Set a port to start the timings web server. `GET /` lists the reports, and `/api` is an HTTP API for tools and AI agents (see below). `bind_host` (default all addresses) and `public_host` (the host in the report links) control the address. The server has no authentication. It accepts POST requests only from the same computer. |
| `/tps` | Shows the TPS, the mean and the longest tick time, and the slow ticks. |
| `[network]` | `compression_level` (zlib 0 to 9, default 6), `batch_packets` (default on), and `max_batch_bytes` (default 64 KiB). |
| `scale` testbed | A server with 10 flat instances. It logs the TPS, tick time, players, chunks, memory, and CPU every 10 s, and the timings report every 60 s. |
| `bot_swarm` testbed | Headless bots that walk, chat, and break blocks. They record the login time, the chunk delivery, the chat echo, and the block acknowledgement latency. |

## Monitor the performance from code or from a tool

In a plugin, on the game loop:

- `ctx.timings()` gives the measurements, `ctx.timings().summary(...)` the short report, and `ctx.timings().network()` and `ctx.timings().sent_types()` the network numbers since the last reset.
- `ctx.timings_report()` copies all the data of a report. `TimingsReport::to_json` gives it as JSON, and `TimingsReport::write` writes the HTML file.
- `ctx.write_timings_report(|ctx, result| ...)` writes the HTML file on the blocking thread pool, then gives the path and the URL.
- `ctx.server_stats()` gives the network counters of the server since the start, and `player.connection.stats()` the counters of one player.

From another program, such as a script or an AI agent, set `[timings] port` and use the HTTP API:

```sh
curl -X POST http://127.0.0.1:8090/api/reset    # start a new measurement
# ... run the scenario to measure ...
curl http://127.0.0.1:8090/api/summary          # the short report as text
curl http://127.0.0.1:8090/api/report           # all the data as JSON (no file)
curl -X POST http://127.0.0.1:8090/api/report   # write an HTML report; JSON with its path and URL
```

`POST /api/on` and `POST /api/off` start and stop the timings. RCON clients can also send `timings report`.

Run the benchmark in two terminals:

```sh
cargo run --release -p scaffolding-testbeds --bin scale
cargo run --release -p scaffolding-testbeds --bin bot_swarm -- --bots 300 --duration 120
```

## Result (2026-12-06)

The done condition is met: 300 bots in 10 instances keep 20 TPS.

- Machine: AMD Ryzen 7 9700X (8 cores, 16 threads), 32 GB RAM, Windows 11. The server and the 300 bots ran on the same machine, so the bots used CPU time that the server did not get.
- Settings: view distance 8, compression threshold 256, compression level 6, batching on, 4 chunk workers, 2 encode workers.
- Load for each bot: 20 movement packets each second, one chat message each 15 s, and one block break each 2 s. The server puts each broken block back after 2 s.

| Measurement | Result |
| --- | --- |
| TPS | 19.97 to 20.00 in all 10 s windows |
| Tick time | mean 7 to 9 ms, longest 21 ms, 0 slow ticks in 2 minutes |
| Server memory | 88 MiB resident with 300 players and 4,000 loaded chunks |
| Server CPU | about 1.1 to 1.5 cores |
| Packets | 6,350 in each second; about 310,000 out each second, in 22 packets per socket write |
| Login | p50 9 ms, p95 14 ms |
| First chunk | p50 35 ms, p95 56 ms |
| Spawn chunk | p50 61 ms, p95 103 ms |
| Full view (289 chunks) | p50 0.6 s; p95 4.9 s (the bots that join while their instance prepares its chunks wait longer) |
| Chat echo | p50 33 ms, p95 55 ms |
| Block break acknowledgement | p50 35 ms, p95 56 ms |

The chat and block latency is about one tick (50 ms) or less: the server handles the packet at the next tick and sends the answer at the end of that tick.

### Where the tick time goes

From the `/timings` report of the second minute (mean tick 8.6 ms, 17% of 50 ms):

| System | ms per tick | Share |
| --- | --- | --- |
| entity sync | 6.14 | 72% |
| block changes | 1.42 | 17% |
| inbound packets | 0.49 | 6% |
| player UI | 0.21 | 2% |
| all others | 0.35 | 4% |

### Packet batching and compression level

The same 300-bot load for 75 s:

| Setting | Socket writes | Server CPU | Bytes out | Tick mean |
| --- | --- | --- | --- | --- |
| batching on, level 6 (default) | 1.07 million | 1.1 to 1.5 cores | 307 MB | 6.9 ms |
| batching off, level 6 | 22.9 million | 8.4 to 8.9 cores | 302 MB | 7.7 ms |
| batching on, level 1 | 1.05 million | 0.7 to 1.9 cores | 336 MB | 7.2 ms |

Batching is the important setting: without it, the server does one system call for each packet and uses six times more CPU. Level 1 sends 10% more bytes and does not save clear CPU time at this load, so the default stays at 6. Use a lower level only when the CPU is the limit and the bandwidth is not.

## Chunk delivery fix

The first runs showed slow chunk delivery: 20 bots got the full view after 29 s, and the spawn chunk after 1.1 s. The workers were not busy. A flat chunk needs about 0.3 ms of work (light 0.02 ms, packet 0.02 ms, encode 0.2 ms), but the game loop gave the light and encode workers at most 4 jobs in each tick (`QUEUED_PER_SLOT` = 2 for each slot), and the result queue held 4 results for each thread.

Now each job queue holds about one tick (50 ms) of expected work for each slot, from a running mean of the job times, from 2 to 64 jobs for each slot. The result queue has room for the largest job queue. Expensive jobs (vanilla generation) still keep a short queue, so the nearest-first order stays current. With 20 bots the full view now arrives after 4.8 s, and the spawn chunk after 160 ms. The remaining limit is `[chunks] prepare_per_tick` (64 preparation steps in each tick), which a server can change.

## Decision: keep one game loop

Do not move instances to their own worker threads now.

- At 300 players the whole tick uses 17% of one core. There is room for about five times this load before the tick is late.
- Most of the time is in one system (entity sync), and that system does the same work for each instance. If it becomes the limit, it can run in parallel inside the system (for example, one job for each instance that makes the movement packets of its viewers) without a change to the tick model or to the plugin API.
- A tick model with one thread for each instance changes the plugin API: a listener could not get `&mut GameContext` with all instances. This cost is not justified by the measurements.

Measure again when the mean tick at the target load is more than 25 ms (half of the tick), or when a server must have one slow instance that does not slow the other instances.

### Ownership for a future tick model

If the server moves to instance workers later, these rules apply. The current code already follows them, so a change does not break plugins that obey them.

- **Instance state** belongs to its instance: the chunks, blocks, lights, entities, the players who are in the instance, the instance attachments, and the listeners with `Filter::Instance`. Only the worker of that instance changes it.
- **Server state** belongs to the main loop: `ctx.resources`, the player list and the player store, the scoreboard, teams, boss bars, tab list, commands, the scheduler, login hooks, and the listeners with `Filter::All`. An instance worker does not change server state. It sends a queued command (as `GameCommand` does now), and the main loop applies it at the end of the tick.
- **Plugin state** in a closure or in `ctx.resources` is server state. A plugin that wants instance-parallel work keeps its state in instance attachments.
- **Cross-instance transfers** stay queued (`ctx.transfer`). The main loop moves the player between the instance ticks: it removes the player from the source instance, then adds the player to the destination instance. The player is never in two instances, and no instance reads the other instance in the same tick.
- **Events** that refer to two instances (a transfer) fire on the main loop.
