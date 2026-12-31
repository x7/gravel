use super::Game;
use super::entity::EntityKind;
use super::fight::Strike;
use super::inventory::{ARMOR as ARMOR_SLOTS, wear_of};
use super::mob::MobKind;
use super::movement::{in_water, on_ladder};
use super::player::Player;
use super::plugins::wire::{Spot, Value, items_tag, read_item};
use crate::data::effects;
use crate::data::items;
use crate::fire;
use crate::item::ItemStack;
use crate::nbt::Tag;
use crate::net::packets;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::level::double_list;
use crate::world::position::{BlockPos, Vec3};

const BASE: usize = 0;
const BLOCKING: usize = 2;
const ARMOR: usize = 3;
const RESISTANCE: usize = 4;
const MAGIC: usize = 5;
const ABSORPTION: usize = 6;

pub mod enchant {
    pub const PROTECTION: i16 = 0;
    pub const FIRE_PROTECTION: i16 = 1;
    pub const FEATHER_FALLING: i16 = 2;
    pub const BLAST_PROTECTION: i16 = 3;
    pub const PROJECTILE_PROTECTION: i16 = 4;
    pub const RESPIRATION: i16 = 5;
    pub const AQUA_AFFINITY: i16 = 6;
    pub const THORNS: i16 = 7;
    pub const LUCK_OF_THE_SEA: i16 = 61;
    pub const LURE: i16 = 62;
    pub const SHARPNESS: i16 = 16;
    pub const SMITE: i16 = 17;
    pub const BANE: i16 = 18;
    pub const KNOCKBACK: i16 = 19;
    pub const FIRE_ASPECT: i16 = 20;
    pub const LOOTING: i16 = 21;
    pub const EFFICIENCY: i16 = 32;
    pub const SILK_TOUCH: i16 = 33;
    pub const FORTUNE: i16 = 35;
    pub const POWER: i16 = 48;
    pub const PUNCH: i16 = 49;
    pub const FLAME: i16 = 50;
    pub const INFINITY: i16 = 51;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    Attack,
    Arrow,
    Thrown,
    Fireball,
    Thorns,
    Explosion,
    Fall,
    Fire,
    Burning,
    Lava,
    Drowning,
    Suffocation,
    Starving,
    Void,
    Cactus,
    Magic,
    Poison,
    Wither,
    Lightning,
    Pearl,
    Squashed,
    Kill,
    Generic,
}

#[derive(Clone, Copy)]
pub struct Damage {
    pub cause: Cause,
    pub amount: f32,
    pub attacker: Option<i32>,
    pub by: Option<i32>,
    pub from: Option<Vec3>,
}

impl Damage {
    pub fn plain(cause: Cause, amount: f32) -> Self {
        Damage {
            cause,
            amount,
            attacker: None,
            by: None,
            from: None,
        }
    }
}

impl Cause {
    fn ignores_armor(self) -> bool {
        matches!(
            self,
            Cause::Fall
                | Cause::Burning
                | Cause::Drowning
                | Cause::Suffocation
                | Cause::Starving
                | Cause::Void
                | Cause::Magic
                | Cause::Poison
                | Cause::Wither
                | Cause::Pearl
                | Cause::Kill
                | Cause::Generic
        )
    }

    pub fn event_name(self, by: Option<i32>) -> &'static str {
        match self {
            Cause::Attack => "ENTITY_ATTACK",
            Cause::Arrow | Cause::Thrown | Cause::Fireball => "PROJECTILE",
            Cause::Thorns => "THORNS",
            Cause::Explosion if by.is_none() => "BLOCK_EXPLOSION",
            Cause::Explosion => "ENTITY_EXPLOSION",
            Cause::Fall | Cause::Pearl => "FALL",
            Cause::Fire => "FIRE",
            Cause::Burning => "FIRE_TICK",
            Cause::Lava => "LAVA",
            Cause::Drowning => "DROWNING",
            Cause::Suffocation => "SUFFOCATION",
            Cause::Starving => "STARVATION",
            Cause::Void | Cause::Kill => "VOID",
            Cause::Cactus => "CONTACT",
            Cause::Magic => "MAGIC",
            Cause::Poison => "POISON",
            Cause::Wither => "WITHER",
            Cause::Lightning => "LIGHTNING",
            Cause::Squashed => "FALLING_BLOCK",
            Cause::Generic => "CUSTOM",
        }
    }

    fn is_fire(self) -> bool {
        matches!(self, Cause::Fire | Cause::Burning | Cause::Lava | Cause::Fireball)
    }

    fn is_projectile(self) -> bool {
        matches!(self, Cause::Arrow | Cause::Thrown | Cause::Fireball)
    }

    fn is_absolute(self) -> bool {
        matches!(self, Cause::Void | Cause::Kill)
    }

    fn protection(self, enchantment: i16, level: i32) -> i32 {
        if self.is_absolute() || self == Cause::Starving {
            return 0;
        }

        let shields = &rules().fight.protection;
        let shield = match enchantment {
            enchant::PROTECTION => shields.general,
            enchant::FIRE_PROTECTION if self.is_fire() => shields.fire,
            enchant::FEATHER_FALLING if matches!(self, Cause::Fall | Cause::Pearl) => shields.fall,
            enchant::BLAST_PROTECTION if self == Cause::Explosion => shields.blast,
            enchant::PROJECTILE_PROTECTION if self.is_projectile() => shields.projectile,
            _ => return 0,
        };

        shield.points(level)
    }
}

impl Game {
    pub fn attack(&mut self, id: i32, target: i32) {
        let undead = self.entities.get(&target).and_then(|entity| entity.mob());
        let bonus = undead.map_or(0, |mob| mob.is_undead() as u8 | (mob.is_arthropod() as u8) << 1);
        let player = &self.players[&id];
        let world = self.world(player.body.dimension);
        let weapon = player.inventory.held_item().clone();
        let level = |enchantment: i16| weapon.as_ref().map_or(0, |stack| stack.enchantment(enchantment)) as i32;
        let critical = player.body.fall_distance > 0.0
            && !player.body.on_ground
            && !on_ladder(world, &player.body)
            && !in_water(world, &player.body)
            && player.living.effect(effects::BLINDNESS).is_none();
        let strike = Strike {
            weapon: items::attack_damage(player.inventory.held_id()),
            strength: player.living.level(effects::STRENGTH),
            weakness: player.living.level(effects::WEAKNESS),
            sharpness: level(enchant::SHARPNESS),
            fitting: (bonus & 1) as i32 * level(enchant::SMITE) + (bonus >> 1) as i32 * level(enchant::BANE),
            critical,
        };
        let (from, yaw, sprinting) = (player.body.pos, player.body.yaw, player.sprinting);
        let knockback = level(enchant::KNOCKBACK) + sprinting as i32;
        let fire = level(enchant::FIRE_ASPECT);
        let before = self.body(target).map_or(Vec3::ZERO, |body| body.motion);
        let (damage, extra) = (rules().fight.strike)(&strike, &mut self.random);
        if damage <= 0.0 && extra <= 0.0 {
            return;
        }

        let hit = self.hurt(
            target,
            Damage {
                cause: Cause::Attack,
                amount: damage + extra,
                attacker: Some(id),
                by: None,
                from: Some(from),
            },
        );
        if !hit {
            return;
        }

        if knockback > 0 {
            self.push(target, yaw, knockback as f64 * 0.5);
            let player = self.players.get_mut(&id).unwrap();
            player.body.motion.x *= 0.6;
            player.body.motion.z *= 0.6;
            player.sprinting = false;
        }

        self.send_player_knockback(target, before);
        if critical {
            self.send_viewers(target, true, wire().animation(target, packets::CRITICAL));
        }

        if extra > 0.0 {
            self.send_viewers(target, true, wire().animation(target, packets::MAGIC_CRITICAL));
        }

        if fire > 0 {
            self.ignite(target, fire * 80, Some(id));
        }

        self.rally_pets(id, target);
        self.finish_attack(id, target, damage + extra);
    }

    fn finish_attack(&mut self, id: i32, target: i32, damage: f32) {
        let weapon = self.players[&id].inventory.held_id();
        self.count_stat(id, "stat.damageDealt", (damage * 10.0).round() as i32);
        if items::tool(weapon).is_some() {
            self.count_item(id, "useItem", weapon, 1);
        }

        if damage >= 18.0 {
            self.award(id, "overkill");
        }

        self.thorns(target, id);
        let is_living = self.living(target).is_some();
        let player = self.players.get_mut(&id).unwrap();
        player.exhaust(0.3);
        let wear = match items::tool(player.inventory.held_id()) {
            Some((items::ToolKind::Sword, _)) => 1,
            Some((items::ToolKind::Hoe, _)) | None => 0,
            Some(_) => 2,
        };
        if player.mode.is_vulnerable() && is_living && damage > 0.0 {
            self.wear_held(id, wear);
        }
    }

    pub fn wear_held(&mut self, id: i32, amount: i16) {
        let player = &self.players[&id];
        let (item, slot) = (player.inventory.held_id(), player.inventory.held);
        if player.is_creative() || !self.wear_slot(id, slot, amount) {
            return;
        }

        let player = &self.players[&id];
        let (dimension, pos) = (player.body.dimension, player.body.pos);
        self.sound(dimension, pos, "random.break", 0.8, 1.0);
        self.count_item(id, "breakItem", item, 1);
    }

    pub fn push(&mut self, target: i32, yaw: f32, strength: f64) {
        let yaw = (yaw as f64).to_radians();
        if let Some(body) = self.body_mut(target) {
            body.motion += Vec3::new(-yaw.sin() * strength, 0.1, yaw.cos() * strength);
            body.push_motion = true;
        }
    }

    pub fn send_player_knockback(&mut self, target: i32, before: Vec3) {
        let Some(player) = self.players.get_mut(&target) else {
            return;
        };

        let motion = player.body.motion;
        let reply = fire!(self, "velocity", target, motion);
        let player = self.players.get_mut(&target).unwrap();
        player.body.motion = before;
        if !reply.as_ref().is_some_and(Tag::is_refusal) {
            player.send(wire().velocity(target, reply.and_then(|reply| reply.as_vec()).unwrap_or(motion)));
        }
    }

    fn knock_back(&mut self, target: i32, from: Vec3) {
        let Some(pos) = self.body(target).map(|body| body.pos) else {
            return;
        };

        let mut away = Vec3::new(from.x - pos.x, 0.0, from.z - pos.z);
        while away.x * away.x + away.z * away.z < 1.0e-4 {
            let mut nudge = || (self.random.double() - self.random.double()) * 0.01;
            away = Vec3::new(nudge(), 0.0, nudge());
        }

        let distance = away.horizontal();
        let body = self.body_mut(target).unwrap();
        body.motion = Vec3::new(
            body.motion.x / 2.0 - away.x / distance * 0.4,
            (body.motion.y / 2.0 + 0.4).min(0.4),
            body.motion.z / 2.0 - away.z / distance * 0.4,
        );
        body.push_motion = true;
    }

    fn is_protected(&self, target: i32, damage: &Damage) -> bool {
        let Some(player) = self.players.get(&target) else {
            let mob = self.entities.get(&target).is_some_and(|entity| entity.body.invulnerable);
            return self.living(target).is_none() || mob && !damage.cause.is_absolute();
        };

        if damage.cause.is_absolute() {
            return false;
        }

        let by_player = damage.attacker.is_some_and(|attacker| self.players.contains_key(&attacker));

        !player.mode.is_vulnerable()
            || player.invulnerable > 0
            || by_player && damage.attacker != Some(target) && self.spares_player(damage.attacker.unwrap(), target)
    }

    fn spares_player(&self, attacker: i32, target: i32) -> bool {
        !self.config.pvp || self.spares(attacker, target)
    }

    fn shrugs_off(&mut self, target: i32, damage: &Damage) -> bool {
        let Some(mob) = self.entities.get(&target).and_then(|entity| entity.mob()) else {
            return false;
        };

        let living = self.living(target).unwrap();
        let wounded = living.health <= living.max_health / 2.0;
        let absolute = damage.cause.is_absolute();
        match mob.kind {
            _ if absolute => false,
            _ if damage.cause.is_fire() && mob.is_fireproof() => true,
            MobKind::Dragon => damage.attacker.is_none() && damage.cause != Cause::Explosion,
            MobKind::Wither => {
                let from_undead = damage
                    .attacker
                    .and_then(|attacker| self.entities.get(&attacker)?.mob())
                    .is_some_and(|mob| mob.is_undead());
                let shielded = wounded && damage.cause == Cause::Arrow;
                mob.timer > 0 || from_undead || shielded || damage.cause == Cause::Drowning
            }
            MobKind::Enderman if damage.cause.is_projectile() => {
                self.teleport_away(target, 32.0);
                true
            }
            _ => false,
        }
    }

    fn scaled(&self, target: i32, damage: &Damage) -> f32 {
        let by_mob = damage
            .attacker
            .is_some_and(|attacker| self.entities.get(&attacker).is_some_and(|entity| entity.mob().is_some()));
        let dragon = self
            .entities
            .get(&target)
            .and_then(|entity| entity.mob())
            .is_some_and(|mob| mob.kind == MobKind::Dragon);
        if dragon && self.struck_part != 1 && damage.cause == Cause::Attack {
            return damage.amount / 4.0 + 1.0;
        }

        if !by_mob || !self.players.contains_key(&target) {
            return damage.amount;
        }

        match self.difficulty {
            0 => 0.0,
            1 => (damage.amount / 2.0 + 1.0).min(damage.amount),
            3 => damage.amount * 1.5,
            _ => damage.amount,
        }
    }

    pub fn hurt(&mut self, target: i32, damage: Damage) -> bool {
        if self.entities.get(&target).is_some_and(|entity| entity.is_object()) {
            return self.strike(target, &damage);
        }

        if self.is_protected(target, &damage) || self.shrugs_off(target, &damage) {
            return false;
        }

        let amount = match rules().fight.whole_hearts {
            true => self.scaled(target, &damage).floor(),
            false => self.scaled(target, &damage),
        };
        let living = self.living_mut(target).unwrap();
        let immune = damage.cause.is_fire() && living.effect(effects::FIRE_RESISTANCE).is_some();
        if living.is_dead() || immune {
            return false;
        }

        let shielded = living.resistant > living.immunity / 2;
        if shielded && amount <= living.last_damage {
            return false;
        }

        let dealt = match shielded {
            true => amount - living.last_damage,
            false => amount,
        };
        let Some(parts) = self.weigh(target, &damage, dealt) else {
            return false;
        };

        let living = self.living_mut(target).unwrap();
        living.last_damage = amount;
        if !shielded {
            living.resistant = living.immunity;
        }

        if damage.attacker.is_some() {
            living.attacker = damage.attacker;
            living.attacked_ago = 0;
        }

        self.wake_up(target);
        self.apply_damage(target, damage.cause, &parts);
        if !shielded {
            self.show_hurt(target, &damage);
        }

        if self.living(target).is_some_and(|living| living.is_dead()) {
            self.die(target, &damage);
        }

        self.provoke(target, damage.attacker);
        self.answer_hit(target, &damage);

        true
    }

    fn answer_hit(&mut self, target: i32, damage: &Damage) {
        if let Some(attacker) = damage.attacker.filter(|_| self.players.contains_key(&target)) {
            self.rally_pets(target, attacker);
        }

        let Some(kind) = self.entities.get(&target).and_then(|entity| entity.mob()).map(|mob| mob.kind) else {
            return;
        };

        match kind {
            MobKind::Enderman if damage.cause == Cause::Attack && self.random.below(3) == 0 => {
                self.teleport_away(target, 32.0);
            }
            MobKind::Wither => self.mob_of(target).phase = 20,
            MobKind::Guardian if damage.cause == Cause::Attack && self.mob_of(target).phase == 0 => {
                if let Some(attacker) = damage.attacker {
                    self.hurt(attacker, Damage::plain(Cause::Thorns, 2.0));
                }
            }
            _ => {}
        }
    }

    fn show_hurt(&mut self, target: i32, damage: &Damage) {
        self.send_viewers(target, true, wire().status(target, 2));
        let before = self.body(target).unwrap().motion;
        if let Some(from) = damage.from.filter(|_| damage.cause != Cause::Explosion) {
            self.knock_back(target, from);
        }

        let by_player = damage.attacker.is_some_and(|attacker| self.players.contains_key(&attacker));
        let sent_later = by_player && damage.cause == Cause::Attack || damage.cause == Cause::Explosion;
        if damage.from.is_some() && !sent_later {
            self.send_player_knockback(target, before);
        }

        if self.living(target).unwrap().is_dead() {
            return;
        }

        self.voice(target, "hurt");
    }

    pub fn voice(&mut self, target: i32, kind: &str) {
        let pitch = 1.0 + (self.random.float() - self.random.float()) * 0.2;
        let body = self.body(target).unwrap();
        let (dimension, pos) = (body.dimension, body.pos);
        if body.silent {
            return;
        }

        let name = match self.entities.get(&target).and_then(|entity| entity.mob()) {
            None => format!("game.player.{kind}"),
            Some(mob) => mob_sound(mob.kind, mob.info().sound, kind),
        };

        self.sound(dimension, pos, &name, 1.0, pitch);
    }

    fn weigh(&mut self, target: i32, damage: &Damage, amount: f32) -> Option<[f32; 7]> {
        let parts = self.damage_parts(target, damage.cause, amount);
        if !self.wants("hurt") {
            return Some(parts);
        }

        let by = damage.by.or(damage.attacker);
        let block = None::<Spot>;
        let name = damage.cause.event_name(by);
        let reply = fire!(self, "hurt", target, name, double_list(&parts.map(f64::from)), by, block)?;
        let changed: Vec<f32> = reply.as_list().iter().filter_map(Tag::as_f64).map(|part| part as f32).collect();
        let gone = self.living(target).is_none_or(|living| living.is_dead());

        changed.try_into().ok().filter(|_| !gone)
    }

    fn lessen(&mut self, target: i32, amount: f32, kept: i32) -> f32 {
        const WHOLE: i32 = 25;

        if !rules().fight.whole_hearts || kept == WHOLE {
            return amount * (kept as f32 / WHOLE as f32);
        }

        let living = self.living_mut(target).unwrap();
        let shares = amount as i32 * kept + living.unpaid;
        living.unpaid = shares % WHOLE;

        (shares / WHOLE) as f32
    }

    fn damage_parts(&mut self, target: i32, cause: Cause, amount: f32) -> [f32; 7] {
        let player = self.players.get(&target);
        let points = match player {
            Some(player) => player.inventory.armor_points(),
            None => self.entities[&target].mob().map_or(0, |mob| mob.armor_points()),
        };
        let pierces = cause.ignores_armor();
        let blocks = !pierces && amount > 0.0 && player.is_some_and(Player::is_blocking);
        let blocked = match blocks {
            true if rules().fight.whole_hearts => ((1.0 + amount) * 0.5).floor(),
            true => (1.0 + amount) * 0.5,
            false => amount,
        };
        let armored = self.lessen(target, blocked, [25 - points, 25][pierces as usize]);
        let living = self.living(target).unwrap();
        let (resistance, absorption) = (living.level(effects::RESISTANCE), living.absorption);
        let resistance = [resistance, 0][cause.is_absolute() as usize].clamp(0, 5);
        let resisted = self.lessen(target, armored, 25 - resistance * 5);
        let kept = 25 - self.enchanted_protection(target, cause);
        let enchanted = self.lessen(target, resisted, kept);

        let mut parts = [0.0; 7];
        parts[BASE] = amount;
        parts[BLOCKING] = blocked - amount;
        parts[ARMOR] = armored - blocked;
        parts[RESISTANCE] = resisted - armored;
        parts[MAGIC] = enchanted - resisted;
        parts[ABSORPTION] = -absorption.min(enchanted);

        parts
    }

    fn apply_damage(&mut self, target: i32, cause: Cause, parts: &[f32; 7]) {
        let worn = parts[..=BLOCKING].iter().sum();
        if !cause.ignores_armor() && worn > 0.0 {
            self.wear_armor(target, worn);
        }

        let absorbed = -parts[ABSORPTION];
        let left = parts.iter().sum::<f32>().max(0.0);
        self.count_stat(target, "stat.damageTaken", ((left + absorbed) * 10.0).round() as i32);
        let living = self.living_mut(target).unwrap();
        living.absorption = (living.absorption - absorbed).max(0.0);
        living.health -= left;
        let tiring = !matches!(cause, Cause::Starving | Cause::Void | Cause::Fall | Cause::Burning | Cause::Drowning);
        if let Some(player) = self.players.get_mut(&target).filter(|_| tiring && left + absorbed > 0.0) {
            player.exhaust(0.3);
        }
    }

    fn wear_armor(&mut self, target: i32, amount: f32) {
        if !self.players.contains_key(&target) {
            return;
        }

        let wear = ((amount / 4.0) as i16).max(1);
        for slot in ARMOR_SLOTS..ARMOR_SLOTS + 4 {
            let stack = self.players[&target].inventory.slots[slot].as_ref();
            if stack.is_some_and(|stack| items::armor(stack.id).is_some()) {
                self.wear_slot(target, slot, wear);
            }
        }
    }

    fn wear_slot(&mut self, id: i32, slot: usize, amount: i16) -> bool {
        let stack = &self.players[&id].inventory.slots[slot];
        let worn = stack.as_ref().map_or(0, |stack| wear_of(stack, amount, &mut self.random));
        let reply = match worn > 0 {
            true => fire!(self, "item_damage", id, stack, worn as i32),
            false => return false,
        };
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return false;
        }

        let worn = reply.map_or(worn, |reply| reply.number() as i16);
        let Some(stack) = &mut self.players.get_mut(&id).unwrap().inventory.slots[slot] else {
            return false;
        };

        stack.damage += worn;
        if stack.damage <= items::durability(stack.id) {
            return false;
        }

        let broken = stack.clone();
        fire!(self, "item_break", id, &broken);
        self.players.get_mut(&id).unwrap().inventory.slots[slot] = None;

        true
    }

    fn enchanted_protection(&mut self, target: i32, cause: Cause) -> i32 {
        let Some(player) = self.players.get(&target) else {
            return 0;
        };

        let worn = player.inventory.armor().iter().flatten().flat_map(|stack| stack.enchantments());
        let total: i32 = worn.map(|(id, level)| cause.protection(id, level as i32)).sum();
        let total = total.min(25);
        let factor = (total + 1) / 2 + self.random.below(total / 2 + 1);

        factor.min(20)
    }

    fn thorns(&mut self, wearer: i32, attacker: i32) {
        let Some(player) = self.players.get(&wearer) else {
            return;
        };

        let levels = player.inventory.armor().iter().flatten().map(|stack| stack.enchantment(enchant::THORNS));
        let level = levels.max().unwrap_or(0) as f32;
        if self.random.float() >= 0.15 * level {
            return;
        }

        let amount = 1.0 + self.random.below(4) as f32;
        let from = player.body.pos;
        self.hurt(
            attacker,
            Damage {
                cause: Cause::Thorns,
                amount,
                attacker: Some(wearer),
                by: None,
                from: Some(from),
            },
        );
    }

    pub fn worn_level(&self, id: i32, enchantment: i16) -> i32 {
        let Some(player) = self.players.get(&id).filter(|_| rules().fight.armor_perks) else {
            return 0;
        };
        let levels = player.inventory.armor().iter().flatten().map(|stack| stack.enchantment(enchantment));

        levels.max().unwrap_or(0) as i32
    }

    pub fn ignite(&mut self, target: i32, ticks: i32, by: Option<i32>) {
        let fireproof = self.players.get(&target).is_some_and(|player| !player.mode.is_vulnerable());
        let cold = self.body(target).is_some_and(|body| body.fire <= 0) && !fireproof;
        let reply = match cold {
            true => fire!(self, "combust", target, ticks / 20, by, None::<Spot>),
            false => None,
        };
        let ticks = reply.map_or(ticks, |reply| reply.number() * 20);
        let quenched = self.worn_level(target, enchant::FIRE_PROTECTION) as f32 * 0.15 * ticks as f32;
        let ticks = ticks - quenched.floor() as i32;
        if ticks <= 0 {
            return;
        }

        if let Some(body) = self.body_mut(target).filter(|_| !fireproof) {
            body.fire = body.fire.max(ticks);
        }
    }

    pub fn fall_damage(&mut self, target: i32, distance: f32) {
        let boost = self.living(target).map_or(0, |living| living.level(effects::JUMP_BOOST));
        let flies = self.entities.get(&target).and_then(|entity| entity.mob()).is_some_and(|mob| {
            let light = matches!(
                mob.kind,
                MobKind::Chicken | MobKind::Blaze | MobKind::IronGolem | MobKind::SnowMan | MobKind::Ocelot
            );
            light || mob.is_slime()
        });
        let amount = (distance - 3.0 - boost as f32).ceil();
        if amount <= 0.0 || flies {
            return;
        }

        let name = ["game.neutral.hurt.fall.small", "game.neutral.hurt.fall.big"][(amount > 4.0) as usize];
        let body = self.body(target).unwrap();
        self.sound(body.dimension, body.pos, name, 1.0, 1.0);
        self.hurt(target, Damage::plain(Cause::Fall, amount));
    }

    pub fn set_health(&mut self, id: i32, health: f32) -> Value {
        let living = self.living_mut(id)?;
        if living.is_dead() {
            return None;
        }

        living.health = health.clamp(0.0, living.max_health);
        if living.is_dead() {
            self.die(id, &Damage::plain(Cause::Generic, health));
        }

        None
    }

    pub fn set_max_health(&mut self, id: i32, health: Option<f32>) -> Value {
        let usual = self.entities.get(&id).and_then(|entity| entity.mob()).map_or(20.0, |mob| mob.max_health());
        let living = self.living_mut(id)?;
        living.max_health = health.unwrap_or(usual).max(1.0);
        living.health = living.health.min(living.max_health);
        if let Some(player) = self.players.get_mut(&id) {
            player.shown_speed = (false, -1, -1);
        }

        None
    }

    fn die(&mut self, target: i32, damage: &Damage) {
        if self.players.contains_key(&target) {
            return self.player_dies(target, damage);
        }

        self.mob_dies(target, damage);
    }

    fn mob_dies(&mut self, target: i32, damage: &Damage) {
        self.voice(target, "death");
        self.send_viewers(target, false, wire().status(target, 3));
        let killer = damage.attacker.and_then(|attacker| self.players.get(&attacker));
        let looting = killer.and_then(|player| player.inventory.held_item().as_ref());
        let looting = looting.map_or(0, |stack| stack.enchantment(enchant::LOOTING)) as i32;
        let recently = self.living(target).unwrap().attacker.is_some_and(|id| self.players.contains_key(&id));
        let entity = self.entities.get_mut(&target).unwrap();
        let burning = entity.body.fire > 0;
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let EntityKind::Mob(mob) = &mut entity.kind else {
            return;
        };

        let skinned = mob.kind == MobKind::Dragon;
        let drops = mob.drops(looting, burning, &mut self.random);
        let experience = mob.experience(&mut self.random);
        let (kind, size) = (mob.kind, mob.size);
        let (drops, experience) = match self.level.rule("doMobLoot") {
            true => (drops, [0, experience][(recently && !skinned) as usize]),
            false => (Vec::new(), 0),
        };
        let reply = fire!(self, "death", target, items_tag(&drops), experience);
        let (drops, experience) = match reply.as_ref().and_then(Tag::as_compound) {
            Some(reply) => {
                (reply.list("drops").iter().filter_map(read_item).collect(), reply.int_or("experience", 0) as i32)
            }
            None => (drops, experience),
        };
        let motion = Vec3::new(0.0, 0.2, 0.0);
        drops.into_iter().for_each(|stack| {
            self.drop_item(dimension, pos.raised(0.2), motion, stack);
        });
        self.drop_experience(dimension, pos, experience);

        if matches!(kind, MobKind::Slime | MobKind::MagmaCube) && size > 1 {
            self.split_slime(target, dimension, pos, kind, size / 2);
        }

        let slayer = damage
            .attacker
            .and_then(|attacker| self.entities.get(&attacker)?.mob())
            .map(|mob| (mob.kind, mob.variant));
        match (kind, slayer) {
            (MobKind::Villager, Some((MobKind::Zombie, _))) => self.infect(target),
            (_, Some((MobKind::Creeper, 1))) if rules().charged_creepers_behead => self.drop_head(dimension, pos, kind),
            (MobKind::Creeper, Some((MobKind::Skeleton, _))) => {
                let records = items::RECORDS.filter(|record| items::exists(*record)).count();
                let record = items::RECORDS.start() + self.random.below(records as i32) as i16;
                self.scatter_item(dimension, BlockPos::containing(pos), ItemStack::new(record, 1, 0));
            }
            _ => {}
        }

        self.release_riders(target);
        self.count_kill(target, damage.attacker, kind);
    }

    fn drop_head(&mut self, dimension: Dimension, pos: Vec3, kind: MobKind) {
        let head = match kind {
            MobKind::Skeleton => 0,
            MobKind::Zombie => 2,
            MobKind::Creeper => 4,
            _ => return,
        };
        self.scatter_item(dimension, BlockPos::containing(pos), ItemStack::new(items::SKULL, 1, head));
    }
}

fn mob_sound(kind: MobKind, base: &str, event: &str) -> String {
    match (kind, event) {
        (MobKind::Villager, "hurt") => "mob.villager.hit".into(),
        (MobKind::Enderman, "hurt") => "mob.endermen.hit".into(),
        (MobKind::Blaze, "hurt") => "mob.blaze.hit".into(),
        (MobKind::IronGolem, "hurt") => "mob.irongolem.hit".into(),
        (MobKind::Creeper, "hurt") => "mob.creeper.say".into(),
        (MobKind::Pig | MobKind::Sheep, "hurt") => format!("mob.{base}.say"),
        (MobKind::Sheep, _) => "mob.sheep.say".into(),
        (MobKind::Cow | MobKind::Mooshroom, _) => "mob.cow.hurt".into(),
        (MobKind::Chicken, _) => "mob.chicken.hurt".into(),
        (MobKind::Spider | MobKind::CaveSpider, "hurt") => "mob.spider.say".into(),
        (MobKind::Zombie, "say") => "mob.zombie.say".into(),
        (MobKind::Slime | MobKind::MagmaCube, _) => "mob.slime.small".into(),
        (MobKind::PigZombie, "hurt") => "mob.zombiepig.zpighurt".into(),
        (MobKind::PigZombie, _) => "mob.zombiepig.zpigdeath".into(),
        (MobKind::Ghast, "say") => "mob.ghast.moan".into(),
        (MobKind::Ghast, "hurt") => "mob.ghast.scream".into(),
        (MobKind::Silverfish | MobKind::Endermite | MobKind::Bat, "hurt") => format!("mob.{base}.hit"),
        (MobKind::Endermite | MobKind::Silverfish, "death") => "mob.silverfish.kill".into(),
        (MobKind::Bat, "say") => "mob.bat.idle".into(),
        (MobKind::Dragon, _) => "mob.enderdragon.hit".into(),
        (MobKind::Wither, "say") => "mob.wither.idle".into(),
        (MobKind::Guardian, "say") => "mob.guardian.land.idle".into(),
        (MobKind::Guardian, _) => format!("mob.guardian.land.{event}"),
        (MobKind::Ocelot, "say") => "mob.cat.meow".into(),
        (MobKind::Ocelot, _) => "mob.cat.hitt".into(),
        (MobKind::Wolf, "say") => "mob.wolf.bark".into(),
        (MobKind::Horse, "say") => "mob.horse.idle".into(),
        (MobKind::Horse, "hurt") => "mob.horse.hit".into(),
        (MobKind::Squid | MobKind::SnowMan, _) => String::new(),
        (MobKind::Villager, "say") => "mob.villager.idle".into(),
        (MobKind::Witch | MobKind::Rabbit, _) => format!("mob.{base}.{event}"),
        _ => format!("mob.{base}.{event}"),
    }
}
