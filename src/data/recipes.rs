use std::sync::{LazyLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

use serde_json::Value;

use super::{blocks, items, smelting, special, table};
use crate::item::{ItemStack, Slot};
use crate::version::{self, Copies, OwnRecipe};

pub const ANY: i16 = -1;

pub const SMELTED: i32 = -1;
pub const LOOSE: i32 = 0;

#[derive(Clone, Copy)]
pub struct Ingredient {
    pub id: i16,
    pub damage: i16,
}

pub struct Recipe {
    pub width: i32,
    pub parts: Vec<Option<Ingredient>>,
    pub result: ItemStack,
}

static RECIPES: LazyLock<RwLock<Vec<Recipe>>> = LazyLock::new(|| RwLock::new(load()));

impl Ingredient {
    fn matches(self, stack: &ItemStack) -> bool {
        self.id == stack.id && (self.damage == ANY || self.damage == stack.damage)
    }
}

fn read_ingredient(value: &Value) -> Option<Ingredient> {
    if let Some(id) = value.as_i64() {
        return (id >= 0).then_some(Ingredient {
            id: id as i16,
            damage: ANY,
        });
    }

    let id = value["id"].as_i64().filter(|id| *id >= 0)?;

    Some(Ingredient {
        id: id as i16,
        damage: value["metadata"].as_i64().unwrap_or(ANY as i64) as i16,
    })
}

fn read_result(value: &Value) -> ItemStack {
    let number = |name: &str, fallback| value[name].as_i64().unwrap_or(fallback);

    ItemStack::new(number("id", 0) as i16, number("count", 1) as u8, number("metadata", 0) as i16)
}

fn loosen(ingredient: Ingredient, result: &ItemStack) -> Ingredient {
    const OAK_ONLY: [i16; 5] = [53, 85, 107, 126, items::WOODEN_DOOR];

    let any_wood = ingredient.id == blocks::PLANKS as i16 && ingredient.damage == 0;
    let damage = match any_wood && !OAK_ONLY.contains(&result.id) {
        true => ANY,
        false => ingredient.damage,
    };

    Ingredient { damage, ..ingredient }
}

fn is_special(entry: &Value, result: &ItemStack) -> bool {
    const TAGGED: [i16; 5] = [
        items::FIREWORKS,
        items::FIREWORK_CHARGE,
        items::FILLED_MAP,
        items::WRITTEN_BOOK,
        items::BANNER,
    ];

    let first = entry["ingredients"][0].as_i64();
    let repairs = items::durability(result.id) > 0 && first == Some(result.id as i64);

    TAGGED.contains(&result.id) || repairs
}

fn read_recipe(entry: &Value) -> Option<Recipe> {
    let mut result = read_result(&entry["result"]);
    if is_special(entry, &result) {
        return None;
    }

    if let Some(list) = entry["ingredients"].as_array() {
        let ingredients: Vec<Ingredient> = list.iter().filter_map(read_ingredient).collect();
        let dye = ingredients.iter().find(|ingredient| ingredient.id == items::DYE);
        if let Some(dye) = dye.filter(|_| result.id == blocks::WOOL as i16) {
            result.damage = 15 - dye.damage;
        }

        return Some(Recipe {
            width: LOOSE,
            parts: ingredients.into_iter().map(Some).collect(),
            result,
        });
    }

    let rows: Vec<&Vec<Value>> = entry["inShape"].as_array()?.iter().filter_map(Value::as_array).collect();
    let width = rows.iter().map(|row| row.len()).max()?;
    let cell = |idx: usize| rows[idx / width].get(idx % width).and_then(read_ingredient);
    let parts = (0..width * rows.len()).map(|idx| cell(idx).map(|part| loosen(part, &result)));

    Some(Recipe {
        width: width as i32,
        parts: parts.collect(),
        result,
    })
}

fn is_known(recipe: &Recipe) -> bool {
    let result = &recipe.result;

    !version::current().data.unknown_recipes.contains(&(result.id, result.damage))
}

fn is_possible(recipe: &Recipe) -> bool {
    let mut ids = recipe.parts.iter().flatten().map(|part| part.id).chain([recipe.result.id]);

    recipe.result.count > 0 && ids.all(items::exists)
}

fn read_own(own: &OwnRecipe) -> Recipe {
    let part = |id: &i16| (*id > 0).then_some(Ingredient { id: *id, damage: ANY });

    let (id, count, damage) = own.result;

    Recipe {
        width: own.width,
        parts: own.parts.iter().map(part).collect(),
        result: ItemStack::new(id, count, damage),
    }
}

fn load() -> Vec<Recipe> {
    let own = version::current().data.own_recipes.iter().map(read_own);
    let list = table(|data| data.recipes);
    let entries = list.as_object().unwrap().values().flat_map(|group| group.as_array().unwrap());

    let usual = entries.filter_map(read_recipe).chain(smelting::recipes()).filter(is_known);

    usual.chain(own).filter(is_possible).collect()
}

pub fn all() -> RwLockReadGuard<'static, Vec<Recipe>> {
    RECIPES.read().unwrap()
}

pub fn change() -> RwLockWriteGuard<'static, Vec<Recipe>> {
    RECIPES.write().unwrap()
}

pub fn reset() {
    *change() = load();
}

pub fn smelt(input: &ItemStack) -> Slot {
    let recipes = all();
    let mut ovens = recipes.iter().filter(|recipe| recipe.width == SMELTED);
    let found = ovens.find(|recipe| recipe.parts.iter().flatten().any(|part| part.matches(input)));

    found.map(|recipe| recipe.result.clone())
}

struct Grid<'a> {
    slots: &'a [Slot],
    size: usize,
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl<'a> Grid<'a> {
    fn new(slots: &'a [Slot], size: usize) -> Option<Self> {
        let filled: Vec<usize> = (0..slots.len()).filter(|idx| slots[*idx].is_some()).collect();
        let left = filled.iter().map(|idx| idx % size).min()?;
        let right = filled.iter().map(|idx| idx % size).max()?;
        let (top, bottom) = (filled[0] / size, filled[filled.len() - 1] / size);

        Some(Grid {
            slots,
            size,
            left,
            top,
            width: right - left + 1,
            height: bottom - top + 1,
        })
    }

    fn at(&self, x: usize, y: usize) -> &Slot {
        &self.slots[(self.top + y) * self.size + self.left + x]
    }

    fn fits(&self, recipe: &Recipe, mirrored: bool) -> bool {
        if recipe.width != self.width as i32 || recipe.parts.len() != self.width * self.height {
            return false;
        }

        (0..self.width * self.height).all(|idx| {
            let (x, y) = (idx % self.width, idx / self.width);
            let column = match mirrored {
                true => self.width - 1 - x,
                false => x,
            };
            match (recipe.parts[y * self.width + column], self.at(x, y)) {
                (None, None) => true,
                (Some(ingredient), Some(stack)) => ingredient.matches(stack),
                _ => false,
            }
        })
    }
}

fn matches_loose(recipe: &Recipe, stacks: &[&ItemStack]) -> bool {
    if recipe.width != LOOSE || recipe.parts.len() != stacks.len() {
        return false;
    }

    let mut left: Vec<Ingredient> = recipe.parts.iter().flatten().copied().collect();
    for stack in stacks {
        let Some(idx) = left.iter().position(|ingredient| ingredient.matches(stack)) else {
            return false;
        };
        left.swap_remove(idx);
    }

    true
}

fn repair(stacks: &[&ItemStack]) -> Slot {
    let [first, second] = stacks else {
        return None;
    };

    let max = items::durability(first.id);
    if first.id != second.id || max == 0 || first.count != 1 || second.count != 1 {
        return None;
    }

    let bonus = version::rules().handling.repair_bonus? as i16;
    let left = (max - first.damage) + (max - second.damage) + max * bonus / 100;

    Some(ItemStack::new(first.id, 1, (max - left).max(0)))
}

pub fn craft(slots: &[Slot], size: usize) -> Slot {
    let grid = Grid::new(slots, size)?;
    let stacks: Vec<&ItemStack> = slots.iter().flatten().collect();
    let fits = |recipe: &&Recipe| grid.fits(recipe, false) || grid.fits(recipe, true) || matches_loose(recipe, &stacks);
    if let Some(recipe) = all().iter().find(fits) {
        return Some(recipe.result.clone());
    }

    repair(&stacks).or_else(|| special::craft(slots))
}

pub fn leftover(stack: &ItemStack, made: &ItemStack) -> Slot {
    let copied = stack.id == made.id
        && match stack.id {
            items::WRITTEN_BOOK => version::rules().handling.book_copies == Copies::Numbered,
            items::BANNER => !special::banner_patterns(stack).is_empty(),
            _ => false,
        };
    match stack.id {
        _ if copied => Some(stack.clone()),
        items::WATER_BUCKET | items::LAVA_BUCKET | items::MILK_BUCKET => Some(ItemStack::new(items::BUCKET, 1, 0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(ids: &[(i16, i16)]) -> Vec<Slot> {
        let stack = |entry: &(i16, i16)| (entry.0 > 0).then(|| ItemStack::new(entry.0, 1, entry.1));

        ids.iter().map(stack).collect()
    }

    fn crafted(ids: &[(i16, i16)], size: usize) -> (i16, u8) {
        craft(&grid(ids), size).map_or((0, 0), |stack| (stack.id, stack.count))
    }

    const NONE: (i16, i16) = (0, 0);

    #[test]
    fn everyday_recipes_work() {
        let (plank, stick, cobble) = ((5, 0), (280, 0), (4, 0));

        assert_eq!(crafted(&[NONE, NONE, (17, 0), NONE], 2), (5, 4));
        assert_eq!(crafted(&[plank, NONE, plank, NONE], 2), (280, 4));
        assert_eq!(crafted(&[plank; 4], 2), (58, 1));
        assert_eq!(crafted(&[cobble, cobble, cobble, NONE, stick, NONE, NONE, stick, NONE], 3), (274, 1));
        let repaired = [(276, 1), (0, 0)][version::before("1.0") as usize];
        assert_eq!(crafted(&[NONE, (276, 5), NONE, (276, 7)], 2), repaired);
    }

    #[test]
    fn tools_take_any_wood_but_doors_do_not() {
        let (birch, stick) = ((5, 2), (280, 0));
        let sword = [birch, NONE, NONE, birch, NONE, NONE, stick, NONE, NONE];
        let door = [birch, birch, NONE, birch, birch, NONE, birch, birch, NONE];

        assert_eq!(crafted(&sword, 3), (268, 1));
        assert_eq!(crafted(&door, 3), [(324, 1), (428, 3)][items::exists(428) as usize]);
    }

    #[test]
    fn dyed_wool_keeps_its_color() {
        let red = craft(&grid(&[(35, 0), (351, 1), NONE, NONE]), 2).map(|stack| (stack.id, stack.damage));

        assert_eq!(red, items::exists(351).then_some((35, 14)));
    }

    #[test]
    fn axes_can_be_mirrored() {
        let (plank, stick) = ((5, 0), (280, 0));
        let left = [plank, plank, NONE, plank, stick, NONE, NONE, stick, NONE];
        let right = [NONE, plank, plank, NONE, stick, plank, NONE, stick, NONE];

        assert_eq!(crafted(&left, 3), (271, 1));
        assert_eq!(crafted(&right, 3), (271, 1));
    }

    #[test]
    fn nothing_is_crafted_before_its_time() {
        let bricks = [(45, 0); 3];
        let compass = [339, 339, 339, 339, 345, 339, 339, 339, 339].map(|id| (id, 0));
        let pressed = [(1, 0), (1, 0)];
        let slab = |id: i16| craft(&grid(&[(id, 0); 3]), 3).map(|stack| (stack.id, stack.count, stack.damage));
        let (early, flat) = (version::before("b1.6.6"), version::before("b1.8.1"));
        let first = version::before("b1.3_01");

        assert_eq!(crafted(&bricks, 3).0, [44, 0][flat as usize]);
        assert_eq!(crafted(&compass, 3).0 > 0, !early);
        assert_eq!(crafted(&pressed, 2).0, [70, 0][first as usize]);
        assert_eq!(slab(1).unwrap().0, [44, 70][first as usize]);
        assert_eq!(slab(4).unwrap().2, [3, 0][first as usize]);
        assert!(all().iter().all(is_possible));
    }
}
