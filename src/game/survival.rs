use super::Game;
use super::combat::{Cause, Damage, enchant};
use super::entity::{Body, EntityKind};
use super::fight::Bite;
use super::mob::MobKind;
use super::movement::{in_lava, in_water};
use super::player::{Chipping, GameMode, Player};
use super::plugins::wire::{Place, items_tag, read_item};
use crate::data::blocks;
use crate::data::effects::{self, Effect};
use crate::data::items;
use crate::item::ItemStack;
use crate::log;
use crate::nbt::Tag;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::position::{BlockPos, Vec3};
use crate::{fire, refused};

pub const EAT_TICKS: i32 = 32;
const VOID_LEVEL: f64 = -64.0;

struct Death {
    drops: Vec<ItemStack>,
    experience: i32,
    message: Option<String>,
    keeps_items: bool,
    keeps_level: bool,
    level: i32,
    progress: i32,
}

impl Game {
    pub fn tick_players(&mut self) {
        self.repeat_teleports();
        self.show_newcomers();
        let ids: Vec<i32> = self.players.keys().copied().collect();
        for id in ids {
            self.tick_player(id);
            self.sync_player(id);
        }
    }

    fn tick_player(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        player.body.age += 1;
        player.chat_heat = (player.chat_heat - 1).max(0);
        player.invulnerable = (player.invulnerable - 1).max(0);
        if !player.is_alive() {
            player.living.death_ticks += 1;
            return;
        }

        self.follow_watched(id);
        self.count_time(id);
        self.score_health(id);
        self.tick_hazards(id);
        if !self.players[&id].is_alive() {
            return;
        }

        self.tick_effects(id);
        self.tick_hunger(id);
        self.tick_using(id);
        self.tick_digging(id);
        self.tick_sleep(id);
        self.pick_things_up(id);
        self.touch_blocks(id);
    }

    fn follow_watched(&mut self, id: i32) {
        let player = &self.players[&id];
        let Some(watched) = player.custom.watching else {
            return;
        };

        let found = self.body(watched).filter(|body| !body.removed && body.dimension == player.body.dimension);
        let place = found.map(Body::place).filter(|_| player.is_spectator() && !player.sneaking);
        let player = self.players.get_mut(&id).unwrap();
        let Some(place) = place else {
            player.custom.watching = None;
            return player.send(wire().camera(id));
        };

        (player.body.pos, player.body.yaw, player.body.pitch) = (place.pos, place.yaw, place.pitch);
    }

    pub fn watch(&mut self, id: i32, target: i32) {
        let player = self.players.get_mut(&id).unwrap();
        player.custom.watching = Some(target);
        player.send(wire().camera(target));
    }

    pub fn tick_hazards(&mut self, id: i32) {
        let body = self.body(id).unwrap();
        let world = self.world(body.dimension);
        let (wet, burning_hot) = (in_water(world, body), in_lava(world, body));
        let eyes = BlockPos::containing(body.eyes());
        let (under_water, stuck) = (world.block(eyes).is_water(), world.block(eyes).is_cube());
        let in_fire = body.touched().blocks().any(|pos| world.block(pos).id() == blocks::FIRE);
        let rained_on = self.rains_on(body.dimension, eyes);
        let below = body.pos.y < VOID_LEVEL;
        let ghost = self.players.get(&id).is_some_and(Player::is_spectator);
        if ghost {
            return;
        }

        let living = self.living_mut(id).unwrap();
        living.resistant = (living.resistant - 1).max(0);
        living.attacked_ago += 1;
        if living.attacked_ago > 100 {
            living.attacker = None;
        }

        if below {
            self.hurt(id, Damage::plain(Cause::Void, 4.0));
        }

        if stuck {
            self.hurt(id, Damage::plain(Cause::Suffocation, 1.0));
        }

        if burning_hot {
            self.hurt(id, Damage::plain(Cause::Lava, 4.0));
            self.ignite(id, 300, None);
        }

        if in_fire {
            self.hurt(id, Damage::plain(Cause::Fire, 1.0));
            self.ignite(id, 160, None);
        }

        self.tick_fire(id, wet || rained_on);
        self.tick_air(id, wet, under_water);
    }

    fn tick_fire(&mut self, id: i32, wet: bool) {
        let body = self.body_mut(id).unwrap();
        if body.fire <= 0 {
            return;
        }

        if wet {
            body.fire = 0;
            let (dimension, pos) = (body.dimension, body.pos);
            return self.sound(dimension, pos, "random.fizz", 0.7, 1.6);
        }

        body.fire -= 1;
        if body.fire % 20 == 0 {
            self.hurt(id, Damage::plain(Cause::Burning, 1.0));
        }
    }

    fn tick_air(&mut self, id: i32, wet: bool, under_water: bool) {
        let respiration = self.players.get(&id).and_then(|player| player.inventory.armor()[0].as_ref());
        let respiration = respiration.map_or(0, |stack| stack.enchantment(enchant::RESPIRATION)) as i32;
        let creative = self.players.get(&id).is_some_and(|player| !player.mode.is_vulnerable());
        let saved = respiration > 0 && self.random.below(respiration + 1) > 0;
        let mob = self.entities.get(&id).and_then(|entity| entity.mob());
        let swims = mob.is_some_and(|mob| !mob.needs_air());
        let stranded = mob.is_some_and(|mob| mob.kind == MobKind::Squid) && rules().wild.squids_need_water && !wet;
        let living = self.living_mut(id).unwrap();
        if !stranded && (!under_water || creative || swims) || living.effect(effects::WATER_BREATHING).is_some() {
            living.air = 300;
            return;
        }

        living.air -= !saved as i32;
        if living.air <= -20 {
            living.air = 0;
            self.hurt(id, Damage::plain(Cause::Drowning, 2.0));
        }
    }

    pub fn add_effect(&mut self, id: i32, effect: Effect) {
        if effect.id > rules().last_effect {
            return;
        }

        if effects::is_instant(effect.id) {
            return self.instant_effect(id, effect, 1.0, None);
        }

        let Some(living) = self.living_mut(id) else {
            return;
        };

        let known = living.effect(effect.id);
        let weaker = known.is_some_and(|known| {
            known.amplifier > effect.amplifier
                || known.amplifier == effect.amplifier && known.duration >= effect.duration
        });
        if weaker {
            return;
        }

        self.remove_effect(id, effect.id);
        let living = self.living_mut(id).unwrap();
        living.effects.push(effect);
        if effect.id == effects::ABSORPTION {
            living.absorption = 4.0 * (effect.amplifier as f32 + 1.0);
        }

        if effect.id == effects::HEALTH_BOOST {
            living.max_health += 4.0 * (effect.amplifier as f32 + 1.0);
        }

        if let Some(player) = self.players.get(&id) {
            player.send(wire().effect(id, &effect));
        }
    }

    pub fn remove_effect(&mut self, id: i32, effect: u8) -> bool {
        let Some(living) = self.living_mut(id) else {
            return false;
        };

        let Some(old) = living.effect(effect) else {
            return false;
        };

        living.effects.retain(|known| known.id != effect);
        if effect == effects::ABSORPTION {
            living.absorption = 0.0;
        }

        if effect == effects::HEALTH_BOOST {
            living.max_health -= 4.0 * (old.amplifier as f32 + 1.0);
            living.health = living.health.min(living.max_health);
        }

        if let Some(player) = self.players.get(&id) {
            player.send(wire().remove_effect(id, effect));
        }

        true
    }

    pub fn instant_effect(&mut self, id: i32, effect: Effect, strength: f32, attacker: Option<i32>) {
        if effect.id == effects::SATURATION {
            let points = effect.amplifier as i32 + 1;
            return self.feed(id, points, 2.0 * points as f32);
        }

        let undead = self.entities.get(&id).and_then(|entity| entity.mob()).is_some_and(|mob| mob.is_undead());
        let heals = (effect.id == effects::INSTANT_HEALTH) != undead;
        let power = (1 << effect.amplifier.min(8)) as f32 * strength;
        if heals {
            return self.heal(id, (rules().fight.instant_health * power).round(), "MAGIC");
        }

        self.hurt(
            id,
            Damage {
                cause: Cause::Magic,
                amount: (6.0 * power).round(),
                attacker,
                by: None,
                from: None,
            },
        );
    }

    pub fn heal(&mut self, id: i32, amount: f32, reason: &str) {
        let reply = fire!(self, "heal", id, amount as f64, reason);
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return;
        }

        let amount = reply.and_then(|reply| reply.as_f64()).map_or(amount, |amount| amount as f32);
        if let Some(living) = self.living_mut(id).filter(|living| !living.is_dead()) {
            living.health = (living.health + amount).min(living.max_health);
        }
    }

    pub fn feed(&mut self, id: i32, points: i32, saturation: f32) {
        if !rules().basics.hunger {
            return self.heal(id, points as f32, "EATING");
        }

        let Some(player) = self.players.get(&id) else {
            return;
        };

        let food = (player.food + points).min(20);
        if self.set_food(id, food) {
            let player = self.players.get_mut(&id).unwrap();
            player.saturation = (player.saturation + saturation).min(player.food as f32);
        }
    }

    fn set_food(&mut self, id: i32, food: i32) -> bool {
        let reply = fire!(self, "food", id, food);
        let refused = reply.as_ref().is_some_and(Tag::is_refusal);
        let player = self.players.get_mut(&id).unwrap();
        match refused {
            true => player.shown_health.1 = -1,
            false => player.food = reply.map_or(food, |reply| reply.number()),
        }

        !refused
    }

    pub fn tick_effects(&mut self, id: i32) {
        let Some(living) = self.living_mut(id).filter(|living| !living.effects.is_empty()) else {
            return;
        };

        let active = living.effects.clone();
        active.iter().for_each(|effect| self.pulse_effect(id, effect));
        let Some(living) = self.living_mut(id) else {
            return;
        };

        living.effects.iter_mut().for_each(|effect| effect.duration -= 1);
        let ended: Vec<u8> =
            living.effects.iter().filter(|effect| effect.duration <= 0).map(|effect| effect.id).collect();
        ended.into_iter().for_each(|effect| {
            self.remove_effect(id, effect);
        });
    }

    fn pulse_effect(&mut self, id: i32, effect: &Effect) {
        let base = match effect.id {
            effects::REGENERATION => rules().fight.regeneration_every,
            effects::POISON => 25,
            effects::WITHER => 40,
            effects::HUNGER => 1,
            _ => return,
        };
        let every = (base >> effect.amplifier.min(7)).max(1);
        if effect.duration % every != 0 {
            return;
        }

        match effect.id {
            effects::REGENERATION => self.heal(id, 1.0, "MAGIC_REGEN"),
            effects::POISON if self.living(id).unwrap().health > 1.0 => {
                self.hurt(id, Damage::plain(Cause::Poison, 1.0));
            }
            effects::WITHER => {
                self.hurt(id, Damage::plain(Cause::Wither, 1.0));
            }
            effects::HUNGER => {
                if let Some(player) = self.players.get_mut(&id) {
                    player.exhaust(0.025 * (effect.amplifier as f32 + 1.0));
                }
            }
            _ => {}
        }
    }

    fn tick_hunger(&mut self, id: i32) {
        let regenerates = self.level.rule("naturalRegeneration");
        let difficulty = self.difficulty;
        let player = self.players.get_mut(&id).unwrap();
        if player.exhaustion > 4.0 {
            player.exhaustion -= 4.0;
            let had_saturation = player.saturation > 0.0;
            player.saturation = (player.saturation - 1.0).max(0.0);
            let food = (player.food - 1).max(0);
            if !had_saturation && difficulty > 0 {
                self.set_food(id, food);
            }
        }

        let player = self.players.get_mut(&id).unwrap();
        let hurt = player.living.health < player.living.max_health;
        if difficulty == 0 && hurt && player.body.age % 20 == 0 && regenerates {
            self.heal(id, 1.0, "REGEN");
        }

        if !rules().basics.hunger {
            return;
        }

        let player = self.players.get_mut(&id).unwrap();
        let heals = regenerates && player.food >= 18 && hurt;
        if !heals && player.food > 0 {
            player.food_timer = 0;
            return;
        }

        player.food_timer += 1;
        if player.food_timer < 80 {
            return;
        }

        player.food_timer = 0;
        if heals {
            player.exhaust(rules().fight.healing_tires);
            return self.heal(id, 1.0, "SATIATED");
        }

        let floor = [20.0, 10.0, 1.0, 0.0][difficulty as usize];
        if player.living.health > floor {
            self.hurt(id, Damage::plain(Cause::Starving, 1.0));
        }
    }

    fn tick_using(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let Some(ticks) = &mut player.using else {
            return;
        };

        *ticks += 1;
        let ticks = *ticks;
        let Some(stack) = player.inventory.held_item().clone() else {
            player.using = None;
            return;
        };

        let edible = items::food(stack.id).is_some() || items::is_drink(stack.id);
        if edible && ticks >= EAT_TICKS {
            player.using = None;
            self.eat(id, stack);
        }
    }

    pub fn eat(&mut self, id: i32, stack: ItemStack) {
        let reply = fire!(self, "consume", id, &stack);
        match self.altered(reply, Some(stack)) {
            Ok(eaten) => eaten.into_iter().for_each(|stack| self.finish_eating(id, &stack)),
            Err(()) => self.spit_out(id),
        }
    }

    fn spit_out(&mut self, id: i32) {
        self.resend_held(id);
        self.players.get_mut(&id).unwrap().shown_health.1 = -1;
    }

    fn finish_eating(&mut self, id: i32, stack: &ItemStack) {
        let player = self.players.get_mut(&id).unwrap();
        if rules().basics.hunger {
            player.send(wire().status(id, 9));
        }

        let (dimension, pos) = (player.body.dimension, player.body.pos);
        player.use_up_held();
        let is_creative = player.is_creative();
        self.count_item(id, "useItem", stack.id, 1);
        let container = match stack.id {
            items::POTION => Some(items::GLASS_BOTTLE),
            items::MILK_BUCKET => Some(items::BUCKET),
            items::MUSHROOM_STEW | 413 => Some(items::BOWL),
            _ => None,
        };
        if let Some(container) = container.filter(|_| !is_creative) {
            self.hand_back(id, ItemStack::new(container, 1, 0));
        }

        if stack.id == items::MILK_BUCKET {
            let active: Vec<u8> = self.players[&id].living.effects.iter().map(|effect| effect.id).collect();
            active.into_iter().for_each(|effect| {
                self.remove_effect(id, effect);
            });
        }

        if stack.id == items::POTION {
            effects::from_potion(stack.damage).into_iter().for_each(|effect| self.add_effect(id, effect));
        }

        if let Some(food) = items::food(stack.id) {
            self.feed(id, food.points, food.saturation);
            self.sound(dimension, pos, "random.burp", 0.5, 1.0);
        }

        self.food_effects(id, stack);
    }

    fn hand_back(&mut self, id: i32, stack: ItemStack) {
        let held = self.players.get_mut(&id).unwrap().inventory.held_mut();
        match held {
            None => *held = Some(stack),
            Some(_) => self.give(id, stack),
        }
    }

    fn food_effects(&mut self, id: i32, stack: &ItemStack) {
        let list: &[Bite] = match (stack.id, stack.damage) {
            (items::GOLDEN_APPLE, 1) => rules().fight.enchanted_apple,
            (items::GOLDEN_APPLE, _) => rules().fight.golden_apple,
            (items::ROTTEN_FLESH, _) if self.random.below(10) < 8 => &[(effects::HUNGER, 0, 600)],
            (items::CHICKEN, _) if self.random.below(10) < 3 => &[(effects::HUNGER, 0, 600)],
            (items::POISONOUS_POTATO, _) if self.random.below(10) < 6 => &[(effects::POISON, 0, 100)],
            (items::SPIDER_EYE, _) => &[(effects::POISON, 0, 100)],
            (items::FISH, 3) => &[
                (effects::POISON, 3, 1200),
                (effects::HUNGER, 2, 300),
                (effects::NAUSEA, 1, 300),
            ],
            _ => &[],
        };

        for (effect, amplifier, duration) in list {
            self.add_effect(id, Effect::new(*effect, *amplifier, *duration));
        }
    }

    pub fn give(&mut self, id: i32, stack: ItemStack) {
        if let Some(left) = self.players.get_mut(&id).unwrap().gain(stack) {
            self.toss(id, left, false);
        }
    }

    pub fn toss(&mut self, id: i32, stack: ItemStack, scatter: bool) {
        let player = &self.players[&id];
        let (eyes, look) = (player.eyes(), player.look());
        let mut motion = look * 0.3;
        motion.y += 0.1;
        let (angle, spread) = (self.random.double() * std::f64::consts::TAU, self.random.double() * 0.02);
        motion +=
            Vec3::new(angle.cos() * spread, (self.random.double() - self.random.double()) * 0.1, angle.sin() * spread);
        if scatter {
            let speed = self.random.double() * 0.5;
            motion = Vec3::new(-angle.sin() * speed, 0.2, angle.cos() * speed);
        }

        let item = self.let_go(id, eyes.raised(-0.3), motion, stack);
        if !scatter {
            self.ask_about_drop(id, item);
        }
    }

    pub fn let_go(&mut self, id: i32, spot: Vec3, motion: Vec3, stack: ItemStack) -> i32 {
        let dimension = self.players[&id].body.dimension;
        let item = self.drop_item(dimension, spot, motion, stack);
        let entity = self.entities.get_mut(&item).unwrap();
        entity.owner = Some(id);
        if let EntityKind::Item { pickup_delay, .. } = &mut entity.kind {
            *pickup_delay = 40;
        }

        item
    }

    pub fn ask_about_drop(&mut self, id: i32, item: i32) {
        if !refused!(self, "drop", id, item) {
            return;
        }

        let entity = self.entities.get_mut(&item).unwrap();
        entity.body.removed = true;
        let stack = entity.stack().cloned();
        let player = self.players.get_mut(&id).unwrap();
        stack.into_iter().for_each(|stack| {
            player.gain(stack);
        });
        self.resend_held(id);
    }

    fn pick_things_up(&mut self, id: i32) {
        let player = &self.players[&id];
        if player.is_spectator() {
            return;
        }

        let reach = player.body.aabb().grown(1.0, 0.5, 1.0);
        let dimension = player.body.dimension;
        let near: Vec<i32> = self
            .entities
            .values()
            .filter(|entity| {
                let loose = !matches!(entity.kind, EntityKind::Mob(_) | EntityKind::Thrown { .. });
                loose && entity.body.dimension == dimension && entity.body.aabb().intersects(&reach)
            })
            .map(|entity| entity.body.id)
            .collect();
        near.into_iter().for_each(|item| self.pick_up(id, item));
    }

    fn may_pick_up(&mut self, id: i32, item: i32) -> bool {
        let entity = &self.entities[&item];
        let stack = match &entity.kind {
            EntityKind::Item { stack, pickup_delay } if *pickup_delay <= 0 => stack.clone(),
            _ => return true,
        };
        let count = stack.count;
        let left = self.players[&id].inventory.clone().add(stack).map_or(0, |left| left.count);

        left == count || !refused!(self, "pickup", id, item, left)
    }

    fn pick_up(&mut self, id: i32, item: i32) {
        if self.wants("pickup") && !self.may_pick_up(id, item) {
            return;
        }

        let Game { players, entities, .. } = self;
        let (player, entity) = (players.get_mut(&id).unwrap(), entities.get_mut(&item).unwrap());
        if entity.body.removed {
            return;
        }

        let (mut found, mut gained) = (None, 0);
        let (sound, volume) = match &mut entity.kind {
            EntityKind::Item { stack, pickup_delay } if *pickup_delay <= 0 => {
                let before = stack.count;
                let left = player.gain(stack.clone());
                let count = left.as_ref().map_or(0, |left| left.count);
                if count == before {
                    return;
                }

                entity.body.removed = left.is_none();
                stack.count = count.max(1);
                found = Some((stack.id, before - count, entity.owner));
                ("random.pop", 0.2)
            }
            EntityKind::Orb { value, pickup_delay } if *pickup_delay <= 0 => {
                gained = *value;
                entity.body.removed = true;
                ("random.orb", 0.1)
            }
            EntityKind::Arrow(arrow) if arrow.stuck_in.is_some() && arrow.stuck_ticks >= 7 && arrow.can_pick_up => {
                if rules().early.arrows_know_their_archer && entity.owner != Some(id) {
                    return;
                }

                if player.gain(ItemStack::new(items::ARROW, 1, 0)).is_some() {
                    return;
                }

                entity.body.removed = true;
                ("random.pop", 0.2)
            }
            _ => return,
        };

        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let pitch = 1.4 + (self.random.float() - self.random.float()) * 0.7;
        self.send_viewers(item, false, wire().collect(item, id));
        self.sound(dimension, pos, sound, volume, pitch);
        if gained > 0 {
            let gained = fire!(self, "experience", id, gained).map_or(gained, |reply| reply.number());
            self.players.get_mut(&id).unwrap().add_experience(gained);
        }

        if let Some((item, count, owner)) = found {
            self.note_pickup(id, item, count, owner);
        }
    }

    fn sync_player(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let health = (player.shown_health(), player.food, player.saturation);
        let was_empty = player.shown_health.2 == 0.0;
        let unheard = rules().primal.armor_hides_death && health.0 <= 0.0;
        let differs = health.0 != player.shown_health.0 || health.1 != player.shown_health.1 || unheard;
        if differs || was_empty != (health.2 == 0.0) {
            player.shown_health = health;
            player.send(wire().health(health.0, health.1, health.2));
        }

        let experience = (player.progress, player.level, player.total_experience);
        if experience != player.shown_experience {
            let before = std::mem::replace(&mut player.shown_experience, experience).1;
            player.send(wire().experience(experience.0, experience.1, experience.2));
            if before >= 0 && before != experience.1 {
                fire!(self, "level", id, before, experience.1);
            }
        }

        let player = self.players.get_mut(&id).unwrap();
        let speed = (player.sprinting, player.living.level(effects::SPEED), player.living.level(effects::SLOWNESS));
        if speed != player.shown_speed {
            player.shown_speed = speed;
            let packet = player.speed_packet();
            self.send_viewers(id, true, packet);
        }
    }

    pub fn player_dies(&mut self, id: i32, damage: &Damage) {
        let message = self.death_message(id, damage);
        let keeps = self.level.rule("keepInventory") || self.players[&id].is_spectator();
        let end = self.plan_death(id, message, keeps);
        let told = self.level.rule("showDeathMessages") && !rules().olden.deaths_go_unsaid;
        let shown = end.message.as_ref().filter(|_| told);
        shown.into_iter().for_each(|message| self.tell_death(id, message));
        self.score_death(id, damage);
        self.send_viewers(id, false, wire().status(id, 3));
        self.voice(id, "die");
        self.release_riders(id);
        self.close_window(id, true);
        let player = self.players.get_mut(&id).unwrap();
        player.living.health = 0.0;
        player.using = None;
        player.digging = None;
        player.chipping = Chipping::default();
        let (dimension, pos) = (player.body.dimension, player.body.pos);
        if !end.keeps_level {
            (player.level, player.progress, player.total_experience) = (end.level, 0.0, 0);
            player.add_experience(end.progress);
        }

        if !end.keeps_items {
            player.inventory.clear();
        }

        end.drops.into_iter().for_each(|stack| self.toss(id, stack, true));
        self.drop_experience(dimension, pos, end.experience);
    }

    fn plan_death(&mut self, id: i32, message: String, keeps: bool) -> Death {
        let player = &self.players[&id];
        let (drops, experience) = match keeps {
            true => (Vec::new(), 0),
            false => (player.inventory.clone().clear(), (player.level * 7).min(100)),
        };
        let reply = fire!(self, "player_death", id, items_tag(&drops), experience, message.as_str(), keeps);
        let Some(reply) = reply.as_ref().and_then(Tag::as_compound) else {
            return Death {
                drops,
                experience,
                message: Some(message),
                keeps_items: keeps,
                keeps_level: keeps,
                level: 0,
                progress: 0,
            };
        };

        let number = |name: &str| reply.int_or(name, 0) as i32;
        Death {
            drops: reply.list("drops").iter().filter_map(read_item).collect(),
            experience: number("experience"),
            message: reply.string("message").filter(|message| !message.is_empty()).map(str::to_string),
            keeps_items: number("keep_items") != 0,
            keeps_level: number("keep_level") != 0,
            level: number("level"),
            progress: number("new_experience"),
        }
    }

    fn death_message(&self, id: i32, damage: &Damage) -> String {
        let name = self.styled_name(id);
        let detailed = rules().handling.deaths_tell_more;
        let earlier = self.players[&id].living.attacker.filter(|_| detailed);
        let attacker = damage.attacker.or(earlier).filter(|attacker| *attacker != id);
        let weapon = attacker.and_then(|attacker| self.players.get(&attacker));
        let weapon =
            weapon.filter(|_| detailed).and_then(|player| player.inventory.held_item().as_ref()?.display_name());
        let attacker = attacker.and_then(|attacker| match self.players.contains_key(&attacker) {
            true => Some(self.styled_name(attacker)),
            false => self.entity_name(attacker),
        });
        let alone = match damage.cause {
            Cause::Attack | Cause::Kill | Cause::Generic => "died",
            Cause::Arrow => "was shot",
            Cause::Thrown => "was pummeled",
            Cause::Fireball => "was fireballed",
            Cause::Thorns => "was killed by thorns",
            Cause::Explosion => "blew up",
            Cause::Fall if detailed && self.players[&id].living.last_damage > 5.0 => "fell from a high place",
            Cause::Fall | Cause::Pearl => "hit the ground too hard",
            Cause::Fire => "went up in flames",
            Cause::Burning => "burned to death",
            Cause::Lava => "tried to swim in lava",
            Cause::Drowning => "drowned",
            Cause::Suffocation => "suffocated in a wall",
            Cause::Starving => "starved to death",
            Cause::Void => "fell out of the world",
            Cause::Cactus => "was pricked to death",
            Cause::Magic | Cause::Poison => "was killed by magic",
            Cause::Wither => "withered away",
            Cause::Lightning => "was struck by lightning",
            Cause::Squashed => "was squashed by a falling block",
        };
        let Some(attacker) = attacker else {
            return format!("{name} {alone}");
        };

        let shared = match damage.cause {
            Cause::Attack => "was slain by",
            Cause::Arrow => "was shot by",
            Cause::Thrown => "was pummeled by",
            Cause::Fireball => "was fireballed by",
            Cause::Explosion if detailed => "was blown up by",
            Cause::Thorns => "was killed trying to hurt",
            Cause::Magic if detailed => "was killed by magic from",
            Cause::Magic => "was killed by",
            Cause::Void => "was knocked into the void by",
            Cause::Fall => "was doomed to fall by",
            _ if !detailed => return format!("{name} {alone}"),
            _ => return format!("{name} {alone} whilst fighting {attacker}"),
        };

        match weapon.filter(|_| matches!(damage.cause, Cause::Attack | Cause::Arrow)) {
            Some(weapon) => format!("{name} {shared} {attacker} using [{weapon}]"),
            None => format!("{name} {shared} {attacker}"),
        }
    }

    fn tell_death(&self, id: i32, message: &str) {
        let team = self.board(super::scores::MAIN).team_of(self.players[&id].name());
        let rule = team.map_or("always", |(_, team)| team.deaths.as_str());
        log::info(message);
        let packet = wire().chat(message);
        for player in self.players.values() {
            let mate = player.id() == id || self.same_team(player.id(), id);
            let hears = match rule {
                "never" => false,
                "hideForOtherTeams" => mate,
                "hideForOwnTeam" => !mate,
                _ => true,
            };
            if hears {
                player.send(packet.clone());
            }
        }
    }

    pub fn entity_name(&self, id: i32) -> Option<String> {
        if let Some(player) = self.players.get(&id) {
            return Some(player.name().to_string());
        }

        let mob = self.entities.get(&id)?.mob()?;
        let name = self.entities[&id].body.name.clone().filter(|_| rules().handling.names_are_shown);

        Some(name.unwrap_or_else(|| mob.info().name.to_string()))
    }

    pub fn respawn(&mut self, id: i32) {
        if self.players[&id].is_alive() {
            return;
        }

        self.forget_viewers(id);
        self.remove_effect(id, effects::HEALTH_BOOST);
        let bed = self.players[&id].bed;
        let had_bed = bed.is_some();
        let bed = bed.and_then(|bed| self.bed_exit(bed));
        let home = player_home(&self.players[&id]);
        let spot = bed.or(home).unwrap_or_else(|| self.landing_spot());
        let (difficulty, level_type, seed) = (self.difficulty, self.level_type(), self.level.seed);
        let place = Place {
            dimension: Dimension::Overworld,
            pos: spot,
            yaw: 0.0,
            pitch: 0.0,
        };
        let chosen = fire!(self, "respawn", id, place, bed.is_some()).and_then(|reply| reply.as_place());
        let place = chosen.unwrap_or(place);
        let from = self.players[&id].body.dimension;
        let player = self.players.get_mut(&id).unwrap();
        if had_bed && bed.is_none() {
            player.bed = None;
            player.tell("Your home bed was missing or obstructed");
        }

        if self.config.hardcore {
            player.mode = GameMode::Spectator;
        }

        let immunity = player.living.immunity;
        player.living = super::entity::Living::new(player.living.max_health);
        player.living.immunity = immunity;
        player.food = 20;
        player.saturation = 5.0;
        player.exhaustion = 0.0;
        player.body.fire = 0;
        player.body.motion = Vec3::ZERO;
        player.body.fall_distance = 0.0;
        player.body.dimension = place.dimension;
        (player.body.pos, player.body.yaw, player.body.pitch) = (place.pos, place.yaw, place.pitch);
        player.sprinting = false;
        player.sneaking = false;
        player.flying = false;
        player.invulnerable = rules().primal.safe_ticks;
        player.shown_speed = (false, 0, 0);
        let dimension = place.dimension.id();
        if from == place.dimension && dimension != 0 {
            player.send(wire().respawn(0, difficulty, player.mode.id(), level_type, seed));
        }

        player.send(wire().respawn(dimension, difficulty, player.mode.id(), level_type, seed));
        player.send_abilities();
        player.send(wire().held_slot(player.inventory.held));
        self.settle(id);
        if from != place.dimension {
            fire!(self, "changed_world", id, from.id());
        }
    }

    fn touch_blocks(&mut self, id: i32) {
        let body = self.body(id).unwrap();
        let area = body.touched();
        let world = self.world(body.dimension);
        let touches = |id: u16| area.blocks().any(|pos| world.block(pos).id() == id);
        let (pricked, webbed) = (touches(blocks::CACTUS), touches(blocks::WEB));
        if pricked {
            self.hurt(id, Damage::plain(Cause::Cactus, 1.0));
        }

        if webbed {
            self.body_mut(id).unwrap().fall_distance = 0.0;
        }

        if !self.players[&id].is_spectator() {
            self.press_plates_under(id);
        }

        self.tick_portal(id);
    }

    pub fn set_mode(&mut self, id: i32, mode: GameMode) {
        if self.players[&id].mode != mode && refused!(self, "mode", id, mode.id()) {
            return;
        }

        let player = self.players.get_mut(&id).unwrap();
        player.mode = mode;
        player.custom.may_fly = None;
        player.flying = mode == GameMode::Spectator || player.flying && mode == GameMode::Creative;
        player.body.fall_distance = 0.0;
        player.body.fire = match mode.is_vulnerable() {
            true => player.body.fire,
            false => 0,
        };
        player.send(wire().game_state(3, mode.id() as f32));
        player.send_abilities();
        let uuid = player.profile.uuid;
        self.send_all(wire().list_mode(uuid, mode.id()));
    }
}

fn player_home(player: &Player) -> Option<Vec3> {
    player.home.map(|home| home.middle())
}
