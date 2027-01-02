# Gravel

A Minecraft server written from scratch in Rust. You pick the version, any from alpha 1.2.0 to 1.8.9. One file, and Java only if you want plugins.

> [!WARNING]
> **Gravel is experimental.** There will be bugs, and it is not ready for proper use. Do not run a real server on it yet, and keep a backup of any world you open with it.
>
> Only **Minecraft alpha 1.2.0 to alpha 1.2.6**, **beta 1.0 to beta 1.0.2**, **beta 1.1 to beta 1.1_02**, **beta 1.2 to beta 1.2_02**, **beta 1.3 to beta 1.3_01**, **beta 1.4 to beta 1.4_01**, **beta 1.5 to beta 1.5_01**, **beta 1.6 to beta 1.6.6**, **beta 1.7 to beta 1.7.3**, **beta 1.8 to beta 1.8.1**, **1.0 to 1.0.1**, **1.1**, **1.2.1 to 1.2.5**, **1.3 to 1.3.2**, **1.4 to 1.4.7**, **1.5 to 1.5.2**, **1.6.1 to 1.6.4**, **1.7.2 to 1.7.10** and **1.8 to 1.8.9** are supported right now. Other versions are coming soon.

It starts in under a second and works with the normal client of the version you picked.

## Run it

Download a build for Linux, Windows or macOS from the [latest release](https://github.com/x7/gravel/releases/tag/latest) and start it in an empty folder. Or build it yourself with [Rust](https://rustup.rs):

```sh
cargo build --release
mkdir server && cd server
../target/release/gravel
```

The first start creates `gravel.toml` with every setting explained, and a new world. Join at `localhost`.

Type `op <your name>` in the console to use commands in game, and `stop` to save and quit.

## Pick a version

Set `version` in `gravel.toml`, or start with `gravel --version 1.7.10`. Players need a game that fits:

| `version` | Who can join |
| --- | --- |
| `1.8` to `1.8.9` | Everyone from 1.8 to 1.8.9 |
| `1.7.6` to `1.7.10` | Everyone from 1.7.6 to 1.7.10 |
| `1.7.2` to `1.7.5` | Everyone from 1.7.2 to 1.7.5 |
| `1.6.4` | Only 1.6.4 |
| `1.6.2` | Only 1.6.2 |
| `1.6.1` | Only 1.6.1 |
| `1.5.2` | Only 1.5.2 |
| `1.5` to `1.5.1` | Everyone from 1.5 to 1.5.1 |
| `1.4.6` to `1.4.7` | Everyone from 1.4.6 to 1.4.7 |
| `1.4.4` to `1.4.5` | Everyone from 1.4.4 to 1.4.5 |
| `1.4.3` | Only 1.4.3 |
| `1.4` to `1.4.2` | Everyone from 1.4 to 1.4.2 |
| `1.3` to `1.3.2` | Everyone from 1.3 to 1.3.2 |
| `1.2.4` to `1.2.5` | Everyone from 1.2.4 to 1.2.5 |
| `1.2.1` to `1.2.3` | Everyone from 1.2.1 to 1.2.3 |
| `1.1` | Only 1.1 |
| `1.0` to `1.0.1` | Everyone from 1.0 to 1.0.1 |
| `b1.8` to `b1.8.1` | Everyone from beta 1.8 to beta 1.8.1 |
| `b1.7` to `b1.7.3` | Everyone from beta 1.7 to beta 1.7.3 |
| `b1.6` to `b1.6.6` | Everyone from beta 1.6 to beta 1.6.6 |
| `b1.5` to `b1.5_01` | Everyone from beta 1.5 to beta 1.5_01 |
| `b1.4` to `b1.4_01` | Everyone from beta 1.4 to beta 1.4_01 |
| `b1.3` to `b1.3_01` | Everyone from beta 1.3 to beta 1.3_01 |
| `b1.2` to `b1.2_02` | Everyone from beta 1.2 to beta 1.2_02 |
| `b1.1_02` | Only beta 1.1_02 |
| `b1.1` to `b1.1_01` | Everyone from beta 1.0 to beta 1.1_01 |
| `b1.0` to `b1.0.2` | Everyone from beta 1.0 to beta 1.1_01 |
| `a1.2.4_01` to `a1.2.6` | Everyone from alpha 1.2.4_01 to alpha 1.2.6 |
| `a1.2.3` to `a1.2.3_05` | Everyone from alpha 1.2.3 to alpha 1.2.3_05 |
| `a1.2.2` | Only alpha 1.2.2 |
| `a1.2.0` to `a1.2.1_01` | Everyone from alpha 1.2.0 to alpha 1.2.1_01 |

Gravel then plays like it: the blocks, items, recipes, trades, commands and the world it generates.

Use one world folder per row. The three 1.6 versions can share one, and so can all of 1.5 and all of beta 1.1.

## Options

```
gravel --version 1.7.10   run another Minecraft version
gravel --port 25566       use another port
gravel --world lobby      use another world folder
gravel --offline          skip the account check, for testing only
```

## What works

- Combat with the old rules: knockback, sprint hits, crits, blocking, rods, bows, armor and enchantments
- Survival: mining, crafting, smelting, brewing, enchanting, anvils, farming, hunger, beds, experience
- Overworld, nether and end, with every biome
- Villages with zombie sieges, temples, witch huts, strongholds, mineshafts, dungeons, ocean monuments and nether fortresses, with loot
- Every mob of the version, including the ender dragon and the wither, plus taming, breeding, horses and villager trading
- Boats, minecarts, item frames, paintings, armor stands, leads, maps, banners and fireworks
- Redstone with repeaters, comparators, pistons, slime blocks, hoppers, rails, tripwire, beacons and command blocks
- Scoreboards, teams, titles, achievements and statistics
- Almost all commands with target selectors, a whitelist, bans, operators, BungeeCord forwarding

In 1.7 everything that came with 1.8 is gone, like slime blocks, armor stands, rabbits, ocean monuments, spectators and `/title`.

In 1.6 the additions of 1.7 are gone as well, like stained glass, packed ice, acacia and dark oak, the newer flowers and fish, and biomes such as the mesa and the savanna.

In 1.5 there are no horses, leads, name tags, carpets, hay bales, coal blocks or hardened clay either, and health only changes in half hearts.

In 1.4 there are no comparators, hoppers, droppers, daylight sensors, trapped chests, quartz, redstone blocks, scoreboards or teams either, and bone meal grows crops at once. Fireworks and enchanted books start with 1.4.6.

In 1.3 there are no anvils, beacons, item frames, flower pots, heads, command blocks, carrots, potatoes, witches, bats, wither or `/gamerule` either, and leather can not be dyed.

In 1.2 there are no emeralds, villager trading, ender chests, tripwire, cocoa pods, book and quill, desert or jungle temples or adventure mode either. Before 1.2.4 every log gives the same planks.

In 1.1 there are no jungles, ocelots, iron golems, redstone lamps, fire charges, bottles o' enchanting, desert wells or zombie sieges either, stairs and slabs can not be placed upside down, and worlds are 128 blocks high.

In 1.0 there are no spawn eggs, bow enchantments, beaches or hills inside other biomes either. Walking over farmland ruins it, sheep never grow their wool back, and fence gates ignore redstone.

In beta 1.8 there is no End, enchanting, brewing or breeding, and no nether fortresses, villagers, snow golems, mooshrooms, blazes or magma cubes. Swords hit harder but never critically, armor protects less the more it is worn, endermen burn in daylight, and boats survive a crash. Sleep somewhere dark or in the open and a monster may wake you up.

In beta 1.7 and older there is no hunger, sprinting, experience or creative mode either, and no endermen, cave spiders, silverfish, mineshafts, strongholds or villages. Food heals at once and does not stack, bows shoot without drawing, and animals wander off and come back all the time. The land is the old one, shaped by how warm and wet it is, and matches worlds made by the real game.

Beta 1.6 has no pistons or shears: hit a sheep to get its wool. TNT lights when you break it, cobwebs come off at a touch, and nothing stands on top of a fence.

Servers of beta 1.5 and older have a single world, so portals lead nowhere. A broken dispenser or furnace takes what is inside with it, hoeing grass can turn up seeds, and fire burns out fast.

Beta 1.4 has no rain or snowfall, no powered or detector rails, no cobwebs, no statistics and no shift clicking. There is one kind of sapling, water takes almost any block, and mobs walk into lava.

Beta 1.3 has no wolves, no cookies and no brown or pink sheep. Sleeping skips the night, but you always come back at the world spawn.

In alpha 1.2 every player's own game keeps track of what they carry, just like back then. The server has to believe it, so only play with people you trust. Leaves never rot and eggs can not be thrown. Bows and snowballs do nothing before 1.2.4, nobody gets hurt before 1.2.3, and buckets and boats do nothing before 1.2.2.

## Plugins

Gravel runs Spigot plugins made for 1.8. Put them in the `plugins` folder and install Java 8, everything else stays the same. Without plugins Java is never started.

The first start with plugins downloads the Spigot API and the libraries it needs. Set `java` in `gravel.toml` if Java 8 is not found on its own.

EssentialsX and Vault work. Plugins that reach into the original server's own code (`net.minecraft.server`) mostly do not. Extra worlds and custom world generators are not supported either. On 1.7 and older plugins still see the 1.8 API, and this has been tested much less.

## Worlds

The same seed gives the same biomes, terrain, caves and structures as the original game, down to the rooms and the loot in their chests. Trees and ores can differ a little where chunks meet, because the original depends on the order in which they were explored.

Worlds are saved in the normal format of the version, so you can move them between Gravel and other servers of that version.

## Known gaps

- Only the normal, flat and void world types. No large biomes, amplified, customized or superflat presets
- Natural mob spawning is simplified, so mob farms can give other rates than the original game
- Combat, redstone and mobs are only covered by Gravel's own tests, so that is where most bugs will be

Found a bug? [Open an issue](https://github.com/x7/gravel/issues) and say which version you run, what happened and what the original game does instead.

## Tests

```sh
cargo test
GRAVEL_VERSION=1.7.10 cargo test
GRAVEL_VERSION=1.7.5 cargo test
GRAVEL_VERSION=1.6.4 cargo test
GRAVEL_VERSION=1.5.2 cargo test
GRAVEL_VERSION=1.4.7 cargo test
GRAVEL_VERSION=1.3.2 cargo test
GRAVEL_VERSION=1.2.5 cargo test
GRAVEL_VERSION=1.1 cargo test
GRAVEL_VERSION=1.0 cargo test
GRAVEL_VERSION=b1.8.1 cargo test
GRAVEL_VERSION=b1.5_01 cargo test
GRAVEL_VERSION=b1.4_01 cargo test
GRAVEL_VERSION=b1.3_01 cargo test
GRAVEL_VERSION=b1.2_01 cargo test
GRAVEL_VERSION=b1.1_02 cargo test
GRAVEL_VERSION=a1.2.6 cargo test
cd tests && npm install && cd ..
tests/all.sh
```

`tests/all.sh` starts real servers and plays on them with bots. The plugin tests need Java 8 and are skipped until `tests/plugin/build.sh` has run. `tests/load.mjs` joins with 60 players at once and `tests/fuzz.mjs` sends broken packets.

## More versions

Every version is its own small folder that lists only what is different. [docs/versions.md](docs/versions.md) explains how to add one.

## License

MIT. See [NOTICE](NOTICE) for the projects it builds on. Gravel contains no Mojang code and is not affiliated with Mojang or Microsoft.
