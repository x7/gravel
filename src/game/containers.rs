use super::Game;
use super::block_entity::{BlockEntity, Brewing, ContainerKind, Furnace};
use super::entity::{Arrow, Entity, EntityKind, Thrown};
use super::inventory::merge_into;
use super::mob;
use super::placing::BUCKET_CONTENTS;
use super::plugins::wire::Spot;
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::data::smelting;
use crate::item::{ItemStack, Slot, take_from};
use crate::version::rules;
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Face, Vec3};
use crate::{fire, refused};

const COOK_TICKS: i32 = 200;
const HOPPER_PAUSE: i32 = 8;

#[derive(Clone, Copy, PartialEq)]
pub enum Sink {
    Block(BlockPos),
    Cart(i32),
}

#[derive(Default)]
struct Plan {
    burns: Option<i32>,
    made: Option<Slot>,
}

fn smelted(furnace: &Furnace) -> Option<ItemStack> {
    let result = smelting::result(furnace.slots[0].as_ref()?)?;
    let fits = furnace.slots[2]
        .as_ref()
        .is_none_or(|output| output.stacks_with(&result) && output.count + result.count <= output.max_stack());

    fits.then_some(result)
}

fn light_fuel(furnace: &mut Furnace, ticks: Option<i32>) {
    let Some(fuel) = furnace.slots[1].clone() else {
        return;
    };

    furnace.burning = ticks.unwrap_or_else(|| smelting::burn_time(&fuel)).max(0);
    furnace.burn_total = furnace.burning;
    if furnace.burning == 0 {
        return;
    }

    take_from(&mut furnace.slots[1], 1);
    if fuel.id == items::LAVA_BUCKET && !rules().olden.lava_burns_the_bucket {
        furnace.slots[1] = Some(ItemStack::new(items::BUCKET, 1, 0));
    }
}

fn tick_furnace(furnace: &mut Furnace, plan: Plan) -> bool {
    let was_burning = furnace.burning > 0;
    furnace.burning = (furnace.burning - 1).max(0);
    let result = smelted(furnace);
    if furnace.burning == 0 && result.is_some() {
        light_fuel(furnace, plan.burns);
    }

    let burning = furnace.burning > 0;
    let Some(result) = result.filter(|_| burning) else {
        furnace.cooked = match burning {
            true => 0,
            false => (furnace.cooked - 2).max(0),
        };
        return was_burning != burning;
    };

    furnace.cooked += 1;
    if furnace.cooked >= COOK_TICKS {
        furnace.cooked = 0;
        if let Some(mut made) = plan.made.unwrap_or(Some(result)) {
            take_from(&mut furnace.slots[0], 1);
            merge_into(&mut furnace.slots[2], &mut made, 64);
        }
    }

    was_burning != burning
}

fn base_brew(ingredient: i16) -> Option<i16> {
    use items::*;

    let ret = match ingredient {
        NETHER_WART => 16,
        GLOWSTONE_DUST => 32,
        REDSTONE => 64,
        FERMENTED_SPIDER_EYE => 8200,
        SUGAR | MAGMA_CREAM | BLAZE_POWDER | SPECKLED_MELON | SPIDER_EYE | GHAST_TEAR | RABBIT_FOOT => 8192,
        _ => return None,
    };

    Some(ret)
}

fn awkward_brew(ingredient: &ItemStack) -> Option<i16> {
    use items::*;

    let kind = match ingredient.id {
        GHAST_TEAR => 1,
        SUGAR => 2,
        MAGMA_CREAM => 3,
        SPIDER_EYE => 4,
        SPECKLED_MELON => 5,
        GOLDEN_CARROT => 6,
        FERMENTED_SPIDER_EYE => 8,
        BLAZE_POWDER => 9,
        RABBIT_FOOT => 11,
        FISH if ingredient.damage == 3 => 13,
        _ => return None,
    };

    Some(8192 + kind)
}

fn spoiled(kind: i16) -> Option<i16> {
    match kind {
        2 | 3 | 11 => Some(10),
        4 | 5 | 13 => Some(12),
        6 => Some(14),
        1 | 9 => Some(8),
        _ => None,
    }
}

pub fn brew(potion: i16, ingredient: &ItemStack) -> Option<i16> {
    const LONG: i16 = 64;
    const STRONG: i16 = 32;

    if ingredient.id == items::GUNPOWDER {
        return (potion & 0x2000 != 0).then_some(potion & !0x2000 | 0x4000);
    }

    let kind = potion & 15;
    if potion == 16 {
        return awkward_brew(ingredient);
    }

    if kind == 0 {
        return base_brew(ingredient.id).filter(|result| potion == 0 || *result == 8200);
    }

    let instant = matches!(kind, 5 | 12);
    match ingredient.id {
        items::REDSTONE if !instant && potion & LONG == 0 => Some(potion & !STRONG | LONG),
        items::GLOWSTONE_DUST if matches!(kind, 1 | 2 | 4 | 5 | 9 | 11 | 12) && potion & STRONG == 0 => {
            Some(potion & !LONG | STRONG)
        }
        items::FERMENTED_SPIDER_EYE => {
            let new = spoiled(kind)?;
            let kept = match new {
                12 => potion & !LONG,
                _ => potion & !STRONG,
            };
            Some(kept & !15 | new)
        }
        _ => None,
    }
}

fn can_brew(brewing: &Brewing) -> bool {
    let Some(ingredient) = &brewing.slots[3] else {
        return false;
    };

    let potions = brewing.slots[..3].iter().flatten().filter(|stack| stack.id == items::POTION);

    potions.filter_map(|stack| brew(stack.damage, ingredient)).next().is_some()
}

fn tick_brewing(brewing: &mut Brewing) -> bool {
    let ingredient = brewing.slots[3].as_ref().map_or(0, |stack| stack.id);
    if brewing.time_left == 0 {
        if can_brew(brewing) {
            brewing.time_left = rules().olden.brewing_ticks;
            brewing.ingredient = ingredient;
        }

        return false;
    }

    brewing.time_left -= 1;
    if !can_brew(brewing) || brewing.ingredient != ingredient {
        brewing.time_left = 0;
        return false;
    }

    if brewing.time_left > 0 {
        return false;
    }

    let ingredient = take_from(&mut brewing.slots[3], 1).unwrap();
    for stack in brewing.slots[..3].iter_mut().flatten() {
        stack.damage = brew(stack.damage, &ingredient).unwrap_or(stack.damage);
    }

    true
}

fn thrown_kind(stack: &ItemStack) -> Option<EntityKind> {
    let kind = match stack.id {
        items::ARROW => {
            return Some(EntityKind::Arrow(Arrow {
                damage: 2.0,
                punch: 0,
                critical: false,
                can_pick_up: true,
                stuck_in: None,
                stuck_ticks: 0,
            }));
        }
        items::EGG => Thrown::Egg,
        items::SNOWBALL => Thrown::Snowball,
        items::EXPERIENCE_BOTTLE => Thrown::ExperienceBottle,
        items::FIRE_CHARGE => Thrown::SmallFireball,
        items::POTION if stack.damage & 0x4000 != 0 => Thrown::Potion,
        _ => return None,
    };

    Some(EntityKind::Thrown {
        kind,
        stack: stack.clone(),
    })
}

fn insert_slots(entity: &BlockEntity, from: Face, stack: &ItemStack) -> Vec<usize> {
    match entity {
        BlockEntity::Container(container) => (0..container.slots.len()).collect(),
        BlockEntity::Furnace(_) if from == Face::Up => vec![0],
        BlockEntity::Furnace(_) if smelting::burn_time(stack) > 0 => vec![1],
        BlockEntity::Brewing(_) if from == Face::Up => vec![3],
        BlockEntity::Brewing(brewing) if stack.id == items::POTION => {
            (0..3).filter(|slot| brewing.slots[*slot].is_none()).collect()
        }
        _ => Vec::new(),
    }
}

fn extract_slots(entity: &BlockEntity) -> Vec<usize> {
    match entity {
        BlockEntity::Container(container) => (0..container.slots.len()).collect(),
        BlockEntity::Furnace(_) => vec![2],
        BlockEntity::Brewing(_) => vec![0, 1, 2],
        _ => Vec::new(),
    }
}

impl Game {
    pub fn tick_containers(&mut self) {
        for dimension in Dimension::ALL {
            let world = self.world_mut(dimension);
            let working = |entity: &BlockEntity| match entity {
                BlockEntity::Furnace(_) | BlockEntity::Brewing(_) => true,
                BlockEntity::Container(container) => container.kind == ContainerKind::Hopper,
                BlockEntity::Other { id, .. } => matches!(id.as_str(), "MobSpawner" | "Beacon" | "DLDetector"),
                _ => false,
            };
            let positions: Vec<BlockPos> = world
                .chunks_mut()
                .flat_map(|chunk| chunk.block_entities.iter())
                .filter(|(_, entity)| working(entity))
                .map(|(pos, _)| *pos)
                .collect();
            positions.into_iter().for_each(|pos| self.tick_container(dimension, pos));
        }
    }

    fn plan_smelting(&mut self, dimension: Dimension, pos: BlockPos) -> Plan {
        let mut plan = Plan::default();
        let Some(BlockEntity::Furnace(furnace)) = self.world(dimension).block_entity(pos) else {
            return plan;
        };

        let Some(result) = smelted(furnace) else {
            return plan;
        };

        let (source, fuel) = (furnace.slots[0].clone(), furnace.slots[1].clone());
        let (left, cooked) = (furnace.burning - 1, furnace.cooked + 1);
        let ticks = fuel.as_ref().map_or(0, smelting::burn_time);
        if left <= 0 && ticks > 0 {
            plan.burns = fire!(self, "furnace_burn", Spot(dimension, pos), &fuel, ticks).map(|reply| reply.number());
        }

        let burning = left > 0 || plan.burns.unwrap_or(ticks) > 0;
        if burning && cooked >= COOK_TICKS {
            let reply = fire!(self, "smelt", Spot(dimension, pos), &source, &result);
            plan.made = Some(self.altered(reply, Some(result)).unwrap_or_default());
        }

        plan
    }

    fn may_brew(&mut self, dimension: Dimension, pos: BlockPos) -> bool {
        let done = match self.world(dimension).block_entity(pos) {
            Some(BlockEntity::Brewing(brewing)) => brewing.time_left == 1 && can_brew(brewing),
            _ => false,
        };

        !done || !refused!(self, "brew", Spot(dimension, pos))
    }

    fn tick_container(&mut self, dimension: Dimension, pos: BlockPos) {
        let plan = match self.wants("furnace_burn") || self.wants("smelt") {
            true => self.plan_smelting(dimension, pos),
            false => Plan::default(),
        };
        let brews = !self.wants("brew") || self.may_brew(dimension, pos);
        match self.world_mut(dimension).block_entity_mut(pos) {
            Some(BlockEntity::Furnace(furnace)) => {
                let before = rules().primal.players_keep_their_items.then(|| furnace.slots.clone());
                let switched = tick_furnace(furnace, plan);
                let lit = furnace.burning > 0;
                let restocked = before.is_some_and(|slots| slots != furnace.slots);
                if switched {
                    let block = [blocks::FURNACE, blocks::LIT_FURNACE][lit as usize];
                    let meta = self.world(dimension).block(pos).meta();
                    self.set_quietly(dimension, pos, BlockState::new(block, meta));
                }

                if restocked {
                    self.world_mut(dimension).resend(pos);
                }
            }
            Some(BlockEntity::Brewing(brewing)) => {
                brewing.time_left *= brews as i32;
                let done = tick_brewing(brewing);
                let bottles = (0..3).filter(|slot| brewing.slots[*slot].is_some()).map(|slot| 1u8 << slot).sum();
                if done {
                    self.sound(dimension, pos.center(), "random.pop", 0.5, 1.0);
                }

                if self.world(dimension).block(pos).meta() != bottles {
                    self.set_quietly(dimension, pos, BlockState::new(blocks::BREWING_STAND, bottles));
                }
            }
            Some(BlockEntity::Container(hopper)) => {
                hopper.cooldown -= 1;
                if hopper.cooldown <= 0 {
                    self.tick_hopper(dimension, pos);
                }
            }
            Some(BlockEntity::Other { .. }) => self.tick_device(dimension, pos),
            _ => {}
        }
    }

    fn tick_hopper(&mut self, dimension: Dimension, pos: BlockPos) {
        let state = self.world(dimension).block(pos);
        if state.id() != blocks::HOPPER || state.meta() & 8 != 0 {
            return;
        }

        let facing = Face::from_index(state.meta() as i32 & 7).unwrap_or(Face::Down);
        let pushed = self.push_out(dimension, pos, facing);
        let pulled = self.pull_in(dimension, pos, Sink::Block(pos));
        if !pushed && !pulled {
            return;
        }

        if let Some(BlockEntity::Container(hopper)) = self.world_mut(dimension).block_entity_mut(pos) {
            hopper.cooldown = HOPPER_PAUSE;
        }

        self.containers_changed(dimension, pos);
    }

    fn single_items(&self, dimension: Dimension, pos: BlockPos) -> Vec<(usize, ItemStack)> {
        let slots = self.world(dimension).block_entity(pos).and_then(BlockEntity::slots);
        let filled = slots.into_iter().flatten().enumerate();

        filled.filter_map(|(slot, stack)| Some((slot, stack.as_ref()?.with_count(1)))).collect()
    }

    fn push_out(&mut self, dimension: Dimension, pos: BlockPos, facing: Face) -> bool {
        let filled = self.single_items(dimension, pos);
        let front = pos.side(facing);
        let target = match self.world(dimension).block_entity(front) {
            Some(_) => Some(Sink::Block(front)),
            None => self.cart_at(dimension, front).map(Sink::Cart),
        };
        let Some(target) = target.filter(|target| self.has_room(dimension, *target)) else {
            return false;
        };

        for (slot, stack) in filled {
            if self.hand_over(dimension, (Sink::Block(pos), target), facing.opposite(), stack, true) {
                self.take_one(dimension, pos, slot);
                return true;
            }
        }

        false
    }

    fn has_room(&self, dimension: Dimension, sink: Sink) -> bool {
        let open = |slot: &Slot| slot.as_ref().is_none_or(|stack| stack.count < stack.max_stack());
        let world = self.world(dimension);
        match sink {
            Sink::Cart(cart) => self.entities[&cart].slots().is_some_and(|slots| slots.iter().any(open)),
            Sink::Block(pos) => self.chest_halves(dimension, pos).iter().any(|half| {
                let slots = world.block_entity(*half).and_then(BlockEntity::slots);
                slots.is_some_and(|slots| slots.iter().any(open))
            }),
        }
    }

    fn hand_over(
        &mut self,
        dimension: Dimension,
        (from, to): (Sink, Sink),
        into: Face,
        stack: ItemStack,
        pushing: bool,
    ) -> bool {
        let moved = match self.wants("hopper_move") {
            true => self.agree_on_move(dimension, from, to, &stack, pushing),
            false => Some(stack),
        };

        moved.is_some_and(|stack| self.store(dimension, to, into, stack))
    }

    fn agree_on_move(&mut self, dimension: Dimension, from: Sink, to: Sink, stack: &ItemStack, pushing: bool) -> Slot {
        let [source, target] = [from, to].map(|sink| self.sink_ref(dimension, sink));
        let reply = fire!(self, "hopper_move", source.0, source.1, stack, target.0, target.1, pushing);

        self.altered(reply, Some(stack.clone())).ok().flatten()
    }

    fn take_one(&mut self, dimension: Dimension, pos: BlockPos, slot: usize) {
        let entity = self.world_mut(dimension).block_entity_mut(pos);
        if let Some(slots) = entity.and_then(BlockEntity::slots_mut) {
            take_from(&mut slots[slot], 1);
        }
    }

    fn insert(&mut self, dimension: Dimension, pos: BlockPos, from: Face, mut stack: ItemStack) -> bool {
        if self.world(dimension).block_entity(pos).is_none()
            && let Some(cart) = self.cart_at(dimension, pos)
        {
            return self.store(dimension, Sink::Cart(cart), from, stack);
        }

        for half in self.chest_halves(dimension, pos) {
            let Some(entity) = self.world_mut(dimension).block_entity_mut(half) else {
                return false;
            };

            let targets = insert_slots(entity, from, &stack);
            let Some(slots) = entity.slots_mut() else {
                return false;
            };

            for target in targets {
                merge_into(&mut slots[target], &mut stack, 64);
            }

            if stack.count == 0 {
                self.containers_changed(dimension, half);
                return true;
            }
        }

        false
    }

    fn store(&mut self, dimension: Dimension, sink: Sink, into: Face, mut stack: ItemStack) -> bool {
        let cart = match sink {
            Sink::Block(pos) => return self.insert(dimension, pos, into, stack),
            Sink::Cart(cart) => cart,
        };
        for slot in self.entities.get_mut(&cart).and_then(Entity::slots_mut).into_iter().flatten() {
            merge_into(slot, &mut stack, 64);
        }

        stack.count == 0
    }

    pub fn cart_at(&self, dimension: Dimension, pos: BlockPos) -> Option<i32> {
        let area = Aabb::block(pos);
        let holds = |entity: &&Entity| {
            let cart = matches!(&entity.kind, EntityKind::Cart(cart) if !cart.slots.is_empty());
            cart && entity.body.dimension == dimension && !entity.body.removed && entity.body.aabb().intersects(&area)
        };

        self.entities.values().find(holds).map(|entity| entity.body.id)
    }

    fn pull_from_cart(&mut self, dimension: Dimension, cart: i32, sink: Sink) -> bool {
        let slots = self.entities[&cart].slots().cloned().unwrap_or_default();
        let filled = slots.into_iter().enumerate().filter_map(|(slot, stack)| Some((slot, stack?.with_count(1))));
        let path = (Sink::Cart(cart), sink);
        let filled: Vec<(usize, ItemStack)> = filled.collect();
        let moved = filled
            .into_iter()
            .find(|(_, stack)| self.hand_over(dimension, path, Face::Up, stack.clone(), false));
        let Some((slot, _)) = moved else {
            return false;
        };

        let slots = self.entities.get_mut(&cart).and_then(Entity::slots_mut).unwrap();
        take_from(&mut slots[slot], 1);

        true
    }

    pub fn pull_in(&mut self, dimension: Dimension, pos: BlockPos, sink: Sink) -> bool {
        let above = pos.up();
        let has_container = self.world(dimension).block_entity(above).is_some_and(|entity| entity.slots().is_some());
        if !has_container {
            return match self.cart_at(dimension, above).filter(|cart| sink != Sink::Cart(*cart)) {
                Some(cart) => self.pull_from_cart(dimension, cart, sink),
                None => self.swallow_items(dimension, pos, sink),
            };
        }

        for half in self.chest_halves(dimension, above) {
            let entity = self.world(dimension).block_entity(half);
            let Some((entity, slots)) = entity.and_then(|entity| Some((entity, entity.slots()?))) else {
                continue;
            };

            let filled: Vec<(usize, ItemStack)> = extract_slots(entity)
                .into_iter()
                .filter_map(|slot| Some((slot, slots[slot].as_ref()?.with_count(1))))
                .collect();
            let path = (Sink::Block(half), sink);
            let mut filled = filled.into_iter();
            let moved = filled.find(|(_, stack)| self.hand_over(dimension, path, Face::Up, stack.clone(), false));
            if let Some((slot, _)) = moved {
                self.take_one(dimension, half, slot);
                self.containers_changed(dimension, half);
                return true;
            }
        }

        false
    }

    fn swallow_items(&mut self, dimension: Dimension, pos: BlockPos, sink: Sink) -> bool {
        let area = Aabb::in_block(pos, &[0.0, 0.0, 0.0, 1.0, 2.0, 1.0]);
        let found = self.entities.values().find_map(|entity| match &entity.kind {
            EntityKind::Item { stack, .. }
                if entity.body.dimension == dimension
                    && !entity.body.removed
                    && entity.body.aabb().intersects(&area) =>
            {
                Some((entity.body.id, stack.clone()))
            }
            _ => None,
        });
        let Some((id, mut stack)) = found else {
            return false;
        };

        let (kind, target) = self.sink_ref(dimension, sink);
        if refused!(self, "hopper_pickup", kind, target, id) {
            return false;
        }

        let before = stack.count;
        while stack.count > 0 && self.store(dimension, sink, Face::Up, stack.with_count(1)) {
            stack.count -= 1;
        }

        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.removed = stack.count == 0;
        let moved = stack.count < before;
        if let EntityKind::Item { stack: left, .. } = &mut entity.kind {
            left.count = stack.count.max(1);
        }

        moved
    }

    pub fn dispense(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let filled = self.single_items(dimension, pos);
        if filled.is_empty() {
            return self.world_event(dimension, pos, 1001, 0, None);
        }

        let (slot, stack) = filled[self.random.below(filled.len() as i32) as usize].clone();
        let facing = Face::from_index(state.meta() as i32 & 7).unwrap_or(Face::Up);
        let front = pos.side(facing);
        let drops = state.id() == blocks::DROPPER;
        let target = match self.world(dimension).block_entity(front) {
            Some(_) => Some(Sink::Block(front)),
            None => self.cart_at(dimension, front).map(Sink::Cart),
        };
        if let Some(target) = target.filter(|_| drops) {
            if self.hand_over(dimension, (Sink::Block(pos), target), facing.opposite(), stack, true) {
                self.take_one(dimension, pos, slot);
            }

            return;
        }

        let motion = self.dispenser_motion(facing, !drops && thrown_kind(&stack).is_some());
        let Some((Some(stack), motion)) = self.aim_dispenser(dimension, pos, &stack, motion) else {
            return;
        };

        self.take_one(dimension, pos, slot);
        if drops {
            return self.spit(dimension, pos, facing, stack, motion);
        }

        let left = self.use_from_dispenser(dimension, pos, facing, stack, motion);
        self.world_event(dimension, pos, 1000, 0, None);
        if let Some(left) = left {
            self.return_to(dimension, pos, slot, left);
        }
    }

    fn dispenser_motion(&mut self, facing: Face, thrown: bool) -> Vec3 {
        let (x, y, z) = facing.offset();
        let (x, y, z) = (x as f64, y as f64, z as f64);
        if thrown {
            let mut wobble = || self.random.gaussian() * 0.0075 * 6.0;
            return Vec3::new(x + wobble(), y + 0.1 + wobble(), z + wobble()) * 1.1;
        }

        let speed = self.random.double() * 0.1 + 0.2;
        let mut wobble = || self.random.gaussian() * 0.045;

        Vec3::new(x * speed + wobble(), 0.2 + wobble(), z * speed + wobble())
    }

    fn return_to(&mut self, dimension: Dimension, pos: BlockPos, slot: usize, left: ItemStack) {
        let mut left = left;
        let entity = self.world_mut(dimension).block_entity_mut(pos);
        if let Some(slots) = entity.and_then(BlockEntity::slots_mut) {
            let order = std::iter::once(slot).chain(0..slots.len());
            for target in order {
                merge_into(&mut slots[target], &mut left, 64);
            }
        }

        if left.count > 0 {
            self.scatter_item(dimension, pos.up(), left);
        }
    }

    fn mouth(pos: BlockPos, facing: Face, distance: f64) -> Vec3 {
        let (x, y, z) = facing.offset();

        pos.center() + Vec3::new(x as f64, y as f64, z as f64) * distance
    }

    fn spit(&mut self, dimension: Dimension, pos: BlockPos, facing: Face, stack: ItemStack, motion: Vec3) {
        let (x, y, z) = facing.offset();
        let spot = Game::mouth(pos, facing, 0.7).raised([-0.15, -0.125][(y != 0) as usize]);
        self.drop_item(dimension, spot, motion, stack);
        self.world_event(dimension, pos, 2000, (x + 1) + (z + 1) * 3, None);
    }

    fn use_from_dispenser(
        &mut self,
        dimension: Dimension,
        pos: BlockPos,
        facing: Face,
        stack: ItemStack,
        motion: Vec3,
    ) -> Slot {
        let front = pos.side(facing);
        if let Some(projectile) = thrown_kind(&stack) {
            self.shoot(dimension, Game::mouth(pos, facing, 0.7), motion, projectile, None);
            return None;
        }

        if rules().olden.dispensers_only_throw && stack.id != items::SPAWN_EGG {
            self.spit(dimension, pos, facing, stack, motion);
            return None;
        }

        if self.place_from_dispenser(dimension, front, facing, &stack) {
            return None;
        }

        let state = self.world(dimension).block(front);
        let filling = BUCKET_CONTENTS.iter().find(|(bucket, _)| *bucket == stack.id);
        let simple = rules().handling.simple_dispensers;
        match stack.id {
            _ if filling.is_some() && !state.blocks_movement() => {
                self.pour_bucket(dimension, front, filling.unwrap().1);
                return Some(ItemStack::new(items::BUCKET, 1, 0));
            }
            items::BUCKET if state.is_liquid() && state.meta() == 0 => {
                self.change_block(dimension, front, BlockState::AIR);
                let full = [items::LAVA_BUCKET, items::WATER_BUCKET][state.is_water() as usize];
                return Some(ItemStack::new(full, 1, 0));
            }
            items::FLINT_AND_STEEL if state.is_air() && !simple => {
                if !self.may_ignite(dimension, front, "FLINT_AND_STEEL", None, Some(pos)) {
                    return Some(stack);
                }

                self.change_block(dimension, front, BlockState::new(blocks::FIRE, 0));
                let mut slot = Some(stack);
                super::inventory::damage_item(&mut slot, 1, &mut self.random);
                return slot;
            }
            items::DYE if stack.damage == 15 && !simple && self.fertilize(dimension, front, None) => {
                self.world_event(dimension, front, 2005, 0, None);
                return None;
            }
            items::SPAWN_EGG => {
                if let Some(kind) = mob::by_id(stack.damage as i64) {
                    let name = stack.display_name().map(str::to_string);
                    self.hatch(dimension, front.middle(), kind, name, "DISPENSE_EGG");
                }

                return None;
            }
            id if id == blocks::TNT as i16 && !simple => {
                self.prime_tnt(dimension, front, 80, None);
                return None;
            }
            _ => {}
        }

        self.spit(dimension, pos, facing, stack, motion);

        None
    }
}

impl Game {
    fn place_from_dispenser(&mut self, dimension: Dimension, front: BlockPos, facing: Face, stack: &ItemStack) -> bool {
        let world = self.world(dimension);
        let state = world.block(front);
        let spot = front.middle();
        let simple = rules().handling.simple_dispensers;
        if items::armor(stack.id).is_some() {
            return !simple && self.dress_from_dispenser(dimension, front, stack);
        }

        match stack.id {
            items::BOAT => {
                let wet = state.is_water() || state.is_air() && world.block(front.down()).is_water();
                let boat = EntityKind::Boat {
                    wobble: Default::default(),
                    power: 0.07,
                };
                if wet {
                    self.spawn(dimension, spot.raised(state.is_water() as i32 as f64), Vec3::ZERO, boat);
                }

                wet
            }
            items::FIREWORKS => {
                let mouth = Game::mouth(front.side(facing.opposite()), facing, 0.7);
                self.launch_rocket(dimension, mouth, stack.with_count(1));
                true
            }
            items::ARMOR_STAND if state.is_replaceable() => {
                self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Stand(Box::default()));
                true
            }
            id if id == blocks::PUMPKIN as i16 && state.is_air() && !simple => {
                self.change_block(dimension, front, BlockState::new(blocks::PUMPKIN, facing.horizontal_index()));
                self.build_golem(dimension, front);
                true
            }
            _ => self.place_cart(dimension, front, stack) || self.place_cart(dimension, front.down(), stack),
        }
    }

    fn dress_from_dispenser(&mut self, dimension: Dimension, front: BlockPos, stack: &ItemStack) -> bool {
        let area = Aabb::block(front);
        let wearer = self.living_in(dimension, |body| body.aabb().intersects(&area)).into_iter().next();
        let slot = items::armor(stack.id).unwrap().slot;
        let Some(wearer) = wearer else {
            return false;
        };

        let worn = match self.players.get_mut(&wearer) {
            Some(player) => &mut player.inventory.slots[super::inventory::ARMOR + slot],
            None => &mut self.mob_of(wearer).gear[4 - slot],
        };
        if worn.is_some() {
            return false;
        }

        *worn = Some(stack.with_count(1));

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(potion: i16, ingredient: i16) -> Option<i16> {
        brew(potion, &ItemStack::new(ingredient, 1, 0))
    }

    #[test]
    fn potions_follow_the_known_chain() {
        assert_eq!(with(0, items::NETHER_WART), Some(16));
        assert_eq!(with(16, items::SUGAR), Some(8194));
        assert_eq!(with(8194, items::GLOWSTONE_DUST), Some(8226));
        assert_eq!(with(8194, items::REDSTONE), Some(8258));
        assert_eq!(with(8226, items::GUNPOWDER), Some(16418));
        assert_eq!(with(8197, items::FERMENTED_SPIDER_EYE), Some(8204));
        assert_eq!(with(8194, items::NETHER_WART), None);
    }
}
