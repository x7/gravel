use super::Calls;
use super::wire::{Args, Pack, Spot, Value, ids_tag, item_tag, read_item, slots_tag};
use crate::data::blocks;
use crate::data::recipes::{self, ANY, Ingredient, Recipe};
use crate::game::Game;
use crate::game::block_entity::{BlockEntity, ContainerKind};
use crate::game::containers::Sink;
use crate::item::Slot;
use crate::nbt::{Compound, Tag};
use crate::version::wire;
use crate::world::Dimension;
use crate::world::position::BlockPos;

pub const PLAYER: i32 = 0;
pub const ENDER: i32 = 1;
pub const BLOCK: i32 = 2;
pub const ENTITY: i32 = 3;
pub const CUSTOM: i32 = 4;
pub const WINDOW: i32 = 5;
pub const DOUBLE: i32 = 6;

const WILDCARD: i16 = 32767;

pub const CALLS: Calls = &[
    ("box.create", |game, args| {
        game.last_box += 1;
        game.boxes.insert(game.last_box, vec![None; args.number(0).clamp(0, 1024) as usize]);
        game.last_box.pack()
    }),
    ("box.drop", |game, args| {
        game.boxes.remove(&args.number(0));
        None
    }),
    ("box.type", |game, args| {
        let Spot(dimension, pos) = args.spot(0);
        game.box_type(dimension, pos).pack()
    }),
    ("box.pair", |game, args| {
        let Spot(dimension, pos) = args.spot(0);
        let halves = game.chest_halves(dimension, pos);
        (halves.len() == 2).then(|| block_ref(dimension, &halves)).pack()
    }),
    ("box.half", |_, args| {
        let [_, dimension, spots @ ..] = args.get(0)?.as_ints() else {
            return None;
        };
        let half = spots.as_chunks::<3>().0.get(args.number(1) as usize)?;
        vec![*dimension, half[0], half[1], half[2]].pack()
    }),
    ("box.size", |game, args| (game.box_size(reference(args, 0)) as i32).pack()),
    ("box.get", |game, args| game.box_slot(reference(args, 0), args.number(1) as usize).pack()),
    ("box.all", |game, args| {
        let target = reference(args, 0);
        let slots = (0..game.box_size(target)).map(|slot| game.box_slot(target, slot).cloned().flatten());
        slots_tag(&slots.collect::<Vec<Slot>>()).pack()
    }),
    ("box.set", |game, args| {
        let stack = args.item(2);
        game.set_box_slot(reference(args, 0), args.number(1) as usize, stack);
        None
    }),
    ("box.viewers", |game, args| {
        let target = reference(args, 0);
        ids_tag(game.players.keys().copied().filter(|id| game.window_ref(*id) == target)).pack()
    }),
    ("window.info", info),
    ("window.open", |game, args| {
        let title = args.text(3).to_string();
        game.open_shared(args.number(0), reference(args, 1), args.text(2), &title).pack()
    }),
    ("window.bench", bench),
    ("window.property", |game, args| {
        let player = game.players.get(&args.number(0))?;
        let window = player.window.as_ref()?;
        let (property, value) = (args.number(1) as i16, args.number(2) as i16);
        player.send(wire().window_property(window.id, window.look, property, value));
        true.pack()
    }),
    ("window.close", |game, args| {
        game.close_window(args.number(0), true);
        None
    }),
    ("recipes.all", |_, _| recipes::all().iter().map(write_recipe).collect::<Vec<Tag>>().pack()),
    ("recipes.add", |_, args| {
        recipes::change().push(read_recipe(args.get(0)?.as_compound()?)?);
        true.pack()
    }),
    ("recipes.remove", |_, args| {
        let index = args.number(0) as usize;
        let mut known = recipes::change();
        if index < known.len() {
            known.remove(index);
        }

        None
    }),
    ("recipes.clear", |_, _| {
        recipes::change().clear();
        None
    }),
    ("recipes.reset", |_, _| {
        recipes::reset();
        None
    }),
];

fn reference(args: &Args, index: usize) -> &[i32] {
    args.get(index).map_or(&[], Tag::as_ints)
}

fn block_ref(dimension: Dimension, spots: &[BlockPos]) -> Vec<i32> {
    let kind = [BLOCK, DOUBLE][(spots.len() == 2) as usize];
    let spots = spots.iter().flat_map(|pos| [pos.x, pos.y, pos.z]);

    [kind, dimension.id()].into_iter().chain(spots).collect()
}

fn halves(target: &[i32]) -> impl Iterator<Item = BlockPos> {
    let spots = target.get(2..).unwrap_or(&[]).as_chunks().0;

    spots.iter().map(|[x, y, z]| BlockPos::new(*x, *y, *z))
}

fn half_of(target: &[i32], slot: usize) -> Option<(Dimension, BlockPos, usize)> {
    const HALF: usize = 27;

    let dimension = Dimension::from_id(*target.get(1)?);
    match target[0] == DOUBLE {
        true => Some((dimension, halves(target).nth(slot / HALF)?, slot % HALF)),
        false => Some((dimension, halves(target).next()?, slot)),
    }
}

impl Game {
    pub fn sink_ref(&mut self, dimension: Dimension, sink: Sink) -> (&'static str, Vec<i32>) {
        const HOPPER_SLOTS: usize = 5;

        let cart = match sink {
            Sink::Block(pos) => {
                let halves = self.chest_halves(dimension, pos);
                return (self.box_type(dimension, pos).unwrap_or("CHEST"), block_ref(dimension, &halves));
            }
            Sink::Cart(cart) => cart,
        };
        let slots = self.entities[&cart].slots().map_or(0, Vec::len);

        (["CHEST", "HOPPER"][(slots == HOPPER_SLOTS) as usize], vec![ENTITY, cart])
    }

    fn box_type(&mut self, dimension: Dimension, pos: BlockPos) -> Option<&'static str> {
        if self.world(dimension).chunk(pos.chunk()).is_none() {
            self.load_now(dimension, pos.chunk(), 0);
        }

        match self.world(dimension).block_entity(pos)? {
            BlockEntity::Container(container) => Some(match container.kind {
                ContainerKind::Chest => "CHEST",
                ContainerKind::Dispenser => "DISPENSER",
                ContainerKind::Dropper => "DROPPER",
                ContainerKind::Hopper => "HOPPER",
            }),
            BlockEntity::Furnace(_) => Some("FURNACE"),
            BlockEntity::Brewing(_) => Some("BREWING"),
            BlockEntity::Other { id, .. } => (id == "Beacon").then_some("BEACON"),
            _ => None,
        }
    }

    pub fn box_size(&self, target: &[i32]) -> usize {
        let Some(id) = target.get(1) else {
            return 0;
        };

        match target[0] {
            PLAYER => self.players.get(id).map_or(0, |player| player.inventory.slots.len()),
            ENDER => self.players.get(id).map_or(0, |player| player.ender_chest.len()),
            ENTITY => self.entities.get(id).and_then(|entity| entity.slots()).map_or(0, Vec::len),
            CUSTOM => self.boxes.get(id).map_or(0, Vec::len),
            WINDOW => self.top_places(*id).len(),
            _ => {
                let world = self.world(Dimension::from_id(*id));
                halves(target).filter_map(|pos| Some(world.block_entity(pos)?.slots()?.len())).sum()
            }
        }
    }

    pub fn box_slot(&self, target: &[i32], slot: usize) -> Option<&Slot> {
        let id = *target.get(1)?;
        match target[0] {
            PLAYER => self.players.get(&id)?.inventory.slots.get(slot),
            ENDER => self.players.get(&id)?.ender_chest.get(slot),
            ENTITY => self.entities.get(&id)?.slots()?.get(slot),
            CUSTOM => self.boxes.get(&id)?.get(slot),
            WINDOW => Some(self.peek(id, *self.top_places(id).get(slot)?)),
            _ => {
                let (dimension, pos, slot) = half_of(target, slot)?;
                self.world(dimension).block_entity(pos)?.slots()?.get(slot)
            }
        }
    }

    pub fn box_slot_mut(&mut self, target: &[i32], slot: usize) -> Option<&mut Slot> {
        let id = *target.get(1)?;
        match target[0] {
            PLAYER => {
                let player = self.players.get_mut(&id)?;
                player.show_pockets();
                player.inventory.slots.get_mut(slot)
            }
            ENDER => self.players.get_mut(&id)?.ender_chest.get_mut(slot),
            ENTITY => self.entities.get_mut(&id)?.slots_mut()?.get_mut(slot),
            CUSTOM => self.boxes.get_mut(&id)?.get_mut(slot),
            WINDOW => {
                let place = *self.top_places(id).get(slot)?;
                self.window_slot_mut(id, place)
            }
            _ => {
                let (dimension, pos, slot) = half_of(target, slot)?;
                self.world_mut(dimension).block_entity_mut(pos)?.slots_mut()?.get_mut(slot)
            }
        }
    }

    fn set_box_slot(&mut self, target: &[i32], slot: usize, stack: Slot) {
        if let Some(place) = self.box_slot_mut(target, slot) {
            *place = stack;
        }

        if matches!(target.first(), Some(&BLOCK | &DOUBLE))
            && let Some((dimension, pos, _)) = half_of(target, slot)
        {
            self.containers_changed(dimension, pos);
        }
    }

    pub fn window_ref(&self, id: i32) -> Vec<i32> {
        let player = &self.players[&id];
        let window = player.window.as_ref();
        if let Some(shared) = window.and_then(|window| window.shared.clone()) {
            return shared;
        }

        let Some(window) = window else {
            return vec![WINDOW, id];
        };

        match (window.type_name(), window.entity) {
            ("ENDER_CHEST", _) => vec![ENDER, id],
            ("WORKBENCH" | "ENCHANTING" | "ANVIL" | "BEACON" | "MERCHANT", _) => vec![WINDOW, id],
            (_, Some(entity)) => vec![ENTITY, entity],
            _ => block_ref(player.body.dimension, &window.blocks),
        }
    }
}

fn info(game: &mut Game, args: &Args) -> Value {
    let id = args.number(0);
    let window = game.players.get(&id)?.window.as_ref();
    let (kind, title) = window.map_or(("CRAFTING", "Crafting".to_string()), |window| {
        (window.type_name(), crate::text::legacy_from_json(&window.title))
    });

    Compound::new().with("type", kind).with("ref", game.window_ref(id)).with("title", title).pack()
}

fn bench(game: &mut Game, args: &Args) -> Value {
    let (id, Spot(dimension, pos), forced) = (args.number(0), args.spot(1), args.flag(3));
    let (block, open): (u16, fn(&mut Game, i32, BlockPos)) = match args.text(2) {
        "WORKBENCH" => (blocks::CRAFTING_TABLE, Game::open_crafting),
        _ => (blocks::ENCHANTING_TABLE, Game::open_enchanting),
    };
    if !forced && game.world(dimension).block(pos).id() != block || !game.players.contains_key(&id) {
        return false.pack();
    }

    open(game, id, pos);
    if let Some(window) = &mut game.players.get_mut(&id)?.window {
        window.forced = forced;
    }

    true.pack()
}

fn write_recipe(recipe: &Recipe) -> Tag {
    let part = |part: &Option<Ingredient>| {
        let part = part.map(|part| {
            let damage = [part.damage, WILDCARD][(part.damage == ANY) as usize];
            Compound::new().with("id", part.id).with("Count", 1).with("Damage", damage)
        });

        Tag::Compound(part.unwrap_or_default())
    };

    Tag::Compound(
        Compound::new()
            .with("result", item_tag(&recipe.result))
            .with("width", recipe.width)
            .with("parts", recipe.parts.iter().map(part).collect::<Vec<Tag>>()),
    )
}

fn read_recipe(saved: &Compound) -> Option<Recipe> {
    let part = |tag: &Tag| {
        let stack = read_item(tag)?;
        let damage = [stack.damage, ANY][matches!(stack.damage, ANY | WILDCARD) as usize];

        Some(Ingredient { id: stack.id, damage })
    };

    Some(Recipe {
        width: saved.int_or("width", 0) as i32,
        parts: saved.list("parts").iter().map(part).collect(),
        result: read_item(saved.get("result")?)?,
    })
}
