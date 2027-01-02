# Adding a Minecraft version

The game code never asks which version is running. It asks for a rule, like `rules().spectators`, or it uses `wire()` to talk to the client. A version is only the list of its answers, so adding one should not touch the rest of the game.

`src/version/v1_7_10` is a complete example, and `src/version/v1_7_5.rs` and `src/version/v1_6_1.rs` show how small a version can be when it is close to another one.

Versions build on each other: each one only lists what differs from the next newer one, from alpha 1.2.0 up to 1.8.

## The parts of a version

| Part | What it holds |
| --- | --- |
| `VERSION` | Name, other names that work too, protocol number |
| `data/<version>/*.json` | Blocks, items, foods, recipes, enchantments |
| `RULES` | How the game behaves: missing commands and mobs, prices, fighting, world generation |
| `wire.rs` | Packets sent to the client, only those that differ |
| `incoming.rs` | Packets read from the client, only those that differ, the rest goes to `read_shared` |

## Steps

1. Make `src/version/v1_x/mod.rs` and add its `VERSION` to `ALL` in `src/version/mod.rs`. It can now be picked in `gravel.toml`.
2. Take over everything that stays the same and write down only the differences:

   ```rust
   const RULES: Rules = Rules {
       spectators: false,
       missing_mobs: &[MobKind::Rabbit],
       ..v1_8_9::RULES
   };
   ```

   `Data`, `Ground`, `Rooms`, `Fight`, `Handling` (blocks, items and messages), `Wild` (mobs), `Basics` (hunger, experience, creative mode and bows) `Olden` (what only the oldest versions do) `Early` (what only beta 1.5 and older do) `Bare` (what only beta 1.4 and older do) `Dawn` (what only beta 1.3 and older do) `Raw` (what only beta 1.2 and older do) `Crude` (what only beta 1.1 and older do) and `Primal` (what only alpha does) work the same way.
3. Implement `Wire` for the packets that differ. `based_on` names the version it builds on, and every function that is not written down goes there. Inside a packet call other packets with `wire()`, not `self`, or a version that builds on yours gets the wrong one.
4. Add the JSON files that changed to `data/`, and point the rest at an existing version.
5. If the game does something no rule covers yet, add a field to `Rules` and give every version its value. Do not compare version names in game code.

`missing_commands` and `missing_game_rules` hold what came right after the version, and point to the list of the next newer one.

`own_recipes` holds recipes only that version has, `own_foods` foods that fill differently, `never_stacked` the items it does not stack, `own_stacks` those with another limit, `own_titles` windows with another name, and `own_boxes` the blocks with other collision boxes, one list per metadata value. `own_shapes` in `Ground` holds biomes with other heights.

`own_hardness`, `own_speeds` and `own_drops` in `Data` change how long blocks take to dig, how much a tool helps, and what is left of them. `needs_pickaxe` adds blocks that only drop for a pickaxe, and `never_burns` holds blocks that fire leaves alone. `fauna` in `Wild` holds which mobs spawn, how often and how many, and `own_health`, `bites` and `own_drops` what they are like. `armor` in `Fight` holds how much armor protects and how it wears.

Lists can not be spread like the rest. `with` adds entries to the list of another version, `without` leaves out recipes.

A version without JSON files of its own can leave things out of another version's with `unknown_ids`, `unknown_recipes` and `unknown_enchantments`.

Land comes from a `Land`: `Layered` since beta 1.8 and `Climatic` before, which `climatic` in `Ground` picks. `vanishing` in `Wild` holds the animals that disappear when nobody is near.

Before 1.2 worlds are saved in the older `.mcr` files and are 128 blocks high, which `Saves::Columns` and `build_height` switch on. Beta 1.2 and older keep every chunk in a file of its own, which is `Saves::Files`.

Items a version does not have are left out of its chests and of what mobs drop on their own.

`leaf_mark` is how leaves are marked that may rot. Without one every leaf remembers the side a log holds it from, which is what beta 1.0 does.

In alpha the game of a player keeps track of its own items and only tells the server what it has, which `players_keep_their_items` in `Primal` switches on.

Commands a version does not have are hidden from players and command blocks. The console may still use all of them.

## Checking it

- `GRAVEL_VERSION=1.x cargo test` runs the unit tests as that version. In a test, `before("1.x")` tells whether the version is older than another.
- `tests/old.mjs` plays alpha 1.2 to release 1.7 and `tests/old_play.mjs` beta 1.0 to release 1.7 with a small client, `tests/old_client.mjs` speaks the packets of alpha 1.2 to release 1.6 and `tests/four.mjs` checks what only beta 1.0 to release 1.4 do. `tests/first.mjs` checks where 1.0 and 1.1 differ, `tests/beta.mjs` where beta 1.8 and 1.0 do, `tests/early.mjs` where beta 1.7 and beta 1.8 do, `tests/sixth.mjs` where beta 1.6 and beta 1.7 do, `tests/fifth.mjs` where beta 1.5 and beta 1.6 do, `tests/fourth.mjs` where beta 1.4 and beta 1.5 do, `tests/third.mjs` where beta 1.3 and beta 1.4 do, `tests/second.mjs` where beta 1.2 and beta 1.3 do, `tests/crude.mjs` where beta 1.1 and beta 1.2 do, and `tests/alpha.mjs` checks what only alpha does. `tests/home.mjs` checks beds and where people come back in versions of every age. `tests/original.mjs` checks numbers and messages taken from the original servers. `tests/fires.mjs` checks how fire burns in versions of every age, and `tests/leaves.mjs` how leaves rot. Copy the parts you need for the new version.
- `src/world/generator/reference.rs` compares generated worlds with worlds made by a real server. Put those in a folder and run:

  ```sh
  GRAVEL_VERSION=1.x GRAVEL_REFERENCE=<folder> cargo test --release -- --ignored --nocapture replayed_world
  ```

  It prints every kind of block that differs, and every chest with other loot.

Join with the real game too, not only with bots. An old game closes itself when it gets an item it does not know, or an arm swing from a mob before 1.4.

Open a Gravel world with a real server of that version, and the other way round. Old versions refuse a whole chunk when one number is saved with another type, which is what `exact_numbers` and `block_to_saved` are for.

Find out how the original behaves by watching it, and write your own code for it. Do not copy code from the original game.
