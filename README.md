# Gravel

A Minecraft 1.8.9 server written from scratch in Rust. One file, and Java only if you want plugins.

> [!WARNING]
> **Gravel is experimental.** There will be bugs, and it is not ready for proper use. Do not run a real server on it yet, and keep a backup of any world you open with it.
>
> Only **Minecraft 1.8.9** is supported right now. Other versions are coming soon.

It starts in under a second and works with the normal 1.8.9 client.

## Run it

Download a build for Linux, Windows or macOS from the [latest release](https://github.com/x7/gravel/releases/tag/latest) and start it in an empty folder. Or build it yourself with [Rust](https://rustup.rs):

```sh
cargo build --release
mkdir server && cd server
../target/release/gravel
```

The first start creates `gravel.toml` with every setting explained, and a new world. Join at `localhost`.

Type `op <your name>` in the console to use commands in game, and `stop` to save and quit.

```
gravel --port 25566       use another port
gravel --world lobby      use another world folder
gravel --offline          skip the account check, for testing only
```

## What works

- Combat with the 1.8 rules: knockback, sprint hits, crits, blocking, rods, bows, armor and enchantments
- Survival: mining, crafting, smelting, brewing, enchanting, anvils, farming, hunger, beds, experience
- Overworld, nether and end, with all 1.8 biomes
- Villages with zombie sieges, temples, witch huts, strongholds, mineshafts, dungeons, ocean monuments and nether fortresses, with loot
- Every 1.8 mob, including the ender dragon and the wither, plus taming, breeding, horses and villager trading
- Boats, minecarts, item frames, paintings, armor stands, leads, maps, banners and fireworks
- Redstone with repeaters, comparators, pistons, slime blocks, hoppers, rails, tripwire, beacons and command blocks
- Scoreboards, teams, titles, achievements and statistics
- Almost all 1.8 commands with target selectors, a whitelist, bans, operators, BungeeCord forwarding

## Plugins

Gravel runs Spigot plugins made for 1.8. Put them in the `plugins` folder and install Java 8, everything else stays the same. Without plugins Java is never started.

The first start with plugins downloads the Spigot API and the libraries it needs. Set `java` in `gravel.toml` if Java 8 is not found on its own.

EssentialsX and Vault work. Plugins that reach into the original server's own code (`net.minecraft.server`) mostly do not. Extra worlds and custom world generators are not supported either.

## Worlds

The same seed gives the same biomes, terrain, caves and structures as the original game, down to the rooms and the loot in their chests. Trees and ores can differ a little where chunks meet, because the original depends on the order in which they were explored.

Worlds are saved in the normal 1.8 format, so you can move them between Gravel and other 1.8 servers.

## Known gaps

- Only the normal, flat and void world types. No large biomes, amplified, customized or superflat presets
- Natural mob spawning is simplified, so mob farms can give other rates than the original game
- Combat, redstone and mobs are only covered by Gravel's own tests, so that is where most bugs will be

Found a bug? [Open an issue](https://github.com/x7/gravel/issues) and say what happened and what 1.8.9 does instead.

## Tests

```sh
cargo test
cd tests && npm install && cd ..
tests/all.sh
```

`tests/all.sh` starts real servers and plays on them with bots. The plugin tests need Java 8 and are skipped until `tests/plugin/build.sh` has run. `tests/load.mjs` joins with 60 players at once and `tests/fuzz.mjs` sends broken packets.

## License

MIT. See [NOTICE](NOTICE) for the projects it builds on. Gravel contains no Mojang code and is not affiliated with Mojang or Microsoft.
