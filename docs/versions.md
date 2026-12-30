# Adding a Minecraft version

The game code never asks which version is running. It asks for a rule, like `rules().spectators`, or it uses `wire()` to talk to the client. A version is only the list of its answers, so adding one should not touch the rest of the game.

`src/version/v1_7_10` is a complete example, and `src/version/v1_7_5.rs` shows how small a version can be when it is close to another one.

## The parts of a version

| Part | What it holds |
| --- | --- |
| `VERSION` | Name, other names that work too, protocol number |
| `data/<version>/*.json` | Blocks, items, foods, recipes, enchantments |
| `RULES` | How the game behaves: missing commands and mobs, prices, world generation |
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

   `Data`, `Ground` and `Rooms` work the same way.
3. Implement `Wire` for the packets that differ. Every function already has the 1.8 packet as its default.
4. Add the JSON files that changed to `data/`, and point the rest at an existing version.
5. If the game does something no rule covers yet, add a field to `Rules` and give every version its value. Do not compare version names in game code.

## Checking it

- `GRAVEL_VERSION=1.x cargo test` runs the unit tests as that version.
- `tests/old.mjs` and `tests/old_play.mjs` play 1.7.10 with a small client. Copy the parts you need for the new version.
- `src/world/generator/reference.rs` compares generated worlds with worlds made by a real server. Put those in a folder and run:

  ```sh
  GRAVEL_VERSION=1.x GRAVEL_REFERENCE=<folder> cargo test --release -- --ignored --nocapture replayed_world
  ```

  It prints every kind of block that differs, and every chest with other loot.

Find out how the original behaves by watching it, and write your own code for it. Do not copy code from the original game.
