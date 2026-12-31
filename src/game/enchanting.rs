use super::Game;
use super::plugins::wire::{Spot, ids_tag};
use super::window::WindowKind;
use crate::data::blocks;
use crate::data::enchantments::{self, Enchantment};
use crate::data::items;
use crate::fire;
use crate::item::{ItemStack, Slot, take_from};
use crate::nbt::{Compound, Tag};
use crate::random::{Dice, Random};
use crate::version::rules;
use crate::world::World;
use crate::world::position::BlockPos;

#[derive(Default, Clone)]
pub struct Offer {
    pub cost: i32,
    pub enchantments: Vec<(i16, i16)>,
}

impl Offer {
    pub fn hint(&self) -> i16 {
        self.enchantments.first().map_or(-1, |(id, level)| id | level << 8)
    }
}

impl World {
    fn bookshelves(&self, table: BlockPos) -> i32 {
        let gaps = (0..9).map(|idx| (idx % 3 - 1, idx / 3 - 1)).filter(|gap| *gap != (0, 0));
        let mut count = 0;
        for (x, z) in gaps {
            let open = (0..2).all(|up| self.block(table.offset(x, up, z)).is_air());
            if !open {
                continue;
            }

            let mut spots = vec![(x * 2, z * 2)];
            if x != 0 && z != 0 {
                spots.extend([(x * 2, z), (x, z * 2)]);
            }

            let shelves = spots.iter().flat_map(|(x, z)| (0..2).map(move |up| table.offset(*x, up, *z)));
            count += shelves.filter(|pos| self.block(*pos).id() == blocks::BOOKSHELF).count() as i32;
        }

        count.min([15, 30][rules().olden.harsh_enchanting as usize])
    }
}

fn cost(random: &mut Random, option: i32, shelves: i32) -> i32 {
    let harsh = rules().olden.harsh_enchanting;
    let sure = match rules().olden.lucky_enchanting {
        true => random.below((shelves >> 1) + 1),
        false => shelves >> 1,
    };
    let base = random.below([8, 5][harsh as usize]) + 1 + sure + random.below(shelves + 1);
    let cost = match option {
        0 if harsh => base / 2 + 1,
        2 if harsh => base,
        0 => (base / 3).max(1),
        1 => base * 2 / 3 + 1,
        _ => base.max(shelves * 2),
    };

    [cost, 0][(cost < option + 1) as usize]
}

fn pick<'a>(random: &mut (impl Dice + ?Sized), options: &[(&'a Enchantment, i16)]) -> Option<(&'a Enchantment, i16)> {
    let total: i32 = options.iter().map(|(enchantment, _)| enchantment.weight).sum();
    if total == 0 {
        return None;
    }

    let mut roll = random.below(total);
    let chosen = options.iter().find(|(enchantment, _)| {
        roll -= enchantment.weight;
        roll < 0
    });

    chosen.copied()
}

fn shelf_order(count: usize) -> impl Fn(&(&Enchantment, i16)) -> i16 {
    let shelves = (count * 4).div_ceil(3).next_power_of_two().max(16) as i16;

    move |(enchantment, _)| enchantment.id & (shelves - 1)
}

pub fn choose(random: &mut (impl Dice + ?Sized), item: i16, cost: i32) -> Vec<(i16, i16)> {
    let harsh = rules().olden.harsh_enchanting as usize;
    let share = items::enchantability(item) / [4, 2][harsh] + 1;
    let level = cost + 1 + random.below(share) + random.below(share);
    let luck = 1.0 + (random.float() + random.float() - 1.0) * [0.15, 0.25][harsh];
    let mut power = ((level as f32 * luck + 0.5) as i32).max(1);
    let mut options: Vec<(&Enchantment, i16)> = enchantments::all()
        .iter()
        .filter(|enchantment| item == items::BOOK || enchantment.fits(item))
        .filter_map(|enchantment| Some((enchantment, enchantment.level_for(power)?)))
        .collect();
    let order = shelf_order(options.len());
    options.sort_by_key(order);
    power >>= harsh;
    let mut ret = Vec::new();
    while let Some((chosen, level)) = pick(random, &options) {
        ret.push((chosen.id, level));
        options.retain(|(other, _)| other.id != chosen.id && !chosen.rejects(other));
        if random.below(50) > power {
            break;
        }

        power /= 2;
    }

    ret
}

pub fn roll(random: &mut Random, item: i16, cost: i32) -> Vec<(i16, i16)> {
    let mut ret = choose(random, item, cost);
    if item != items::BOOK || ret.len() < 2 {
        return ret;
    }

    let picked = ret.remove(random.below(ret.len() as i32) as usize);

    match rules().handling.books_take_one_enchantment {
        true => vec![picked],
        false => ret,
    }
}

fn offers(item: &ItemStack, shelves: i32, seed: u64) -> [Offer; 3] {
    let mut random = Random::new(seed);
    let costs = [0, 1, 2].map(|option| cost(&mut random, option, shelves));

    std::array::from_fn(|option| {
        if costs[option] == 0 {
            return Offer::default();
        }

        let mut random = Random::new(seed.wrapping_add(option as u64 + 1));

        Offer {
            cost: costs[option],
            enchantments: roll(&mut random, item.id, costs[option]),
        }
    })
}

pub fn enchanted(item: &ItemStack, list: &[(i16, i16)]) -> ItemStack {
    let mut ret = item.clone();
    if ret.id == items::BOOK {
        ret.id = items::ENCHANTED_BOOK;
    }

    list.iter().for_each(|(id, level)| ret.set_enchantment(*id, *level));

    ret
}

fn read_choice(reply: &Compound) -> (Vec<(i16, i16)>, i32) {
    let kinds = reply.get("kinds").map_or(&[][..], Tag::as_ints).as_chunks().0;

    (kinds.iter().map(|[kind, level]| (*kind as i16, *level as i16)).collect(), reply.int_or("cost", 0) as i32)
}

impl Game {
    pub fn refresh_offers(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let Some(window) = &mut player.window else {
            return;
        };

        if window.own[0] != window.offered_for && !rules().enchanting_takes_lapis {
            player.enchant_seed = rand::random();
        }

        window.offered_for = window.own[0].clone();
        let player = &self.players[&id];
        let window = player.window.as_ref().unwrap();
        let enchantable = |stack: &&ItemStack| {
            items::enchantability(stack.id) > 0 && stack.enchantments().is_empty() && stack.count == 1
        };
        let shelves = self.world(player.body.dimension).bookshelves(window.blocks[0]);
        let item = window.own[0].as_ref().filter(enchantable);
        let offers = item.map(|item| offers(item, shelves, player.enchant_seed)).unwrap_or_default();
        let offers = match window.own[0].clone() {
            Some(item) if self.wants("prepare_enchant") => self.agree_on_offers(id, &item, offers, shelves),
            _ => offers,
        };
        if let Some(window) = &mut self.players.get_mut(&id).unwrap().window {
            window.offers = offers;
        }
    }

    fn table_spot(&self, id: i32) -> Option<Spot> {
        let player = &self.players[&id];
        let table = player.window.as_ref()?.blocks.first()?;

        Some(Spot(player.body.dimension, *table))
    }

    fn agree_on_offers(&mut self, id: i32, item: &ItemStack, mut offers: [Offer; 3], shelves: i32) -> [Offer; 3] {
        if offers.iter().all(|offer| offer.cost == 0) {
            return offers;
        }

        let costs: Vec<i32> = offers.iter().map(|offer| offer.cost).collect();
        let reply = fire!(self, "prepare_enchant", id, self.table_spot(id), item, costs, shelves);
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return Default::default();
        }

        let costs = reply.as_ref().map_or(&[][..], Tag::as_ints);
        offers.iter_mut().zip(costs).for_each(|(offer, cost)| offer.cost = *cost);

        offers
    }

    pub fn enchant(&mut self, id: i32, window: i8, option: i8) {
        let player = self.players.get_mut(&id).unwrap();
        let creative = player.is_creative();
        let Some(open) = player
            .window
            .as_mut()
            .filter(|open| open.kind == WindowKind::Enchanting && open.id as i8 == window && (0..3).contains(&option))
        else {
            return;
        };

        let offer = open.offers[option as usize].clone();
        let price = [offer.cost, option as i32 + 1][rules().enchanting_takes_lapis as usize];
        let lapis = open.own.get(1).map(|slot| slot.as_ref().map_or(0, |stack| stack.count) as i32);
        let paid = lapis.is_none_or(|lapis| lapis >= price);
        let affordable = creative || paid && player.level >= price && player.level >= offer.cost;
        let Some(item) = open.own[0].clone().filter(|_| affordable && !offer.enchantments.is_empty()) else {
            return;
        };

        let kinds = offer.enchantments.iter().flat_map(|(kind, level)| [*kind as i32, *level as i32]);
        let kinds = ids_tag(kinds);
        let reply = fire!(self, "enchant", id, self.table_spot(id), &item, offer.cost, kinds, option as i32);
        let chosen = match &reply {
            Some(reply) => reply.as_compound().map(read_choice).filter(|(kinds, _)| !kinds.is_empty()),
            None => Some((offer.enchantments, offer.cost)),
        };
        let player = self.players.get_mut(&id).unwrap();
        let level = player.level;
        let Some((chosen, _)) = chosen.filter(|(_, cost)| creative || level >= *cost) else {
            return;
        };

        let Some(open) = player.window.as_mut().filter(|open| open.id as i8 == window) else {
            return;
        };

        open.own[0] = Slot::Some(enchanted(&item, &chosen));
        if !creative {
            open.own.get_mut(1).into_iter().for_each(|slot| drop(take_from(slot, price as u8)));
            player.add_levels(-price);
        }

        player.enchant_seed = rand::random();
        self.award(id, "enchantments");
        self.refresh_offers(id);
    }
}
