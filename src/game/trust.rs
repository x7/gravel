use super::Game;
use super::block_entity::BlockEntity;
use super::inventory::{ARMOR, HOTBAR, STORAGE};
use super::player::Player;
use crate::data::items;
use crate::item::{ItemStack, Slot, take_from};
use crate::nbt::Compound;
use crate::version::{rules, wire};
use crate::world::position::{BlockPos, Vec3};

const REACH_SQUARED: f64 = 64.0;

fn is_real(stack: &ItemStack) -> bool {
    items::exists(stack.id) && stack.damage >= 0 && (1..=64).contains(&stack.count)
}

fn cleaned(items: Vec<Slot>) -> Vec<Slot> {
    items.into_iter().map(|slot| slot.filter(is_real)).collect()
}

impl Player {
    pub fn gain(&mut self, stack: ItemStack) -> Slot {
        let left = self.inventory.add(stack.clone());
        let count = stack.count - left.as_ref().map_or(0, |left| left.count);
        if count > 0 {
            self.send(wire().hand_over(&stack.with_count(count)));
        }

        left
    }

    pub fn show_pockets(&mut self) {
        if rules().primal.players_keep_their_items {
            self.shown.clear();
        }
    }
}

impl Game {
    pub fn believe_pockets(&mut self, id: i32, part: i32, items: Vec<Slot>) {
        let player = self.players.get_mut(&id).unwrap();
        let slots = match part {
            -1 => &mut player.inventory.slots[..STORAGE],
            -2 => &mut player.crafting[..],
            -3 => &mut player.inventory.slots[ARMOR..],
            _ => return,
        };
        let told = cleaned(items);
        let Some(told) = told.get(..slots.len()) else {
            return;
        };

        slots.clone_from_slice(told);
        if part == -3 {
            slots.reverse();
        }
    }

    pub fn hold_item(&mut self, id: i32, item: i16) {
        let item = item.max(0);
        let inventory = &self.players[&id].inventory;
        if inventory.held_id() == item {
            return;
        }

        let holds = |slot: &Slot| slot.as_ref().map_or(0, |stack| stack.id) == item;
        if let Some(slot) = inventory.slots[..HOTBAR].iter().position(holds) {
            return self.hold_slot(id, slot as i16);
        }

        let inventory = &mut self.players.get_mut(&id).unwrap().inventory;
        *inventory.held_mut() = Some(ItemStack::new(item, 1, 0)).filter(is_real);
    }

    pub fn throw_stack(&mut self, id: i32, stack: ItemStack, spot: Vec3, motion: Vec3) {
        let player = self.players.get_mut(&id).unwrap();
        if !is_real(&stack) || player.body.pos.distance_squared(spot) > REACH_SQUARED {
            return;
        }

        if let Some(slot) = player.inventory.find(stack.id) {
            take_from(&mut player.inventory.slots[slot], stack.count);
        }

        let item = self.let_go(id, spot, motion, stack);
        self.ask_about_drop(id, item);
    }

    pub fn believe_block(&mut self, id: i32, pos: BlockPos, data: &Compound) {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let near = player.body.pos.distance_squared(pos.center()) <= REACH_SQUARED;
        let Some((_, told)) = BlockEntity::from_nbt(data).filter(|_| near) else {
            return;
        };

        if let BlockEntity::Sign(lines) = told {
            return self.write_sign(id, pos, lines);
        }

        let world = self.world_mut(dimension);
        let same_kind = world.block_entity(pos).is_some_and(|known| known.slots_kind() == told.slots_kind());
        let Some(slots) = told.slots().filter(|_| same_kind).cloned() else {
            return;
        };

        world.resend(pos);
        if let Some(known) = world.block_entity_mut(pos).and_then(BlockEntity::slots_mut) {
            *known = cleaned(slots);
        }
    }
}
