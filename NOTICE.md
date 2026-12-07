# Notice

Scaffolding is licensed under MIT OR Apache-2.0. This license does not cover Minecraft data.
Minecraft is © Mojang Studios / Microsoft Corporation.

## Minecraft data in this repository

Some generated tables contain values from the vanilla data pack of the Minecraft Java Edition
server. These values are the feature lists, structure sets, structures, template pools, and
processor lists. They are in:

- `crates/scaffolding-vanilla/src/worldgen/feature/overworld.rs`
- `crates/scaffolding-vanilla/src/worldgen/structure/data.rs`
- `crates/scaffolding-vanilla/src/worldgen/structure/pools.rs`

They are included only for compatibility and interoperability, under the
[Minecraft EULA](https://www.minecraft.net/en-us/eula) and the
[Minecraft Usage Guidelines](https://www.minecraft.net/en-us/usage-guidelines). They are not
licensed under Scaffolding's license, and they remain the property of Mojang Studios.

## Minecraft data that is not in this repository

The structure templates (`data/minecraft/structure/*.nbt`) are not in this repository. The build
script of `scaffolding-vanilla` (`crates/scaffolding-vanilla/build.rs`) downloads the vanilla server jar from
Mojang's release servers, checks its SHA-1, and puts the templates in the build output
(`target/`). Do not distribute a binary that has these templates unless the Minecraft EULA lets
you. To build without them, set `SCAFFOLDING_SKIP_TEMPLATES=1`.

The reference worlds and the extracted data of `worldgen_reference` are in `target/` and are not
committed.
