# Endstone extended plan

This file continues `PLAN.md`. Do the milestones in `PLAN.md` first. The milestone numbers here
start at 13, after the last milestone in `PLAN.md`.

The rules in `PLAN.md` also apply here:

- The core (`endstone`) has no vanilla behavior. Vanilla mechanics go in `endstone-vanilla` as
  plugins that a developer can add or leave out.
- The public API has no ECS types. Plugins use IDs, events and attachments.
- Each milestone has a "Done when" test. Do not start the next milestone until the test passes.

## Order

Some milestones need other milestones first. Do them in this order:

| Order | Milestone | Needs |
|---|---|---|
| 1 | 13: Entity physics (done) | Block collision (done) |
| 2 | 14: Damage, survival and PvP | 13 |
| 3 | 15: Entity AI | 13; 14 for attack goals |
| 4 | 16: World generation | Nothing (can start at any time) |
| 5 | 17: Remote administration (RCON and Query) | Milestone 8 (graceful shutdown) |
| 6 | 18 (done) and higher | See each milestone |
| 7 | 23: Handling special blocks | Placement rules (done); 13 for pressure plates |

Milestone 16 does not use the other milestones. Another person can do it at the same time as
13 to 15.

## Milestone 13: Entity physics (done)

Damage (knockback, fall damage) and AI (movement, jumps) both need physics. Put the physics
engine in the core, but make it optional for each entity. A minigame NPC that stands still must
not use physics time.

1. Add a `Physics` component for each entity: velocity, gravity, drag, on-ground flag, and a
   bounding box from the entity type.
2. Move entities with the block collision shapes that the core already has. Use swept AABB
   collision on each axis (Y first, then X and Z), the same order as the client, so that the
   client and server agree.
3. Add step-up (0.6 blocks for most mobs), so that entities can walk up slabs and stairs.
4. Add entity to entity push (optional for each entity).
5. Add `EntityMove` and `EntityLand { fall_distance }` events. Milestone 14 uses `EntityLand`
   for fall damage.
6. Add an API to apply an impulse: `entity.push(velocity)`. Knockback and explosions use it.
7. Players: the client moves the player, not the server. Keep a server copy of the player
   physics state (on ground, fall distance) from the movement packets, and send velocity to the
   client (Set Entity Velocity) for knockback.

Done when: 500 entities with physics fall onto uneven ground, stop on the blocks with no jitter,
and the tick stays below 50 ms. An entity pushed into a wall stops at the wall.

**Done 2026-11-28.** `entity::physics`: `Physics` component (`Entity::with_physics`,
`Physics::for_type`) with the bounding box from `EntityType::size`, gravity, vertical and
horizontal drag, block friction (ice, slime), step-up, `collides` and `pushable` flags, and
fall distance. Swept AABB move on each axis (Y, then the larger of X and Z first, the client
order) with the sandstone collision shapes. An entity near a chunk that is not loaded does not
move. Entity push uses the spatial grid (players push entities too). `EntityMove` and
`EntityLand { target, fall_distance }` events. `Entity::push` and `GameContext::push` (a player
gets Set Entity Velocity, to itself and its viewers). Players: `fall_distance`, `is_flying`
(from Player Abilities) and `EntityLand` from the movement packets; a teleport resets the fall
distance. The physics step runs after the entity behaviors. Tests in `game::physics`: 500 falling
zombies on uneven ground stop with no jitter (slowest tick 3.6 ms in release), the wall stop,
the slab step-up, push, and player fall distance and knockback. `examples/entities.rs` and
`testbeds/entities.rs` (`/rain`, `/shove`, `/knock`, `/tick`, `/clearmobs`) show it.

## Milestone 14: Damage, survival and PvP plugin

Put this in `endstone-vanilla` as a group of plugins. A minigame can use only the parts that it
needs (for example, PvP with no hunger).

### 14.1 Health and damage (core API)

The core gives the data and the events. It does not decide the rules.

1. Add health, max health and absorption to players and to living entities. Send Set Health and
   the entity metadata.
2. Add `DamageSource`: a damage type (from the `minecraft:damage_type` registry), the attacker
   (if there is one), the direct entity (for example, an arrow) and a position.
3. Add `EntityDamage` (cancelable, the amount can change) and `EntityDeath` events.
4. Add `entity.damage(amount, source)` and `entity.heal(amount)`. Send the hurt animation and
   the damage event packet, so that the client shows the red flash and the tilt.
5. Add custom damage types through the configuration phase registries, so that a plugin can give
   its own death messages.

**Done 2026-11-28.** `entity::damage`: `Health` (health, max, absorption, dead flag, last
damage, last attacker) on players and on living entities (`EntityType::is_living`,
`EntityType::max_health`, `Entity::with_max_health`). Players also store food and saturation.
`DamageType` (vanilla constants, `vanilla`, `is_in_tag`), `DamageSource` (type, attacker, direct
entity, position) and `DamageTypes` (`ctx.damage_types`, custom types with `DamageTypeInfo` and
an optional death message function; they go to the client in the configuration phase through the
new sandstone `extra_registry_entries`, and the registry freezes after `Plugin::enable`).
`EntityDamage` (cancelable, amount and source can change) and `EntityDeath` (cancelable, for a
totem). `ctx.damage`, `ctx.heal`, `ctx.kill`, `ctx.death_message` (vanilla translation keys,
fall variants, kill credit for 100 ticks) and `ctx.display_name`. Packets: Damage Event to the
viewers and the player, Hurt Animation with the attacker direction, Set Health, the max health
attribute, the health and absorption metadata, entity status 3 on death and 60 (smoke) after 20
ticks, then the server removes a dead entity. Creative and spectator players take only damage
that bypasses invulnerability. The player store saves health, absorption, food and saturation
(vanilla tags in `endstone-vanilla`). Tests in `entity::damage` and `game::damage`.
`testbeds/entities.rs` shows it (hit mobs, `/hurt`, `/laser`, `/heal`, `/absorb`, `/maxhealth`,
`/hunger`, `/die`, `/revive`), checked with a 26.3 client. Not done yet: the client opens its own
death screen at 0 health, but the respawn button does nothing (14.2). A player who leaves dead
joins again with full health.

### 14.2 Death and respawn

1. Show the death screen (Combat Death packet) with a death message from the damage type.
2. Handle the respawn request. Fire `PlayerRespawn`, where a plugin sets the instance and the
   position.
3. Add an option for instant respawn (game rule `doImmediateRespawn`) for minigames.
4. Drop the inventory on death (optional, uses the item drop module from milestone 11).

**Done 2026-11-28.** Core: `EntityDeath::message` (from `ctx.death_message`, a listener can
change it). A dead player gets Combat Death with the message (the death screen), and its menu
closes. A dead player cannot attack, interact, use items or break blocks. Client Command
(perform respawn) and `ctx.respawn(player)` queue a respawn: `PlayerRespawn` (the listeners set
`respawn_instance`, `position`, `yaw` and `pitch`; the default is the spawn point of the
instance of the death), then full health, food 20, saturation 5, no fall distance, and Respawn
(always, also in the same instance; no kept metadata, like vanilla, so the server sends the
metadata again). The viewers remove the dead player and see it again at the new position.
`Instance::immediate_respawn` (and `with_immediate_respawn`): the sync pass sends Game Event 11
when the value of the instance of a player changes. A player who leaves dead joins again on the
death screen. `endstone-vanilla`: `DeathPlugin` (`show_death_messages`: the message to the
players of the instance; `keep_inventory`: false drops all items as item entities with physics,
the vanilla random throw, and a 6000 tick despawn), and `VanillaPlugin` respawns players in the
overworld. Tests in `game::damage` and `death`. `testbeds/entities.rs` (`/kit`, `/instant`,
`/respawn <player>`) checked with a 26.3 client: the death screen with the message, the items
on the ground, the respawn button, and instant respawn. Not done yet: item pickup (the item drop
module of milestone 11), respawn points (beds, respawn anchors), and the death location in
Respawn (the recovery compass).

### 14.3 Survival module

1. Fall damage, from `EntityLand`.
2. Hunger, saturation and exhaustion. Natural regeneration when the food level is high.
3. Eating and drinking (item use duration, food components).
4. Drowning, fire, lava, suffocation, void, cactus and sweet berry damage.
5. Status effects: add, remove, tick, send to the client. Start with the effects that change
   damage (resistance, strength, weakness, regeneration, poison, instant health, instant damage).

**Done 2026-11-28.** Core: item use state (`GameContext::start_using_item`, `stop_using_item`,
`Player::active_hand`, `item_use_start`, the hand state metadata `index::LIVING_FLAGS`), the
`PlayerReleaseItem` event (the use key is released); a new held slot, a hand swap or a death
stops the use. A `testing` feature (`endstone::testing`: a context, test players, one tick,
packets from a player) for the tests of plugins. `endstone-vanilla`: `effects` (the 40 effect
types, `Effect`, `add_effect` with the vanilla replace rules, `remove_effect`, `clear_effects`,
Entity Effect and Remove Entity Effect to the player, sent again after a transfer; regeneration,
poison, wither, instant health and damage (inverted for undead), resistance, fire resistance,
strength, weakness, absorption, health boost, hunger, saturation, water breathing, jump boost
and slow falling). `SurvivalPlugin` (a flag for each part, `Difficulty`, `SurvivalRules` in
`ctx.resources`): `hurt` (the 10 tick hurt cooldown, only more damage), `fall` (ceil(distance -
3 - jump boost) times the block multiplier, no damage in water or with slow falling, immune
mobs), `hunger` (exhaustion from sprint, swim, jumps, attacks, block breaks and damage;
saturation then food; natural regeneration; starvation by difficulty; peaceful), `food` (the
vanilla food table, the `food` and `consumable` components, use time, effects with a chance,
honey, milk, bowls and bottles), `environment` (drowning with the air metadata, fire and lava
with the `ON_FIRE` flag, burning, water stops fire and falls, ladders and cobwebs stop falls,
suffocation, the void (items fall out of the world), cactus, sweet berry bushes, magma,
campfires) for players and living entities with physics. A death clears the effects, the fire,
the air and the exhaustion. Tests in `survival::tests` (a 10 block fall with vanilla client
physics gives 7 damage). `testbeds/survival.rs` (a hazard course, `/effect`, `/clear`, `/foods`,
`/food`, `/difficulty`, `/hurt`, `/status`, `/void`), checked with a 26.3 client: the effect
IDs and icons, eating bread, an early release, lava with fire, the death and respawn, and the
void. Not done yet: potions, the chorus fruit teleport, effect particles for the viewers, the
movement effects (speed, slowness: they need attributes), the Respiration and Frost Walker
enchantments, rain, powder snow, and saving the effects and the exhaustion.

### 14.4 PvP module

1. Melee attack: attack strength from the attack cooldown, critical hits (when the player falls),
   sweep attacks, sprint knockback.
2. Armor, armor toughness and the protection enchantments.
3. Weapon damage from the item attribute modifiers.
4. Shields: block from the front, axe disables the shield.
5. Projectiles: bows, crossbows, tridents, snowballs, eggs, ender pearls. Use the physics from
   milestone 13.
6. Totem of undying.
7. A config option for the combat style: modern (1.9+ cooldown) or legacy (1.8 style, no
   cooldown, fast clicks). Many PvP servers want the legacy style. Legacy style changes the
   attack speed attribute and the knockback values only.
8. Optional helpers for minigames: combat tag (a player in combat cannot leave or teleport), kill
   credit (the last attacker in the last 10 seconds gets the kill), friendly fire off for teams.

### 14.5 Anti-cheat hooks (optional)

Do not build a full anti-cheat. Give the data that an anti-cheat plugin needs:

1. A reach check helper (distance from the eyes to the target hit box).
2. An attack rate counter for each player.
3. Movement checks that use the server physics copy (speed, fly, no-fall).

Done when: two players fight with swords and armor. Damage, knockback, crits and death match
vanilla within a small error. A player falls 10 blocks and takes 7 damage. The legacy PvP option
removes the attack cooldown.

## Milestone 15: Entity AI

Put the AI framework in the core (it is not vanilla behavior: a minigame needs it for NPCs and
custom mobs). Put the vanilla mob behaviors in `endstone-vanilla`.

### 15.1 Pathfinding

1. Make a node grid from the block collision shapes: a node is walkable when the block below is
   solid and there is space for the entity bounding box.
2. Use A* with a node limit and a distance limit. Add jumps (1 block up), falls (a safe fall
   distance) and doors.
3. Run a long path search off the game thread. Use a snapshot of the chunks near the path, and
   return the result on the game loop (the scheduler already does async results). A short path
   search can run on the game thread.
4. Give each instance a path budget for each tick (node count), so that 200 mobs that search at
   the same time do not make a tick too long.
5. Cache paths. Recalculate only when the target moves far or a block on the path changes.
6. Later: flying and swimming path types.

**Done 2026-11-29.** `entity::path`: a node grid from the sandstone collision shapes (one class
table for all block states: the shape, its top, and flags for danger, water and doors). A node
has a floor (a block below with a top of 1 or more, or a low block such as a slab in the node
block) and space for the bounding box. Moves: walk and step (up to `step_height`), jump (up to
`jump_height`, 1.125, with head room at the start), fall (up to `max_fall`, 3, through free
space), diagonals that do not cut corners, and doors (a closed door is a full block, an open
door is space; with `open_doors`, closed doors that are not iron give `NodeKind::Door`). Lava,
fire, cactus, magma, sweet berry bushes, wither roses, powder snow and lit campfires are not in
paths, and water has an added cost. A* with `PathOptions` (`max_nodes`, `max_distance`,
`reach`); a search that cannot get to the goal gives the path to the nearest node
(`Path::reached_goal`, and `Path::has_no_way` if it visited all nodes that it could get to).
`find_path` searches at once on any `BlockView`. `GameContext::find_path`, `poll_path` and
`cancel_path` queue a search (`ctx.paths`): a long search (`async_distance`, 24 blocks) runs
with `spawn_blocking` on a `ChunkSnapshot` (copy-on-write chunk copies) and comes back through the
scheduler; the others run on the game thread in the path budget of their instance
(`Instance::path_budget`, 20000 nodes for each tick; a search continues in the next tick). The
path cache: `Instance::block_stamp` and `chunk_stamp` (a chunk gets a new stamp when it loads and
in the sync pass after a block change); `Path::is_walkable` checks the nodes again only if a chunk
of the path changed. `Navigator` (for an `EntityBehavior`) keeps a path to a goal and gives the
next point; it searches again when the goal moves more than `max(1, distance / 8)`, a node of
the path is not a node now, the entity is stuck for 60 ticks, or it is at the end of a partial
path (after 200 ticks if there is no way). Milestone 13 fix: mobs now move first and then get the
gravity, like vanilla living entities (`Physics::gravity_after_move`), so a jump (0.42) goes up
1.25 blocks; before, it went up only 0.85 blocks, so a mob could not jump one block. Items,
falling blocks, projectiles and vehicles keep the old order. Tests in `entity::path`,
`game::path` and `physics` (200 searches in a maze: slowest tick 5.4 ms in release).
`testbeds/pathfinding.rs` (a maze, a course with a step, slabs, a fall, lava with a bridge and an
oak door; `/mobs`, `/course`, `/stay`, `/paths`, `/budget`, `/clearmobs`), checked with a client
(Gravel): 200 zombies come out of the maze to the player with a mean tick of 1 ms, and 5 zombies go
through the course and open the door. The testbed moves the zombies with a simple mover; the move,
look and jump controls are 15.2. `path::wants_jump` is the vanilla `MoveControl` jump rule: jump
only when the next point is higher than the step height and less than 1 block away, or when the
feet are in a block (not a door or a fence). A mob does not jump when it touches a wall (the stuck
check repaths). Not done yet: flying and swimming paths (6), and ladders, vines and scaffolding.

### 15.2 Goals and control

Use the same model as vanilla (goal selector), because it is simple and it works without ECS:

1. `Goal` trait: `can_start`, `can_continue`, `start`, `tick`, `stop`, and a set of flags
   (move, look, jump, target).
2. `GoalSelector`: a list of goals with priorities. Each tick, the goal with the highest
   priority that can start takes the flags that it needs. Goals with other flags run at the same
   time.
3. Two selectors on each AI entity: one for actions, one for targets.
4. Controls: `MoveControl` (walk to a point with physics), `LookControl` (turn the head and body
   smoothly), `JumpControl`.
5. Add `AiBehavior`: an `EntityBehavior` that holds the selectors and the controls, so that a
   plugin can add AI with one line.
6. Sensors: find the nearest player or entity in a range with the spatial grid. Run sensors
   every N ticks, not every tick.

**Done 2026-11-29.** `entity::ai`: `Goal` (`flags`, `can_start`, `can_continue`, `start`,
`tick`, `stop`, `is_interruptible`, `is_finished`, `sensor_range`), `GoalFlags` (move, look,
jump, target) and `GoalSelector` (a lower number is a higher priority; a goal takes its flags
from interruptible goals with a lower priority; `remove`, `clear`, `is_running`, `running`,
`set_disabled`; a finished goal goes away). `AiBehavior` (`Entity::with_ai`, which adds the
physics of the type if there is none; `Entity::ai_mut`): `goals` and `targets` selectors and a
`Mob` (navigator, controls, sensor, a random generator, `movement_speed` from
`EntityType::movement_speed`, the target). Each tick: the sensor, the target goals, the goals, the
navigator (it opens doors with `open_doors`), then the controls. A target that died, left or
went to another instance is cleared; a mob that rides has no move or jump goals. `MoveControl`
(the vanilla walk input: `speed * speed * 0.216 / friction^3` on the ground, `speed * 0.02` in the
air, a body turn of at most 90 degrees in each tick, the jump rule of `path::wants_jump`, and
strafe), `LookControl` (head yaw 10 and pitch 40 degrees in each tick, the head turns back to the
body after 2 ticks, at most 75 degrees from the body while it walks) and `JumpControl` (0.42, a
delay of 10 ticks). `Sensor`: the players and the living entities in range from the spatial
grid each 10 ticks (the first scan in a different tick for each mob), and a line of sight cache
for one tick (`ai::line_of_sight`, a voxel walk through the collision shapes). `Ai` (what a goal
gets): `walk_to`, `look_at`, `can_see`, `nearest`, `nearest_player`, the target. Also
`EntityBehavior::as_any_mut` and `Entity::behavior_mut`, `path::node_floor` and
`Navigator::is_done`. A zombie walks at 0.1165 blocks in each tick, the same as vanilla.

### 15.3 Standard goals

Put these in the core, because NPCs and minigames use them:

- Stand still and look at the nearest player (lobby NPCs).
- Random stroll inside an area.
- Follow an entity or a player.
- Move to a position, then call a closure.
- Melee attack target (needs milestone 14).
- Ranged attack target (needs milestone 14 projectiles).
- Flee from an entity.
- Nearest attackable target, hurt-by target.

The `LookAtPlayer` goal keeps the head within 90 degrees of the body on either side.
Use `LookAtPlayer::always(range).with_body_turn()` to let a stationary NPC turn its body
while tracking a player behind it. Add `with_snapback(yaw, pitch)` or
`with_spawn_snapback()` to restore its idle rotation when no player is in range.
Use `Entity::with_per_viewer_facing(PerViewerFacing::new(range))` to show the NPC
facing each nearby viewer on their own client. Viewers outside the range see the
spawn rotation or the rotation configured with `PerViewerFacing::with_snapback`.

**Done 2026-11-29.** `entity::ai::goals`: `LookAtPlayer` (`new`: the vanilla chance and time;
`always`: a lobby NPC), `RandomLookAround`, `RandomStroll` (`within` an area: the mob never leaves
it, and a mob outside walks back), `Follow` (start and stop distances, an optional teleport for
pets), `MoveTo` (`on_arrive`, `on_fail`, a reach and a timeout; then the goal goes away),
`MeleeAttack` (the vanilla attack reach, one hit in 20 ticks, a `mob_attack` source, an arm swing
and vanilla knockback 0.4), `RangedAttack` (the vanilla `RangedAttackGoal`: it stops in range
after it saw the target for 5 ticks; a `shoot` closure makes the projectile, because the vanilla
projectiles of milestone 14.4 are for players only), `Flee` (from a `TargetFilter`, walk and sprint
speeds), `NearestAttackableTarget` and `HurtByTarget` (`alerting_others`), with the vanilla rule to
keep a target (in range, seen in the last 60 ticks). `TargetFilter` (players, types, all living
entities, a test closure); creative and spectator players are not targets. Tests in
`entity::ai::tests` (16), with the "done when" test of milestone 15: 200 zombies with AI follow a
player through a maze, all get to the player, no zombie is ever in a block, and the slowest tick
is 5.5 ms in release (mean 0.39 ms). `testbeds/ai.rs` (a lobby NPC that looks at the nearest
player and answers a click, `/zombies`, `/skeletons` with snowballs, `/pet`, `/pen`, `/come`,
`/mode`, `/heal`, `/ai`, `/clearmobs`) with `SurvivalPlugin` and `PvpPlugin`, and
`testbeds/pathfinding.rs` now uses `AiBehavior` with a custom goal. Checked with a client
(Gravel): the NPC head follows the player, the zombies find, hit and kill the player ("was slain
by Zombie"), the wolf follows, the sheep stay in the pen, `/come` brings the mobs (the sheep in the
fenced pen fail, correctly), the skeletons keep 10 blocks away and hit with snowballs, and 200 AI
zombies come out of the maze with a mean tick of 1.1 ms. Note: the vanilla client sends one
interact for each hand, so a click handler must check the hand. Not done yet: swimming (a float
goal), door closing, and an event when a mob changes its target.

### 15.4 Vanilla mobs (in `endstone-vanilla`)

Add the vanilla goal sets for the common mobs, one at a time: zombie, skeleton, creeper, spider,
cow, pig, sheep, chicken. Then natural spawning rules (light level, biome, mob cap). Each mob is a
small task when 15.1 to 15.3 are done.

**Done 2026-11-29.** `endstone-vanilla::mobs`: `MobKind` (the 8 mobs, `MobCategory`), `create`,
`create_baby` and `spawn` (the vanilla goals, physics, metadata and a `MobState` attachment: age,
love, wool, eggs, the creeper fuse, `persistent`). Goals in `mobs::goals`: `MobTick` (no flags:
baby age and growth, love hearts (status 18), raised arms with a target, the burn in the sun,
chicken eggs and slow fall, the spider climb, the creeper fuse), `Float`, `Panic`, `Tempt`,
`Breed`, `FollowParent`, `EatGrass` (grass to dirt, status 10, the wool grows), `Swell`,
`ChaseTarget`, `LeapAtTarget`, `MobMelee` (difficulty damage against players), `SpiderAttack`,
`WhenDark` (the spider targets), `FleeSun` and `BowAttack` (vanilla aim and inaccuracy, 40 ticks,
20 in hard). Interactions: food (love mode, babies grow faster), shears, milk, flint and steel.
`explosion::explode` (the vanilla rays and blast resistance from a name table, the vanilla entity
damage with the seen part, knockback, the Explosion packet). `MobsPlugin` and `MobRules`
(`mob_griefing`, `sky_darkness`, `drops`, `natural_spawning`, mob caps 70 and 10): the vanilla
loot (cooked meat when on fire, nothing from babies), and `mobs::spawning` (each tick for monsters,
each 400 ticks for creatures; chunks in 8 of a player; cap times chunks / 289; 3 groups of up to 4;
24 to 128 blocks from players; a full floor and free feet and head; the vanilla monster light test
and grass with light more than 8 for creatures; biome lists; despawn of far monsters; peaceful
removes monsters). Core: `Instance::biome`, `Chunk::biome`, `generator::biome_name`,
`Entity::send_status`, `EntityRef::as_player` and `as_entity`, and `ai::goals::standable` is
public. PvP: a projectile owner can be an entity (`projectile::shoot_arrow`), and projectiles hit
a box 0.3 larger (vanilla). Tests in `mobs::tests` (22). `testbeds/mobs.rs` (`/zombie` and the
other kinds, `/kit`, `/babies`, `/night`, `/day`, `/spawning`, `/difficulty`, `/count`), checked
with a client (Gravel): all 8 mobs and the babies show with no disconnect, sheep colors, eaten
grass, undead burn in the sun, and monsters spawn in the dark shelter. Not done yet: a day and
night cycle (the sky darkness is a rule), other mobs and biome mobs (husk, stray, slime,
enderman, witch), block drops from explosions, experience, zombie door breaking and villager
conversion, the charged creeper (lightning), mob armor and items, and saving mobs.

### 15.5 Fake player NPCs

Add a `PlayerNpc` helper: a player entity with a custom skin (texture and signature), a name tag,
and an option to hide it from the tab list. Lobbies use these as menus. It can use the AI goals.

**Done 2026-11-29.** `entity::npc`: `PlayerNpc` (a builder for an `Entity` of the `player` type):
`new(name, position)` (the profile name is the name tag, at most 16 characters, legacy `§` colors
work), `skin`, `listed` (false by default: no tab list entry), `rotation`, `look` (`NpcLook`:
`NearestPlayer(range)`, the default with 8 blocks, is `LookAtPlayer::always` with the body turn
and the spawn snapback; `EachViewer(range)` is `PerViewerFacing`; `Fixed`), `goal` and `ai` (all
AI goals, for example `RandomStroll`), `invulnerable` (true by default), `on_click` (`NpcClick`
with `NpcClickKind::Right` or `Left`: the main hand only, and one click of each player in
`click_cooldown`, 4 ticks), `opens_menu`, `build` and `spawn`. The physics of the NPC cannot be
pushed. Core: `Entity::with_invulnerable`, `is_invulnerable` and `set_invulnerable` (only damage
that bypasses invulnerability, such as the void, hurts it, and `ai::is_attackable` is false, so
mobs and PvP do not hurt it), and `AiBehavior::on_attack` (left clicks). Tests in
`entity::npc::tests` (6). `testbeds/ai.rs` has a "Shop" NPC with the skin of the account "Notch"
(`endstone_skins::set_skin_from_account`), checked with a client (Gravel): the gold name tag, the
skin, no tab entry, the head follows the player, a right or left click opens the shop menu, and a
sword hit does not hurt it. Not done yet: a hidden name tag or a name tag of more than 16
characters (needs scoreboard teams or a hologram entity).

Done when: 200 zombies with AI follow a player through a maze and around walls, the tick stays
below 50 ms, and no mob walks through a block. A lobby NPC with a custom skin looks at the
nearest player and opens a menu on a click.

## Milestone 16: World generation plugin

The core has `ChunkGenerator` and `FlatGenerator`. Add a real terrain generator as an optional
crate or module (for example `endstone-worldgen`). It does not need to match vanilla. Most
custom servers want good-looking terrain that is fast, not the same seeds as vanilla.

### 16.1 Generation off the game thread

1. Generate chunks on a thread pool (rayon or tokio blocking tasks). The game loop receives the
   finished chunks through a channel, as the chunk loader already does for disk loads.
2. Generators must be `Send + Sync` and deterministic for a seed and a chunk position.
3. Add a pre-generation command (`/pregen <radius>`) with progress output.

### 16.2 Noise terrain

1. Add a noise library (for example `noise` or `fastnoise-lite`). Use 2D noise for height and 3D
   noise for overhangs and caves.
2. Use a density function model: a tree of noise, math and spline nodes. This model is the same
   idea as vanilla, so a developer can build terrain from parts.
3. Add a biome source (noise for temperature and humidity, then a lookup table). Blend the
   height at biome borders.
4. Surface rules for each biome (grass and dirt, sand, snow, stone).
5. Caves (3D noise "cheese" and "spaghetti" caves) and aquifers (water level).

### 16.3 Features and structures

1. Ores (veins and blobs), with a height range for each ore.
2. Trees and plants, placed in a second pass so that they can cross chunk borders. Use a
   "feature can write to neighbor chunks" step, or generate a chunk with a margin.
3. Structures from schematics (milestone 7 already reads Sponge schematics): a plugin gives a
   list of schematics, a spacing and a biome filter.
4. Jigsaw-style structures (rooms joined at connectors) for dungeons. This is optional and can
   come later.

### 16.4 Presets and tools

1. Presets: flat, void, islands, plains, normal.
2. A preview tool that writes a top-down PNG of a generator, so that terrain changes are fast to
   check without a client.
3. Later (optional, large): read the vanilla worldgen JSON from the data reports and run vanilla
   density functions, for servers that want the same terrain as a seed. Write down the cost
   before you start.

Done when: a player flies over generated terrain at sprint speed with view distance 12, and the
chunks load with no holes and no tick spikes. The same seed gives the same chunks after a
restart. Trees across chunk borders are not cut.

## Milestone 17: Remote administration (RCON and Query)

RCON is useful because many hosting panels (Pterodactyl and others) and tools use it. It is
small. Make it an optional plugin, off by default.

1. RCON server: TCP, the Source RCON protocol (login, command, response, fragments for long
   responses).
2. Send RCON commands through the same command system as the console. Add a
   `CommandSender::Remote` so that a command can see where it came from and permission checks
   work.
3. Capture the command output (the messages that the command sends to the sender) and return it
   in the response.
4. Security: password required (refuse to start with an empty password), bind to localhost by
   default, limit failed logins for each IP address, log each command.
5. Query protocol (UDP, GameSpy 4) for server lists: MOTD, player count, player names, plugins.
   Off by default.
6. Optional: a small HTTP admin API (JSON) as an alternative to RCON, for web panels. Do this
   only if a user asks for it.

Done when: `mcrcon` connects with the password, runs `/list`, and gets the output. A wrong
password is refused, and five wrong passwords block the IP address for a time.

## Milestone 18: Player UI API (done)

Minigames use these each second. Some parts exist (`debug_scoreboard`). Make them a full API in
the core.

1. Scoreboards: sidebar with no flicker (update only the changed lines), below-name and tab list
   objectives, number formats.
2. Teams: name tag color, prefix and suffix, collision rules, friendly fire, nametag visibility.
3. Boss bars: create, show to a set of players, change progress, color and style.
4. Titles, subtitles and the action bar, with fade times.
5. Tab list: header and footer, custom entries, player list order, latency icons.
6. Sounds (named and registry sounds, at a position or on an entity) and particles (all particle
   types with their options).
7. Dialogs (the 1.21.6+ server dialog screens): notices, confirmations, forms with text inputs.
   These replace many uses of sign and anvil input.
8. Display entities (text, block and item displays) for holograms, with an easy API.

Done when: an example shows a sidebar that updates each tick with no flicker, a boss bar
countdown, a hologram and a dialog form that returns the text to a handler.

**Done 2026-11-30.** New module `ui` in the core. Sidebars: `Player::sidebars_mut` keeps keyed
sidebars with a priority (the highest shows); only changed lines go to the client (a fixed score
for each line index, holders `-lineN`, because the client hides `#` holders). Objectives in the
tab list and below names: `ctx.scoreboard` (`Objective`, `RenderType`, `NumberFormat`).
Teams: `ctx.teams` (color, prefix, suffix, name tags, collision, friendly fire, which the core
damage check uses); removals go before additions so the client never fails a team change. Boss
bars: `ctx.boss_bars` (`BossBar` with viewers; offline viewers drop out). Titles:
`Player::show_title`, `clear_title`, `reset_title`; the action bar uses Set Action Bar Text.
Tab list: `Player::set_tab_list`, `set_list_order`, `set_listed`, `set_list_latency`, and custom
entries in `ctx.tab_list`. Sounds (`Sound`, `GameContext::play_sound`, `play_sound_from`,
`Player::play_sound`, `stop_sound`) and particles (`ParticleEffect` with the sandstone
`Particle`, `GameContext::spawn_particle`). Dialogs: `Dialog::notice`, `confirmation`,
`multi_action` with text, checkbox, option and slider inputs; `Button::on_click` handlers get a
`DialogResponse` (`GameContext::show_dialog`), and all custom clicks fire `CustomClick`. Display
entities: `entity::display` (`TextDisplay`, `BlockDisplay`, `ItemDisplay`, `set_text`).
`DebugScoreboardPlugin` now uses a sidebar behind the other plugins; `/debugscoreboard` brings it
to the front. Sandstone fixes: Show Dialog (play) is "ID or Dialog", Sound Effect has a fixed
point position, `StopSoundDetails::new`, and the team color is a prefixed optional (from the 26.3
client code; the wiki is wrong). `examples/player_ui.rs` passed the test with a 26.3 client.

## Milestone 19: Custom content and registries

1. Let a plugin add to the registries sent in the configuration phase: dimension types, biomes,
   damage types, chat types, enchantments, painting variants, wolf and cat variants, trim
   materials and patterns.
2. Resource pack API: send one or more packs, require a pack, read the result (accepted, loaded,
   failed). Optional: a small HTTP server that hosts a pack from a folder.
3. Custom items: a helper that sets the item model, the components and a custom data ID, and
   finds the custom item again on use.
4. Server links (the pause menu links) and the server brand.

Done when: a plugin adds a custom biome with a custom sky color and a custom item with its own
model from a required resource pack.

## Milestone 20: Permissions

1. A small permission API in the core: `sender.has_permission("node")`, with wildcards.
2. A default provider: groups and players in a TOML file, op levels for the vanilla commands.
3. A trait so that a plugin can replace the provider (for example, with a database or LuckPerms
   over a proxy).
4. Send only the commands that a player can use in the Commands packet.

Done when: a player with no permission does not see or run `/gamemode`, and a group change
updates the command list with no rejoin.

## Milestone 21: Minigame toolkit (optional crate)

This shows the value of Endstone. Put it in an optional crate (for example `endstone-minigame`),
not in the core.

1. Arenas from templates (milestone 7): make an instance for each game, reset or remove it at
   the end.
2. Queues and matchmaking: join a queue, start when there are enough players, countdown.
3. Game states: waiting, starting, running, ending. Events for each change.
4. Teams with colors, spawn points and team chat.
5. Kits (from menus, milestone 6).
6. Spectator mode for dead players.
7. A full example game (for example, a small team PvP or a parkour race) that uses all of these.

Done when: the example game runs three matches at the same time on one server, and each arena
resets after its match.

## Milestone 22: Performance and scale

1. One thread for each instance (from the target architecture in `PLAN.md`). Instances do not
   share state, so this is safe. Transfers between instances go through a queue.
2. A load test: 100 to 500 headless bots (from milestone 10) that move, chat and break blocks.
   Record the tick time and memory.
3. Metrics: a Prometheus endpoint (tick time, TPS, players, entities, loaded chunks, packets in
   and out). Optional, off by default.
4. A `/timings` style command that shows the time for each plugin listener and each system.
5. Packet batching and compression level options.

Done when: 300 bots in 10 instances keep 20 TPS on a normal desktop CPU.

## Milestone 23: Handling special blocks

The core has `BlockPlacementRule` (`block_place` and `block_update`), but only test rules use it
(logs and glass). Many blocks need more than one state from the item. Put the vanilla rules in
`endstone-vanilla` as one plugin. Add to the core only what the trait cannot do now.

Status: partly done. The core has `other_parts` (multi-block placement, one `BlockPlace` with
`other_parts`), `block_use` with the cancelable `BlockUse` event, `sneaking` in
`PlacementState`, direction helpers (`horizontal_facing`, `nearest_looking`) and shape helpers
(`is_face_sturdy`, `can_support_center`). `endstone-vanilla` has `BlocksPlugin` with rules for
fences, walls, panes and bars, stairs, doors, trapdoors, fence gates, torches, signs, banners,
heads, coral fans, ladders, buttons, levers, lanterns, beds, tall plants and double chests.
The `facing` module has the facing of furnaces, pistons, dispensers, observers, hoppers,
shulker boxes, anvils, glazed terracotta and other directional blocks, end rods and lightning
rods, amethyst clusters, repeaters and comparators (with use), campfires, grindstones, bells,
tripwire hooks, the orientation of crafters and jigsaw blocks, and the axis of logs and pillars.
Multi-block break works through `block_update` (a half with no other half becomes air). Still
to do: scheduled block ticks (buttons), slabs, hanging signs, cocoa, big dripleaf, shelf
mushrooms, sounds, and item drops for blocks that break with their support.

### 23.1 Core API changes

1. Multi-block placement: let `block_place` return more than one block (for example, the lower
   and upper half of a door, the head and foot of a bed). Refuse the placement if a block in the
   group cannot be placed. Fire one `BlockPlace` for the group.
2. Multi-block break: when a player breaks one part, remove the other parts too (door, bed, tall
   grass, tall flowers).
3. Block interaction: add a `block_use` method (or a separate `BlockUseRule` trait) for a right
   click on a block. Fire a cancelable `BlockUse` event first. If a rule changes the block, do
   not place the item in the hand.
4. Scheduled block ticks: let a rule ask for a tick after a delay (a button turns off after 20 or
   30 ticks). Use the scheduler for each instance.
5. Give `PlacementState` the player sneak state, so that a sneaking player can place a block on
   a block that has a `block_use` rule.

### 23.2 Facing and directional blocks

1. A helper that finds the facing from the yaw and pitch of the player (horizontal only, or all
   six directions).
2. Horizontal facing, opposite to the player: furnaces, chests, crafters, carved pumpkins,
   stairs (also `half` from the clicked face and the cursor Y).
3. Six-direction facing, to the player: pistons, sticky pistons, dispensers, droppers.
   Observers face away from the player.
4. Facing from the clicked face: end rods, lightning rods, amethyst buds, hoppers (down or the
   opposite of the face), wall torches and signs (the face sets wall or floor type).
5. Axis from the clicked face: logs, pillars, chains, basalt (move the test `LogRule` here).
6. Rotation (16 steps) from the yaw: standing signs, banners, skulls.

### 23.3 Doors, gates, trapdoors and buttons

1. Doors: `facing` from the player, `hinge` from the neighbor blocks and the cursor, `half` for
   the two blocks. Use opens and closes both halves. Iron doors do not open on use.
2. Fence gates: `facing` from the player, `in_wall` when next to a wall. Use opens the gate
   away from the player.
3. Trapdoors: `facing` from the player, `half` (top or bottom) from the clicked face and cursor
   Y. Use opens and closes. Iron trapdoors do not open on use.
4. Buttons and levers: `face` (floor, wall, ceiling) and `facing` from the clicked face. Use
   sets `powered`. A button turns off after its delay (stone 20 ticks, wood 30 ticks).
5. Pressure plates: on top of a solid block only. Entity contact sets `powered` (needs
   milestone 13 for entity positions).
6. Support checks: break a door, button, torch or sign when the block under it or behind it is
   removed (`block_update`).
7. Sounds for open, close and click (needs milestone 18 item 6).

### 23.4 Other special blocks

1. Slabs: top or bottom from the cursor Y, and a second slab of the same type makes a double
   slab.
2. Beds: two blocks, the foot at the clicked position, the head in the facing direction.
3. Waterlogging: set `waterlogged` when the block is placed in water.
4. Connections: fences, walls, glass panes, iron bars (move the test `GlassRule` here).
5. Redstone power output from buttons, levers and plates. Do this with redstone (milestone 11),
   not in this milestone.

Done when: a player places doors, fence gates, trapdoors and buttons in all directions and they
look the same as in vanilla. Use opens and closes them, and a button turns off after its
delay. A piston placed while the player looks down faces up, and a furnace faces the player.
Breaking the block under a door removes both halves with no ghost block.

## Other ideas (no milestone yet)

Write down an idea here before it becomes a milestone.

- **Redstone** (in milestone 11 now). A minimal version (wires, torches, repeaters, pistons) is
  useful for puzzle maps.
- **Map items**: draw custom images and dynamic data on in-game maps (map canvas API).
- **Books and signs**: open a book, read sign edits as text input.
- **Chat**: formatting API with MiniMessage-style tags, chat channels, secure chat (signed
  messages) option.
- **Bedrock players**: test with Geyser behind the proxy. Write down what breaks.
- **Hot reload**: reload script plugins (milestone 12) with no restart.
- **Storage helpers**: a simple key-value store for player data in plugins (SQLite), so that
  each plugin does not write its own.
- **Replays**: record the packets of an instance and play them back to a spectator.
- **Documentation site**: an mdBook guide with a tutorial (first plugin, first minigame) and
  publish to crates.io when sandstone is on crates.io.
- **World border, time and weather** API in the core (the vanilla cycles stay in
  `endstone-vanilla`).
- **Vehicles and riding**: boats, minecarts and horses with player control (needs milestone 13).
