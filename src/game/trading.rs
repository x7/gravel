use super::Game;
use super::mob::MobKind;
use super::window::WindowKind;
use crate::data::blocks;
use crate::data::enchantments;
use crate::data::items;
use crate::item::{ItemStack, Slot, take_from};
use crate::nbt::{Compound, Tag};
use crate::random::Random;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::position::{BlockPos, Vec3};

const DOOR_REACH: i32 = 16;

#[derive(Clone)]
pub struct Trade {
    pub buy: ItemStack,
    pub extra: Slot,
    pub sell: ItemStack,
    pub uses: i32,
    pub max: i32,
}

#[derive(Default)]
pub struct Trades {
    pub offers: Vec<Trade>,
    pub career: i32,
    pub level: usize,
    pub customer: Option<i32>,
    pub restock: i32,
}

#[derive(Clone, Copy)]
pub enum Deal {
    Buys(i16, i32, i32),
    Sells(i16, i32, i32),
    Bundles(i16, i32, i32),
    Enchanted(i16, i32, i32),
    Swaps(i16, i32, i16, i32, i32),
    Improves(i16, i32, i32),
    Book,
    Wool,
}

use Deal::*;

impl Deal {
    fn goods(&self) -> (std::mem::Discriminant<Deal>, i16) {
        let id = match *self {
            Buys(id, ..) | Sells(id, ..) | Bundles(id, ..) | Enchanted(id, ..) | Improves(id, ..) => id,
            Swaps(_, _, id, ..) => id,
            Book | Wool => 0,
        };

        (std::mem::discriminant(self), id)
    }

    fn todays_price(self) -> Deal {
        let repriced = rules().repriced.iter().find(|deal| deal.goods() == self.goods());

        repriced.copied().unwrap_or(self)
    }
}

pub enum Market {
    Careers,
    Luck(&'static [&'static [(Deal, f32)]; 5]),
}

type Levels = &'static [&'static [Deal]];

const WOOL: i16 = blocks::WOOL as i16;
const COAL: Deal = Buys(items::COAL, 16, 24);
const IRON: Deal = Buys(items::IRON_INGOT, 7, 9);
const DIAMOND: Deal = Buys(items::DIAMOND, 3, 4);

const FARMER: Levels = &[
    &[
        Buys(items::WHEAT, 18, 22),
        Buys(items::POTATO, 15, 19),
        Buys(items::CARROT, 15, 19),
        Bundles(items::BREAD, 2, 4),
    ],
    &[Buys(blocks::PUMPKIN as i16, 8, 13), Bundles(items::PUMPKIN_PIE, 2, 3)],
    &[Buys(blocks::MELON_BLOCK as i16, 7, 12), Bundles(items::APPLE, 5, 7)],
    &[Bundles(items::COOKIE, 6, 10), Sells(items::CAKE, 1, 1)],
];
const FISHERMAN: Levels = &[
    &[
        Buys(items::STRING, 15, 20),
        COAL,
        Swaps(items::FISH, 6, items::COOKED_FISH, 6, 6),
    ],
    &[Enchanted(items::FISHING_ROD, 7, 8)],
];
const SHEPHERD: Levels = &[
    &[Buys(WOOL, 16, 22), Sells(items::SHEARS, 3, 4)],
    &[Wool, Wool, Wool, Wool],
];
const FLETCHER: Levels = &[
    &[Buys(items::STRING, 15, 20), Bundles(items::ARROW, 8, 12)],
    &[
        Sells(items::BOW, 2, 3),
        Swaps(blocks::GRAVEL as i16, 10, items::FLINT, 8, 8),
    ],
];
const LIBRARIAN: Levels = &[
    &[Buys(items::PAPER, 24, 36), Book],
    &[
        Buys(items::BOOK, 8, 10),
        Sells(items::COMPASS, 10, 12),
        Sells(blocks::BOOKSHELF as i16, 3, 4),
    ],
    &[
        Buys(items::WRITTEN_BOOK, 2, 2),
        Sells(items::CLOCK, 10, 12),
        Bundles(blocks::GLASS as i16, 3, 5),
    ],
    &[Book],
    &[Book],
    &[Sells(items::NAME_TAG, 20, 22)],
];
const CLERIC: Levels = &[
    &[Buys(items::ROTTEN_FLESH, 36, 40), Buys(items::GOLD_INGOT, 8, 10)],
    &[Bundles(items::REDSTONE, 1, 4), Bundles(items::DYE, 1, 2)],
    &[Sells(items::ENDER_EYE, 7, 11), Bundles(blocks::GLOWSTONE as i16, 1, 3)],
    &[Sells(items::EXPERIENCE_BOTTLE, 3, 11)],
];
const ARMORER: Levels = &[
    &[COAL, Sells(306, 4, 6)],
    &[IRON, Sells(307, 10, 14)],
    &[DIAMOND, Enchanted(311, 16, 19)],
    &[
        Sells(305, 5, 7),
        Sells(304, 9, 11),
        Sells(302, 5, 7),
        Sells(303, 11, 15),
    ],
];
const WEAPONSMITH: Levels = &[
    &[COAL, Sells(258, 6, 8)],
    &[IRON, Enchanted(267, 9, 10)],
    &[DIAMOND, Enchanted(276, 12, 15), Enchanted(279, 9, 12)],
];
const TOOLSMITH: Levels = &[
    &[COAL, Enchanted(256, 5, 7)],
    &[IRON, Enchanted(257, 9, 11)],
    &[DIAMOND, Enchanted(278, 12, 15)],
];
const BUTCHER: Levels = &[
    &[Buys(items::PORKCHOP, 14, 18), Buys(items::CHICKEN, 14, 18)],
    &[
        COAL,
        Bundles(items::COOKED_PORKCHOP, 5, 7),
        Bundles(items::COOKED_CHICKEN, 6, 8),
    ],
];
const LEATHERWORKER: Levels = &[
    &[Buys(items::LEATHER, 9, 12), Sells(300, 2, 4)],
    &[Enchanted(299, 7, 12)],
    &[Sells(items::SADDLE, 8, 10)],
];

const CAREERS: [&[(&str, Levels)]; 5] = [
    &[
        ("farmer", FARMER),
        ("fisherman", FISHERMAN),
        ("shepherd", SHEPHERD),
        ("fletcher", FLETCHER),
    ],
    &[("librarian", LIBRARIAN)],
    &[("cleric", CLERIC)],
    &[("armor", ARMORER), ("weapon", WEAPONSMITH), ("tool", TOOLSMITH)],
    &[("butcher", BUTCHER), ("leather", LEATHERWORKER)],
];

fn plain(id: i16, count: i32) -> ItemStack {
    ItemStack::new(id, count.clamp(1, 64) as u8, [0, 4][(id == items::DYE) as usize])
}

fn emeralds(count: i32) -> ItemStack {
    plain(items::EMERALD, count)
}

impl Trade {
    fn new(buy: ItemStack, extra: Slot, sell: ItemStack) -> Self {
        Trade {
            buy,
            extra,
            sell,
            uses: 0,
            max: 7,
        }
    }

    fn accepts(&self, first: &Slot, second: &Slot) -> bool {
        let covers = |slot: &Slot, wanted: &ItemStack| {
            slot.as_ref().is_some_and(|stack| {
                stack.id == wanted.id && stack.damage == wanted.damage && stack.count >= wanted.count
            })
        };
        let rest = match &self.extra {
            Some(extra) => covers(second, extra),
            None => second.is_none(),
        };

        self.uses < self.max && covers(first, &self.buy) && rest
    }

    fn to_nbt(&self) -> Tag {
        let mut ret = Compound::new()
            .with("buy", self.buy.to_nbt())
            .with("sell", self.sell.to_nbt())
            .with("uses", self.uses)
            .with("maxUses", self.max)
            .with("rewardExp", true);
        if let Some(extra) = &self.extra {
            ret.set("buyB", extra.to_nbt());
        }

        Tag::Compound(ret)
    }

    fn from_nbt(compound: &Compound) -> Option<Trade> {
        let stack = |name: &str| compound.compound(name).and_then(ItemStack::from_nbt);

        Some(Trade {
            buy: stack("buy")?,
            extra: stack("buyB"),
            sell: stack("sell")?,
            uses: compound.int_or("uses", 0) as i32,
            max: compound.int_or("maxUses", 7) as i32,
        })
    }
}

impl Trades {
    fn new(profession: i32, random: &mut Random) -> Self {
        let careers = CAREERS[profession.clamp(0, 4) as usize];

        Trades {
            career: random.below(careers.len() as i32),
            ..Trades::default()
        }
    }

    fn add_or_improve(&mut self, fresh: Trade) {
        let same = |known: &&mut Trade| {
            known.buy.id == fresh.buy.id
                && known.sell.id == fresh.sell.id
                && known.extra.as_ref().map(|extra| extra.id) == fresh.extra.as_ref().map(|extra| extra.id)
        };
        let Some(known) = self.offers.iter_mut().find(same) else {
            self.offers.push(fresh);
            return;
        };

        let count = |trade: &Trade| trade.extra.as_ref().map_or(0, |extra| extra.count);
        let better = match fresh.extra {
            Some(_) => count(&fresh) < count(known),
            None => fresh.buy.count < known.buy.count,
        };
        if better {
            *known = fresh;
        }
    }

    pub fn read(compound: &Compound) -> Option<Trades> {
        let offers = compound.compound("Offers")?.list("Recipes");

        Some(Trades {
            offers: offers.iter().filter_map(Tag::as_compound).filter_map(Trade::from_nbt).collect(),
            career: (compound.int_or("Career", 1) as i32 - 1).max(0),
            level: compound.int_or("CareerLevel", 1).max(0) as usize,
            ..Trades::default()
        })
    }

    pub fn write(&self, ret: Compound) -> Compound {
        let offers: Vec<Tag> = self.offers.iter().map(Trade::to_nbt).collect();

        ret.with("Offers", Compound::new().with("Recipes", offers))
            .with("Career", self.career + 1)
            .with("CareerLevel", self.level as i32)
    }
}

impl Game {
    fn enchanted_goods(&mut self, id: i16) -> ItemStack {
        let power = self.random.between(5, 19);
        let mut ret = plain(id, 1);
        self.enchant_randomly(&mut ret, power);

        ret
    }

    fn deal(&mut self, deal: Deal) -> Trade {
        let random = &mut self.random;
        match deal {
            Buys(id, low, high) => Trade::new(plain(id, random.between(low, high)), None, emeralds(1)),
            Sells(id, low, high) => Trade::new(emeralds(random.between(low, high)), None, plain(id, 1)),
            Bundles(id, low, high) => Trade::new(emeralds(1), None, plain(id, random.between(low, high))),
            Swaps(from, count, to, low, high) => {
                Trade::new(plain(from, count), Some(emeralds(1)), plain(to, random.between(low, high)))
            }
            Improves(id, low, high) => {
                let price = emeralds(random.between(low, high));
                Trade::new(plain(id, 1), Some(price), self.enchanted_goods(id))
            }
            Wool => {
                let color = random.below(16) as i16;
                let price = random.between(1, 2);
                Trade::new(emeralds(price), None, ItemStack::new(WOOL, 1, color))
            }
            Enchanted(id, low, high) => {
                let price = emeralds(random.between(low, high));
                Trade::new(price, None, self.enchanted_goods(id))
            }
            Book => {
                let all = enchantments::all();
                let picked = &all[random.below(all.len() as i32) as usize];
                let level = random.between(1, picked.max_level as i32);
                let price = (2 + random.below(5 + level * 10) + 3 * level).min(64);
                let mut book = ItemStack::new(items::ENCHANTED_BOOK, 1, 0);
                book.set_enchantment(picked.id, level as i16);
                Trade::new(emeralds(price), Some(plain(items::BOOK, 1)), book)
            }
        }
    }

    fn careers_of(&mut self, id: i32) -> Levels {
        let mob = self.mob_of(id);
        let careers = CAREERS[mob.variant.clamp(0, 4) as usize];
        let career = mob.trades.as_ref().map_or(0, |trades| trades.career);

        careers[career as usize % careers.len()].1
    }

    fn unlock_trades(&mut self, id: i32) {
        let job = self.mob_of(id).variant.clamp(0, 4) as usize;
        match rules().trades {
            Market::Careers => self.unlock_career_trades(id),
            Market::Luck(jobs) => self.unlock_lucky_trade(id, jobs[job]),
        }
    }

    fn unlock_lucky_trade(&mut self, id: i32, chances: &[(Deal, f32)]) {
        const USUAL_LIMIT: f32 = 0.9;

        let known = self.mob_of(id).trades.as_ref().map_or(0, |trades| trades.offers.len());
        let boost = (known as f32).sqrt() * 0.2;
        let lucky = |random: &mut Random, chance: f32| {
            let chance = chance + boost;
            random.float() < chance.min(USUAL_LIMIT * 2.0 - chance)
        };
        let random = &mut self.random;
        let known = |deal: &Deal| !matches!(deal, Book) || items::exists(items::ENCHANTED_BOOK);
        let known = chances.iter().filter(|(deal, _)| known(deal));
        let picked: Vec<Deal> = known.filter(|(_, chance)| lucky(random, *chance)).map(|(deal, _)| *deal).collect();
        let deal = match picked.len() {
            0 => Buys(items::GOLD_INGOT, 8, 9),
            count => picked[self.random.below(count as i32) as usize],
        };
        let fresh = self.deal(deal.todays_price());
        self.mob_of(id).trades.as_mut().unwrap().add_or_improve(fresh);
    }

    fn unlock_career_trades(&mut self, id: i32) {
        let levels = self.careers_of(id);
        let level = self.mob_of(id).trades.as_ref().map_or(0, |trades| trades.level);
        let fresh: Vec<Trade> =
            levels.get(level).into_iter().flat_map(|deals| deals.iter()).map(|deal| self.deal(*deal)).collect();
        let trades = self.mob_of(id).trades.as_mut().unwrap();
        trades.offers.extend(fresh);
        trades.level += 1;
    }

    pub fn open_trades(&mut self, id: i32, villager: i32) {
        if self.mob_of(villager).trades.is_none() {
            let trades = Trades::new(self.entities[&villager].mob().unwrap().variant, &mut self.random);
            self.mob_of(villager).trades = Some(Box::new(trades));
            self.unlock_trades(villager);
        }

        let trades = self.mob_of(villager).trades.as_mut().unwrap();
        if trades.customer.is_some() {
            return;
        }

        trades.customer = Some(id);
        let career = trades.career as usize;
        let mob = self.mob_of(villager);
        let careers = CAREERS[mob.variant.clamp(0, 4) as usize];
        let title = match rules().trades {
            Market::Careers => format!("entity.Villager.{}", careers[career % careers.len()].0),
            Market::Luck(_) => "entity.Villager.name".to_string(),
        };
        let name = self.entities[&villager].body.name.clone();
        self.open_villager(id, villager, title, name);
        self.sound_from(villager, "mob.villager.haggle");
        self.send_trades(id);
    }

    fn send_trades(&mut self, id: i32) {
        let Some(window) = self.players[&id].window.as_ref().filter(|window| window.kind == WindowKind::Trading) else {
            return;
        };

        let (number, villager) = (window.id, window.entity.unwrap());
        let Some(trades) = self.entities[&villager].mob().and_then(|mob| mob.trades.as_ref()) else {
            return;
        };

        self.players[&id].send(wire().trades(number, &trades.offers));
    }

    pub fn select_trade(&mut self, id: i32, index: i32) {
        let player = self.players.get_mut(&id).unwrap();
        if let Some(window) = player.window.as_mut().filter(|window| window.kind == WindowKind::Trading) {
            window.choice = index.max(0) as usize;
            self.refresh_result(id);
        }
    }

    fn matching_trade(&self, id: i32) -> Option<(i32, usize)> {
        let window = self.players[&id].window.as_ref()?;
        let villager = window.entity?;
        let trades = self.entities.get(&villager)?.mob()?.trades.as_ref()?;
        let fits = |index: &usize| {
            let trade = trades.offers.get(*index);
            trade.is_some_and(|trade| trade.accepts(&window.own[0], &window.own[1]))
        };
        let index = [window.choice].into_iter().chain(0..trades.offers.len()).find(fits)?;

        Some((villager, index))
    }

    pub fn trade_result(&self, id: i32) -> Slot {
        let (villager, index) = self.matching_trade(id)?;
        let trades = self.entities[&villager].mob()?.trades.as_ref()?;

        Some(trades.offers[index].sell.clone())
    }

    pub fn finish_trade(&mut self, id: i32) {
        let Some((villager, index)) = self.matching_trade(id) else {
            return;
        };

        let careers = matches!(rules().trades, Market::Careers);
        let trades = self.mob_of(villager).trades.as_mut().unwrap();
        let newest = index + 1 == trades.offers.len();
        let trade = &mut trades.offers[index];
        trade.uses += 1;
        let (first, second) = (trade.buy.count, trade.extra.as_ref().map_or(0, |extra| extra.count));
        if careers && (trade.uses == 1 || trade.uses >= trade.max) || !careers && newest {
            trades.restock = 40;
        }

        let own = &mut self.players.get_mut(&id).unwrap().window.as_mut().unwrap().own;
        take_from(&mut own[0], first);
        take_from(&mut own[1], second);
        self.sound_from(villager, "mob.villager.yes");
        if careers {
            let body = &self.entities[&villager].body;
            let (dimension, spot) = (body.dimension, body.pos.raised(0.5));
            let experience = 3 + self.random.below(4);
            self.drop_orb(dimension, spot, experience);
        }

        self.send_trades(id);
        self.count_stat(id, "stat.tradedWithVillager", 1);
    }

    pub fn tick_villager(&mut self, id: i32) {
        let tick = self.tick;
        if let Some(trades) = &mut self.mob_of(id).trades {
            trades.restock -= (trades.restock > 0 && trades.customer.is_none()) as i32;
            if trades.restock == 1 {
                trades.restock = 0;
                self.restock(id);
            }
        }

        if (tick + id as i64) % 200 == 0 && !rules().wild.mobs_ignore_villages {
            self.tend_village(id);
        }
    }

    fn restock(&mut self, id: i32) {
        let more = self.random.between(2, 12);
        let trades = self.mob_of(id).trades.as_mut().unwrap();
        trades.offers.iter_mut().filter(|trade| trade.uses >= trade.max).for_each(|trade| trade.max += more);
        self.unlock_trades(id);
        self.add_effect(id, crate::data::effects::Effect::new(crate::data::effects::REGENERATION, 0, 200));
    }

    pub fn doors_around(&self, dimension: Dimension, middle: BlockPos, reach: i32) -> usize {
        let world = self.world(dimension);
        let width = reach * 2 + 1;
        let spots = (0..width * width * 9)
            .map(|idx| middle.offset(idx % width - reach, idx / (width * width) - 4, idx / width % width - reach));
        let is_door = |state: crate::data::blocks::BlockState| {
            state.is_door() && state.id() != blocks::IRON_DOOR && state.meta() & 8 == 0
        };

        spots.filter(|pos| is_door(world.block(*pos))).count()
    }

    fn tend_village(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.pos);
        let doors = self.doors_around(dimension, body.block(), DOOR_REACH);
        let near = |game: &Game, kind: MobKind| -> Vec<i32> {
            let close = game
                .entities
                .values()
                .filter(|entity| entity.body.dimension == dimension && entity.body.pos.distance_squared(pos) < 1024.0);
            let same = close.filter(|entity| entity.mob().is_some_and(|mob| mob.kind == kind));
            same.map(|entity| entity.body.id).collect()
        };
        let villagers = near(self, MobKind::Villager);
        let golems = near(self, MobKind::IronGolem).len();
        if doors >= 21 && villagers.len() >= 10 && golems < villagers.len() / 10 && self.random.below(4) == 0 {
            let golem = self.spawn_mob(dimension, pos + Vec3::new(1.0, 0.0, 1.0), MobKind::IronGolem);
            self.announce(golem, "VILLAGE_DEFENSE");
        }

        let ready = |game: &mut Game, id: i32| {
            let mob = game.mob_of(id);
            !mob.is_baby() && mob.breeding_pause == 0
        };
        if villagers.len() * 100 >= doors * 35 || !ready(self, id) {
            return;
        }

        let partner = villagers.into_iter().find(|other| *other != id && ready(self, *other));
        if let Some(partner) = partner {
            self.breed(id, partner);
        }
    }
}
