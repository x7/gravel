use crate::data::items;
use crate::item::{ItemStack, Slot, slots_from_nbt};
use crate::nbt::Tag;
use crate::version::rules;

pub const HOTBAR: usize = 9;
pub const STORAGE: usize = 36;
pub const ARMOR: usize = 36;
pub const TOTAL: usize = 40;

#[derive(Clone)]
pub struct Inventory {
    pub slots: [Slot; TOTAL],
    pub held: usize,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory {
            slots: [const { None }; TOTAL],
            held: 0,
        }
    }
}

pub fn merge_into(slot: &mut Slot, stack: &mut ItemStack, limit: u8) {
    let limit = limit.min(stack.max_stack());
    let Some(existing) = slot else {
        let count = stack.count.min(limit);
        *slot = (count > 0).then(|| stack.with_count(count));
        stack.count -= count;
        return;
    };

    if !existing.stacks_with(stack) || existing.count >= limit {
        return;
    }

    let count = stack.count.min(limit - existing.count);
    existing.count += count;
    stack.count -= count;
}

impl Inventory {
    pub fn held_item(&self) -> &Slot {
        &self.slots[self.held]
    }

    pub fn held_mut(&mut self) -> &mut Slot {
        &mut self.slots[self.held]
    }

    pub fn held_id(&self) -> i16 {
        self.held_item().as_ref().map_or(0, |stack| stack.id)
    }

    pub fn armor(&self) -> &[Slot] {
        &self.slots[ARMOR..]
    }

    pub fn add(&mut self, mut stack: ItemStack) -> Slot {
        let order = std::iter::once(self.held).chain(0..STORAGE);
        for index in order {
            let slot = &mut self.slots[index];
            if slot.is_some() {
                merge_into(slot, &mut stack, 64);
            }

            if stack.count == 0 {
                return None;
            }
        }

        for slot in self.slots[..STORAGE].iter_mut().filter(|slot| slot.is_none()) {
            merge_into(slot, &mut stack, 64);
            if stack.count == 0 {
                return None;
            }
        }

        Some(stack)
    }

    pub fn fits(&self, stack: &ItemStack) -> bool {
        self.clone().add(stack.clone()).is_none()
    }

    pub fn find(&self, id: i16) -> Option<usize> {
        let matches = |slot: &Slot| slot.as_ref().is_some_and(|stack| stack.id == id);

        self.slots[..STORAGE].iter().position(matches)
    }

    pub fn take_held(&mut self, count: u8) -> Slot {
        crate::item::take_from(self.held_mut(), count)
    }

    pub fn armor_points(&self) -> i32 {
        let worn = self.armor().iter().flatten().filter_map(|stack| items::armor(stack.id));

        (rules().fight.armor.shelter)(worn.map(|armor| armor.points).sum(), self.armor())
    }

    pub fn clear(&mut self) -> Vec<ItemStack> {
        self.slots.iter_mut().filter_map(Option::take).collect()
    }

    pub fn to_nbt(&self) -> Tag {
        let index = |slot: usize| match slot {
            ARMOR.. => (103 - (slot - ARMOR)) as i8,
            _ => slot as i8,
        };

        crate::item::slots_to_nbt(self.slots.iter().enumerate().map(|(slot, stack)| (index(slot), stack)))
    }

    pub fn read_nbt(&mut self, list: &[Tag]) {
        for (index, stack) in slots_from_nbt(list) {
            let slot = match index {
                0..=35 => index as usize,
                100..=103 => ARMOR + (103 - index) as usize,
                _ => continue,
            };
            self.slots[slot] = Some(stack);
        }
    }
}

pub fn wear_of(stack: &ItemStack, amount: i16, random: &mut crate::random::Random) -> i16 {
    const UNBREAKING: i16 = 34;

    let unbreakable = stack.tag.as_ref().is_some_and(|tag| tag.int_or("Unbreakable", 0) != 0);
    if items::durability(stack.id) == 0 || unbreakable {
        return 0;
    }

    let level = stack.enchantment(UNBREAKING) as i32;
    let armor = items::armor(stack.id).is_some();
    let spared = |random: &mut crate::random::Random| {
        level > 0 && (!armor || random.float() >= 0.6) && random.below(level + 1) > 0
    };

    (0..amount).filter(|_| !spared(random)).count() as i16
}

pub fn damage_item(slot: &mut Slot, amount: i16, random: &mut crate::random::Random) {
    let Some(stack) = slot else {
        return;
    };

    stack.damage += wear_of(stack, amount, random);
    if items::durability(stack.id) > 0 && stack.damage > items::durability(stack.id) {
        *slot = None;
    }
}
