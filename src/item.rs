use std::sync::Arc;

use crate::data::items;
use crate::nbt::{Compound, Tag};

#[derive(Clone, Debug, PartialEq)]
pub struct ItemStack {
    pub id: i16,
    pub count: u8,
    pub damage: i16,
    pub tag: Option<Arc<Compound>>,
}

pub type Slot = Option<ItemStack>;

impl ItemStack {
    pub fn new(id: i16, count: u8, damage: i16) -> Self {
        ItemStack {
            id,
            count,
            damage,
            tag: None,
        }
    }

    pub fn stacks_with(&self, other: &ItemStack) -> bool {
        self.id == other.id && self.damage == other.damage && self.tag == other.tag
    }

    pub fn max_stack(&self) -> u8 {
        if self.is_damaged() {
            return 1;
        }

        items::stack_size(self.id)
    }

    pub fn is_damaged(&self) -> bool {
        self.damage > 0 && items::durability(self.id) > 0
    }

    pub fn with_count(&self, count: u8) -> ItemStack {
        ItemStack { count, ..self.clone() }
    }

    pub fn enchantments(&self) -> Vec<(i16, i16)> {
        let Some(tag) = &self.tag else {
            return Vec::new();
        };

        read_enchantments(tag.list("ench"))
    }

    pub fn stored_enchantments(&self) -> Vec<(i16, i16)> {
        let Some(tag) = &self.tag else {
            return Vec::new();
        };

        read_enchantments(tag.list("StoredEnchantments"))
    }

    pub fn enchantment(&self, id: i16) -> i16 {
        let found = self.enchantments().into_iter().find(|entry| entry.0 == id);

        found.map_or(0, |entry| entry.1)
    }

    pub fn set_enchantment(&mut self, id: i16, level: i16) {
        let list_name = match self.id {
            items::ENCHANTED_BOOK => "StoredEnchantments",
            _ => "ench",
        };
        let mut tag = self.tag.as_deref().cloned().unwrap_or_default();
        let mut enchantments = read_enchantments(tag.list(list_name));
        enchantments.retain(|entry| entry.0 != id);
        enchantments.push((id, level));

        let list = enchantments
            .into_iter()
            .map(|(id, level)| Tag::Compound(Compound::new().with("id", id).with("lvl", level)));
        tag.set(list_name, list.collect::<Vec<_>>());
        self.tag = Some(Arc::new(tag));
    }

    pub fn display_name(&self) -> Option<&str> {
        self.tag.as_ref()?.compound("display")?.string("Name")
    }

    pub fn set_display_name(&mut self, name: Option<&str>) {
        let mut tag = self.tag.as_deref().cloned().unwrap_or_default();
        let mut display = tag.compound("display").cloned().unwrap_or_default();
        match name {
            Some(name) => display.set("Name", name),
            None => display.remove("Name"),
        }

        tag.set("display", display.clone());
        if display.is_empty() {
            tag.remove("display");
        }

        self.tag = (!tag.is_empty()).then(|| Arc::new(tag));
    }

    pub fn to_nbt(&self) -> Compound {
        let mut ret = Compound::new()
            .with("id", items::to_saved(self.id))
            .with("Count", self.count as i8)
            .with("Damage", self.damage);
        if let Some(tag) = &self.tag {
            ret.set("tag", tag.as_ref().clone());
        }

        ret
    }

    pub fn from_nbt(compound: &Compound) -> Slot {
        let id = items::from_saved(compound.get("id")?)?;
        let count = compound.int_or("Count", 1);
        if id <= 0 || count <= 0 || !items::exists(id) {
            return None;
        }

        Some(ItemStack {
            id,
            count: count as u8,
            damage: compound.int_or("Damage", 0) as i16,
            tag: compound.compound("tag").cloned().map(Arc::new),
        })
    }
}

fn read_enchantments(list: &[Tag]) -> Vec<(i16, i16)> {
    let entries = list.iter().filter_map(Tag::as_compound);

    entries.map(|entry| (entry.int_or("id", 0) as i16, entry.int_or("lvl", 0) as i16)).collect()
}

pub fn slots_to_nbt<'a>(slots: impl Iterator<Item = (i8, &'a Slot)>) -> Tag {
    let filled = slots.filter_map(|(index, slot)| {
        let stack = slot.as_ref()?;
        Some(Tag::Compound(stack.to_nbt().with("Slot", index)))
    });

    Tag::List(filled.collect())
}

pub fn slots_from_nbt(list: &[Tag]) -> Vec<(i8, ItemStack)> {
    let entries = list.iter().filter_map(Tag::as_compound);

    entries.filter_map(|entry| Some((entry.int("Slot")? as i8, ItemStack::from_nbt(entry)?))).collect()
}

pub fn singles(stack: ItemStack) -> impl Iterator<Item = ItemStack> {
    let count = stack.count as usize;

    std::iter::repeat_n(stack.with_count(1), count)
}

pub fn take_from(slot: &mut Slot, count: u8) -> Slot {
    let stack = slot.as_mut()?;
    let taken = stack.count.min(count);
    if taken == 0 {
        return None;
    }

    let ret = stack.with_count(taken);
    stack.count -= taken;
    if stack.count == 0 {
        *slot = None;
    }

    Some(ret)
}
