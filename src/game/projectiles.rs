use super::Game;
use super::combat::{Cause, Damage, enchant};
use super::entity::{Arrow, EntityKind, Thrown};
use super::mob::{self, Mob, MobKind};
use super::movement::in_water;
use super::plugins::wire::ids_tag;
use crate::data::blocks;
use crate::data::effects;
use crate::data::items;
use crate::item::ItemStack;
use crate::nbt::Tag;
use crate::net::packets;
use crate::random::Random;
use crate::version::{rules, wire};
use crate::world::World;
use crate::world::aabb::Aabb;
use crate::world::level::double_list;
use crate::world::position::{BlockPos, Vec3};
use crate::world::shapes::RayHit;
use crate::{fire, refused};

pub struct Shot {
    pub speed: f64,
    pub spread: f64,
    pub lift: f32,
}

enum Hit {
    Entity(i32),
    Block(RayHit),
}

fn sunk_share(world: &World, area: Aabb) -> f64 {
    const SLICES: i32 = 5;

    let height = (area.max.y - area.min.y) / SLICES as f64;
    let wet = (0..SLICES).filter(|slice| {
        let mut part = area;
        part.min.y += height * *slice as f64;
        part.max.y = part.min.y + height;
        part.blocks().any(|pos| {
            let state = world.block(pos);
            let top = pos.y as f64 + 1.0 - [state.meta() as f64 / 8.0, 0.0][(state.meta() > 7) as usize];
            state.is_water() && top >= part.min.y
        })
    });

    wet.count() as f64 / SLICES as f64
}

impl Game {
    pub fn launch(&mut self, id: i32, kind: EntityKind, shot: &Shot) -> i32 {
        let (body, eyes) = match self.players.get(&id) {
            Some(player) => (&player.body, player.eyes()),
            None => (&self.entities[&id].body, self.entities[&id].body.eyes()),
        };
        let (dimension, yaw, pitch) = (body.dimension, body.yaw, body.pitch);
        let side = (yaw as f64).to_radians();
        let start = eyes + Vec3::new(-side.cos() * 0.16, -0.1, -side.sin() * 0.16);
        let mut direction = match shot.lift == 0.0 {
            true => Vec3::looking(yaw, pitch),
            false => {
                let aimed = Vec3::looking(yaw, pitch);
                Vec3::new(aimed.x, Vec3::looking(yaw, pitch + shot.lift).y, aimed.z).normalized()
            }
        };
        let mut wobble = || self.random.gaussian() * 0.0075 * shot.spread;
        direction += Vec3::new(wobble(), wobble(), wobble());

        self.shoot(dimension, start, direction * shot.speed, kind, Some(id))
    }

    pub fn shoot(
        &mut self,
        dimension: crate::world::Dimension,
        from: Vec3,
        motion: Vec3,
        kind: EntityKind,
        owner: Option<i32>,
    ) -> i32 {
        let projectile = self.spawn(dimension, from, motion, kind);
        let entity = self.entities.get_mut(&projectile).unwrap();
        entity.owner = owner;
        aim(&mut entity.body, motion);
        self.keep_unless("launch", projectile, "");

        projectile
    }

    pub fn throw(&mut self, id: i32, kind: Thrown) {
        let player = self.players.get_mut(&id).unwrap();
        let stack = player.inventory.held_item().as_ref().map(|stack| stack.with_count(1));
        let Some(stack) = stack else {
            return;
        };

        player.use_up_held();
        let (dimension, pos) = (player.body.dimension, player.body.pos);
        let shot = match kind {
            Thrown::Potion => Shot {
                speed: 0.5,
                spread: 1.0,
                lift: -20.0,
            },
            Thrown::ExperienceBottle => Shot {
                speed: 0.7,
                spread: 1.0,
                lift: -20.0,
            },
            _ => Shot {
                speed: 1.5,
                spread: 1.0,
                lift: 0.0,
            },
        };
        let pitch = 0.4 / (self.random.float() * 0.4 + 0.8);
        self.sound(dimension, pos, "random.bow", 0.5, pitch);
        self.launch(id, EntityKind::Thrown { kind, stack }, &shot);
    }

    pub fn shoot_bow(&mut self, id: i32, ticks: i32) {
        let charge = ticks as f32 / 20.0;
        let power = ((charge * charge + charge * 2.0) / 3.0).min(1.0);
        if power < 0.1 {
            return;
        }

        let pitch = 1.0 / (self.random.float() * 0.4 + 1.2) + power * 0.5;
        self.loose(id, power, power as f64 * 3.0, pitch);
    }

    pub fn snap_bow(&mut self, id: i32) {
        const POWER: f32 = 0.5;
        const SPEED: f64 = 1.5;

        let pitch = 1.0 / (self.random.float() * 0.4 + 0.8);
        self.loose(id, POWER, SPEED, pitch);
    }

    fn loose(&mut self, id: i32, power: f32, speed: f64, pitch: f32) {
        let player = self.players.get_mut(&id).unwrap();
        let Some(bow) = player.inventory.held_item().clone() else {
            return;
        };

        let infinite = player.is_creative() || bow.enchantment(enchant::INFINITY) > 0;
        let ammo = player.inventory.find(items::ARROW);
        if ammo.is_none() && !player.is_creative() {
            return;
        }

        let (dimension, pos) = (player.body.dimension, player.body.pos);
        let strength = bow.enchantment(enchant::POWER) as f64;
        let arrow = Arrow {
            damage: 2.0 + (strength > 0.0) as i32 as f64 * (strength * 0.5 + 0.5),
            punch: bow.enchantment(enchant::PUNCH) as i32,
            critical: power >= 1.0,
            can_pick_up: !infinite,
            stuck_in: None,
            stuck_ticks: 0,
        };
        let shot = Shot {
            speed,
            spread: 1.0,
            lift: 0.0,
        };
        let shot_arrow = self.launch(id, EntityKind::Arrow(arrow), &shot);
        if bow.enchantment(enchant::FLAME) > 0 {
            self.entities.get_mut(&shot_arrow).unwrap().body.fire = 2000;
        }

        if !self.may_loose(id, &Some(bow), shot_arrow, power) {
            return self.resend_held(id);
        }

        let player = self.players.get_mut(&id).unwrap();
        if let Some(slot) = ammo.filter(|_| !infinite) {
            crate::item::take_from(&mut player.inventory.slots[slot], 1);
        }

        self.wear_held(id, 1);
        self.sound(dimension, pos, "random.bow", 1.0, pitch);
    }

    pub fn use_rod(&mut self, id: i32) {
        let player = &self.players[&id];
        let hook = player.hook.filter(|hook| self.entities.contains_key(hook));
        self.send_viewers(id, false, wire().animation(id, packets::SWING));
        if let Some(hook) = hook {
            return self.reel_in(id, hook);
        }

        let (dimension, pos) = (player.body.dimension, player.body.pos);
        let rod = player.inventory.held_item().as_ref();
        let lure = rod.map_or(0, |rod| rod.enchantment(enchant::LURE)) as i32;
        let pitch = 0.4 / (self.random.float() * 0.4 + 0.8);
        self.sound(dimension, pos, "random.bow", 0.5, pitch);
        let kind = EntityKind::Hook {
            caught: None,
            bite: 0,
            wait: self.next_bite(lure),
            stuck_in: None,
        };
        let shot = Shot {
            speed: 1.5,
            spread: 1.0,
            lift: 0.0,
        };
        let hook = self.launch(id, kind, &shot);
        self.players.get_mut(&id).unwrap().hook = Some(hook);
        if refused!(self, "fish", id, None::<i32>, hook, "FISHING") {
            self.entities.get_mut(&hook).unwrap().body.removed = true;
            self.players.get_mut(&id).unwrap().hook = None;
        }
    }

    fn next_bite(&mut self, lure: i32) -> i32 {
        const USUAL: f64 = 500.0;
        const IN_RAIN: f64 = 300.0;

        if rules().only_fish_bite {
            let ticks = [USUAL, IN_RAIN][self.level.raining as usize];
            return (-self.random.double().max(f64::MIN_POSITIVE).ln() * ticks) as i32 + 1;
        }

        self.random.between(100, 900) - lure * 100 + self.random.between(20, 80)
    }

    fn reel_in(&mut self, id: i32, hook: i32) {
        let target = self.players[&id].body.pos;
        let body = &self.entities[&hook].body;
        let (dimension, pos, landed) = (body.dimension, body.pos, body.on_ground);
        let EntityKind::Hook {
            caught, bite, stuck_in, ..
        } = self.entities[&hook].kind
        else {
            return;
        };

        let landed = landed || stuck_in.is_some();
        let empty = ["FAILED_ATTEMPT", "IN_GROUND"][landed as usize];
        let plain = [empty, "CAUGHT_ENTITY"][caught.is_some() as usize];
        let nothing = caught.is_none() && bite <= 0;
        if (caught.is_some() || nothing) && refused!(self, "fish", id, caught, hook, plain) {
            return;
        }

        self.players.get_mut(&id).unwrap().hook = None;
        self.entities.get_mut(&hook).unwrap().body.removed = true;
        let pull = target - pos;
        if let Some(caught) = caught {
            self.wear_held(id, 3);
            let lift = pull.length().sqrt() * 0.08;
            if let Some(body) = self.body_mut(caught) {
                body.motion += pull * 0.1 + Vec3::new(0.0, lift, 0.0);
                body.push_motion = true;
            }

            return;
        }

        if bite <= 0 {
            self.wear_held(id, [0, 2][landed as usize]);
            return;
        }

        self.wear_held(id, 1);

        let motion = pull * 0.1 + Vec3::new(0.0, pull.length().sqrt() * 0.08, 0.0);
        let rod = self.players[&id].inventory.held_item().clone();
        let level = |kind: i16| rod.as_ref().map_or(0, |rod| rod.enchantment(kind)) as i32;
        let (catch, stat) = self.catch(level(enchant::LUCK_OF_THE_SEA), level(enchant::LURE));
        let experience = self.random.between(1, 6);
        let item = self.drop_item(dimension, pos, motion, catch);
        let reply = fire!(self, "fish", id, item, hook, "CAUGHT_FISH");
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            self.entities.get_mut(&item).unwrap().body.removed = true;
            return;
        }

        self.count_stat(id, stat, 1);
        let experience = reply.map(|reply| reply.number()).filter(|number| *number > 0).unwrap_or(experience);
        if rules().handling.breeding_and_fishing_teach {
            self.drop_orb(dimension, target.raised(0.5), experience);
        }
    }

    fn catch(&mut self, luck: i32, lure: i32) -> (ItemStack, &'static str) {
        if rules().only_fish_bite {
            return (ItemStack::new(items::FISH, 1, 0), "stat.fishCaught");
        }

        let junk = (100 - luck * 25 - lure * 10).max(0);
        let treasure = (50 + luck * 10 - lure * 10).max(0);
        let roll = self.random.below(1000);
        if roll < junk {
            return (self.pull_junk(), "stat.junkFished");
        }

        if roll < junk + treasure {
            return (self.pull_treasure(), "stat.treasureFished");
        }

        let kind = match self.random.below(100) {
            0..=59 => 0,
            60..=84 => 1,
            85..=86 => 2,
            _ => 3,
        };

        (ItemStack::new(items::FISH, 1, kind), "stat.fishCaught")
    }

    fn pull_junk(&mut self) -> ItemStack {
        let used = |random: &mut Random, id: i16| random.below(items::durability(id) as i32 / 10 * 9) as i16;
        match self.random.below(83) {
            0..=9 => ItemStack::new(items::LEATHER_BOOTS, 1, used(&mut self.random, items::LEATHER_BOOTS)),
            10..=19 => ItemStack::new(items::LEATHER, 1, 0),
            20..=29 => ItemStack::new(items::BONE, 1, 0),
            30..=39 => ItemStack::new(items::POTION, 1, 0),
            40..=44 => ItemStack::new(items::STRING, 1, 0),
            45..=46 => ItemStack::new(items::FISHING_ROD, 1, used(&mut self.random, items::FISHING_ROD)),
            47..=56 => ItemStack::new(items::BOWL, 1, 0),
            57..=61 => ItemStack::new(items::STICK, 1, 0),
            62 => ItemStack::new(items::DYE, 10, 0),
            63..=72 => ItemStack::new(blocks::TRIPWIRE_HOOK as i16, 1, 0),
            _ => ItemStack::new(items::ROTTEN_FLESH, 1, 0),
        }
    }

    fn pull_treasure(&mut self) -> ItemStack {
        const LIST: [i16; 6] = [
            blocks::WATERLILY as i16,
            items::NAME_TAG,
            items::SADDLE,
            items::BOW,
            items::FISHING_ROD,
            items::BOOK,
        ];

        let mut ret = ItemStack::new(LIST[self.random.below(6) as usize], 1, 0);
        if matches!(ret.id, items::BOW | items::FISHING_ROD) {
            ret.damage = self.random.below(items::durability(ret.id) as i32 / 4) as i16;
        }

        if matches!(ret.id, items::BOW | items::FISHING_ROD | items::BOOK) {
            self.enchant_randomly(&mut ret, 30);
        }

        ret
    }

    pub fn tick_projectile(&mut self, id: i32) {
        if self.is_resting(id) {
            return;
        }

        let entity = &self.entities[&id];
        let (from, motion, age) = (entity.body.pos, entity.body.motion, entity.body.age);
        let world = self.world(entity.body.dimension);
        let block = world.raycast(from, from + motion);
        let end = block.as_ref().map_or(from + motion, |hit| hit.spot);
        let target = self.first_in_path(id, from, end, age);
        let hit = target.map(Hit::Entity).or(block.map(Hit::Block));
        let kind = &self.entities[&id].kind;
        let is_hook = matches!(kind, EntityKind::Hook { .. });
        if matches!(hit, Some(Hit::Entity(_))) || hit.is_some() && !is_hook {
            fire!(self, "projectile_hit", id);
        }

        match hit {
            Some(Hit::Entity(target)) => self.hit_entity(id, target),
            Some(Hit::Block(hit)) if !is_hook => self.hit_block(id, &hit),
            Some(Hit::Block(hit)) if rules().handling.bobbers_stick => self.stick_hook(id, hit.pos),
            _ => {}
        }

        if self.entities[&id].body.removed || self.is_stuck(id) {
            return;
        }

        self.fly(id, is_hook);
    }

    fn is_stuck(&self, id: i32) -> bool {
        match &self.entities[&id].kind {
            EntityKind::Arrow(arrow) => arrow.stuck_in.is_some(),
            EntityKind::Hook { stuck_in, .. } => stuck_in.is_some(),
            _ => false,
        }
    }

    fn stick_hook(&mut self, id: i32, pos: BlockPos) {
        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.motion = Vec3::ZERO;
        if let EntityKind::Hook { stuck_in, .. } = &mut entity.kind {
            *stuck_in = Some(pos);
        }
    }

    fn hangs_on(&mut self, id: i32) -> bool {
        let entity = &self.entities[&id];
        let EntityKind::Hook {
            stuck_in: Some(pos), ..
        } = entity.kind
        else {
            return false;
        };

        let holds = !self.world(entity.body.dimension).block(pos).is_air();
        if let EntityKind::Hook { stuck_in, .. } = &mut self.entities.get_mut(&id).unwrap().kind {
            *stuck_in = stuck_in.filter(|_| holds);
        }

        holds
    }

    fn is_resting(&mut self, id: i32) -> bool {
        let entity = &self.entities[&id];
        if let EntityKind::Hook { caught, .. } = entity.kind {
            return self.tick_hook(id, caught) || self.hangs_on(id);
        }

        let EntityKind::Arrow(arrow) = &entity.kind else {
            return false;
        };

        let Some((pos, state)) = arrow.stuck_in else {
            return false;
        };

        let loose = self.world(entity.body.dimension).block(pos) != state;
        let entity = self.entities.get_mut(&id).unwrap();
        let EntityKind::Arrow(arrow) = &mut entity.kind else {
            return false;
        };

        arrow.stuck_ticks += 1;
        entity.body.removed |= arrow.stuck_ticks >= 1200;
        if loose {
            arrow.stuck_in = None;
            arrow.stuck_ticks = 0;
            entity.body.motion = Vec3::ZERO;
        }

        !loose
    }

    fn tick_hook(&mut self, id: i32, caught: Option<i32>) -> bool {
        let entity = &self.entities[&id];
        let owner = entity.owner.and_then(|owner| self.players.get(&owner));
        let held = owner.is_some_and(|player| {
            let near = player.body.pos.distance_squared(entity.body.pos) < 1024.0;
            player.holds(items::FISHING_ROD) && near && player.is_alive() && player.hook == Some(id)
        });
        if !held {
            let owner = entity.owner;
            self.entities.get_mut(&id).unwrap().body.removed = true;
            if let Some(player) = owner.and_then(|owner| self.players.get_mut(&owner)) {
                player.hook = player.hook.filter(|hook| *hook != id);
            }

            return true;
        }

        let Some(caught) = caught else {
            return false;
        };

        let spot = self.body(caught).filter(|body| !body.removed).map(|body| body.pos.raised(body.height * 0.8));
        let entity = self.entities.get_mut(&id).unwrap();
        match spot {
            Some(spot) => entity.body.pos = spot,
            None => entity.body.removed = true,
        }

        true
    }

    fn first_in_path(&self, id: i32, from: Vec3, to: Vec3, age: i64) -> Option<i32> {
        let entity = &self.entities[&id];
        let grace = [5, 25][matches!(entity.kind, EntityKind::Thrown { .. }) as usize].min(5);
        let owner = entity.owner.filter(|_| age < grace);
        let hits = |body: &super::entity::Body| body.aabb().grown(0.3, 0.3, 0.3).hit_by_ray(from, to).is_some();
        let mut targets = self.living_in(entity.body.dimension, |body| {
            let shared = owner.is_some() && (body.vehicle == owner || body.rider == owner);
            Some(body.id) != owner && !shared && hits(body)
        });
        let objects = self.entities.values().filter(|other| {
            let same = other.body.dimension == entity.body.dimension && other.body.id != id;
            same && other.is_object() && !other.body.removed && hits(&other.body)
        });
        targets.extend(objects.map(|other| other.body.id));
        let distance = |target: &i32| self.body(*target).unwrap().pos.distance_squared(from);

        targets.into_iter().min_by(|first, second| distance(first).total_cmp(&distance(second)))
    }

    fn fly(&mut self, id: i32, is_hook: bool) {
        let (entity, world) = self.entity_and_world(id);
        let wet = in_water(world, &entity.body);
        let gravity = match &entity.kind {
            EntityKind::Arrow(_) => rules().wild.archery.arrow_fall,
            EntityKind::Thrown {
                kind: Thrown::SmallFireball | Thrown::Fireball | Thrown::WitherSkull,
                ..
            } => 0.0,
            EntityKind::Thrown {
                kind: Thrown::Potion, ..
            } => 0.05,
            EntityKind::Thrown {
                kind: Thrown::ExperienceBottle,
                ..
            } => 0.07,
            _ => 0.03,
        };
        if is_hook {
            return self.float_hook(id);
        }

        entity.body.pos += entity.body.motion;
        let motion = entity.body.motion;
        aim(&mut entity.body, motion);
        if gravity == 0.0 {
            let drag = [0.95, 0.8][wet as usize];
            entity.body.motion = (motion + motion.normalized() * 0.1) * drag;
            entity.body.removed |= entity.body.age > 1200;
            return;
        }

        let drag = match (wet, &entity.kind) {
            (true, EntityKind::Arrow(_)) => 0.6,
            (true, _) => 0.8,
            _ => 0.99,
        };
        entity.body.fire *= !wet as i32;
        entity.body.motion = motion * drag;
        entity.body.motion.y -= gravity;
        entity.body.removed |= entity.body.age > 1200;
    }

    fn lure_of(&self, hook: i32) -> i32 {
        let owner = self.entities[&hook].owner.and_then(|owner| self.players.get(&owner));
        let rod = owner.and_then(|player| player.inventory.held_item().as_ref());

        rod.map_or(0, |rod| rod.enchantment(enchant::LURE)) as i32
    }

    fn float_hook(&mut self, id: i32) {
        let old = rules().only_fish_bite;
        let bobber = &self.entities[&id].body;
        let in_rain = self.rains_on(bobber.dimension, BlockPos::containing(bobber.pos).up());
        let hurried = (in_rain && !old && self.random.below(4) == 0) as i32;
        let stay = self.random.between(10, [30, 39][old as usize]);
        let tug = [0.0, self.random.double() * 0.2][(self.random.below(20) == 0) as usize];
        let (entity, world) = self.entity_and_world(id);
        super::physics::slide(world, entity, 0.0);
        let body = &mut entity.body;
        let sunk = sunk_share(world, body.aabb());
        let wet = sunk > 0.0;
        let drag = [0.92, 0.5][body.on_ground as usize] * [1.0, 0.9][wet as usize];
        body.motion.y = (body.motion.y + 0.04 * (sunk * 2.0 - 1.0)) * [1.0, 0.8][wet as usize];
        body.motion = body.motion * drag;
        let pos = entity.body.pos;
        let dimension = entity.body.dimension;
        let EntityKind::Hook { bite, wait, .. } = &mut entity.kind else {
            return;
        };

        if !wet {
            return;
        }

        if *bite > 0 {
            *bite -= 1;
            entity.body.motion.y -= tug;
            return;
        }

        *wait -= 1 + hurried;
        if *wait > 0 {
            return;
        }

        *bite = stay;
        entity.body.motion.y -= 0.2;
        let lure = self.lure_of(id);
        let next = self.next_bite(lure);
        if let EntityKind::Hook { wait, .. } = &mut self.entities.get_mut(&id).unwrap().kind {
            *wait = next;
        }

        self.sound(dimension, pos, "random.splash", 0.25, 1.0);
        let splash = wire().particles(4, pos.raised(0.2), Vec3::new(0.25, 0.0, 0.25), 0.2, 10, &[]);
        self.send_near(dimension, pos, 32.0, None, splash);
    }

    fn hit_entity(&mut self, id: i32, target: i32) {
        let entity = &self.entities[&id];
        let (motion, owner, from) = (entity.body.motion, entity.owner, entity.body.pos);
        let burning = entity.body.fire > 0;
        let kind = match &entity.kind {
            EntityKind::Arrow(_) => return self.arrow_hits(id, target, motion, owner, burning),
            EntityKind::Hook { .. } => {
                self.hurt(
                    target,
                    Damage {
                        cause: Cause::Thrown,
                        amount: 0.0,
                        attacker: owner,
                        by: Some(id),
                        from: owner.and_then(|owner| self.body(owner)).map(|body| body.pos).or(Some(from)),
                    },
                );
                if let EntityKind::Hook { caught, .. } = &mut self.entities.get_mut(&id).unwrap().kind {
                    *caught = Some(target);
                }

                return;
            }
            EntityKind::Thrown { kind, .. } => *kind,
            _ => return,
        };
        let ghast = self
            .entities
            .get(&target)
            .and_then(|entity| entity.mob())
            .is_some_and(|mob| mob.kind == MobKind::Ghast);
        let returned = owner.filter(|owner| ghast && kind == Thrown::Fireball && self.players.contains_key(owner));
        if let Some(player) = returned {
            let damage = Damage {
                cause: Cause::Thrown,
                amount: 1000.0,
                attacker: owner,
                by: Some(id),
                from: Some(from),
            };
            self.hurt(target, damage);
            self.award(player, "ghast");
        }

        if matches!(kind, Thrown::Fireball | Thrown::WitherSkull) {
            self.entities.get_mut(&id).unwrap().body.removed = true;
            return self.burst_fireball(id, kind, Some(target));
        }

        let blaze = self
            .entities
            .get(&target)
            .and_then(|entity| entity.mob())
            .is_some_and(|mob| mob.kind == MobKind::Blaze);
        let amount = match kind {
            Thrown::Snowball if blaze => 3.0,
            Thrown::SmallFireball => 5.0,
            _ => 0.0,
        };
        let cause = [Cause::Thrown, Cause::Fireball][(kind == Thrown::SmallFireball) as usize];
        if !matches!(kind, Thrown::Potion | Thrown::ExperienceBottle) {
            let origin = owner.and_then(|owner| self.body(owner)).map_or(from, |body| body.pos);
            self.hurt(
                target,
                Damage {
                    cause,
                    amount,
                    attacker: owner,
                    by: Some(id),
                    from: Some(origin),
                },
            );
        }

        if kind == Thrown::SmallFireball {
            self.ignite(target, 100, Some(id));
        }

        self.burst(id, kind, Some(target));
    }

    fn arrow_hits(&mut self, id: i32, target: i32, motion: Vec3, owner: Option<i32>, burning: bool) {
        let EntityKind::Arrow(arrow) = &self.entities[&id].kind else {
            return;
        };

        let (critical, punch, base) = (arrow.critical, arrow.punch, arrow.damage);
        let strength = (motion.length() * base).ceil() as i32;
        let mut damage = rules().basics.arrow_damage.unwrap_or(strength);
        if critical {
            damage += self.random.below(damage / 2 + 2);
        }

        if burning && !rules().olden.arrows_never_ignite {
            self.ignite(target, 100, Some(id));
        }

        let origin = owner.and_then(|owner| self.body(owner)).map_or(self.entities[&id].body.pos, |body| body.pos);
        let hit = self.hurt(
            target,
            Damage {
                cause: Cause::Arrow,
                amount: damage as f32,
                attacker: owner,
                by: Some(id),
                from: Some(origin),
            },
        );
        let entity = self.entities.get_mut(&id).unwrap();
        if !hit {
            entity.body.motion = motion * -0.1;
            entity.body.push_motion = true;
            return;
        }

        entity.body.removed = true;
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let speed = motion.horizontal();
        if punch > 0 && speed > 0.0 {
            let before = self.body(target).unwrap().motion;
            let strength = punch as f64 * 0.6 / speed;
            self.body_mut(target).unwrap().motion += Vec3::new(motion.x * strength, 0.1, motion.z * strength);
            self.send_player_knockback(target, before);
        }

        if let Some(living) = self.living_mut(target) {
            living.arrows = living.arrows.saturating_add(1).min(100);
        }

        let pitch = 1.2 / (self.random.float() * 0.2 + 0.9);
        self.sound(dimension, pos, "random.bowhit", 1.0, pitch);
        if let Some(shooter) = owner.and_then(|owner| self.players.get(&owner)).filter(|_| owner != Some(target))
            && self.players.contains_key(&target)
        {
            shooter.send(wire().game_state(6, 0.0));
        }
    }

    fn hit_block(&mut self, id: i32, hit: &RayHit) {
        let entity = self.entities.get_mut(&id).unwrap();
        let dimension = entity.body.dimension;
        let state = self.worlds[dimension as usize].block(hit.pos);
        match &mut entity.kind {
            EntityKind::Arrow(arrow) => {
                arrow.stuck_in = Some((hit.pos, state));
                arrow.critical = false;
                let back = entity.body.motion.normalized() * 0.05;
                entity.body.pos = hit.spot - back;
                entity.body.motion = Vec3::ZERO;
                entity.body.push_motion = true;
                let pitch = 1.2 / (self.random.float() * 0.2 + 0.9);
                self.sound(dimension, hit.spot, "random.bowhit", 1.0, pitch);
                if state.id() == blocks::WOODEN_BUTTON && state.meta() & 8 == 0 {
                    self.use_switch(dimension, hit.pos, state);
                }

                if state.id() == blocks::TNT && self.entities[&id].body.fire > 0 {
                    self.change_block(dimension, hit.pos, crate::data::blocks::BlockState::AIR);
                    self.prime_tnt(dimension, hit.pos, 80, self.entities[&id].owner);
                }
            }
            EntityKind::Thrown { kind, .. } => {
                let kind = *kind;
                entity.body.pos = hit.spot;
                self.burst(id, kind, None);
            }
            _ => {}
        }
    }

    fn burst(&mut self, id: i32, kind: Thrown, target: Option<i32>) {
        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.removed = true;
        let (dimension, pos, owner) = (entity.body.dimension, entity.body.pos, entity.owner);
        let EntityKind::Thrown { stack, .. } = &entity.kind else {
            return;
        };

        let stack = stack.clone();
        match kind {
            Thrown::Fireball | Thrown::WitherSkull => self.burst_fireball(id, kind, None),
            Thrown::Pearl => self.land_pearl(owner, dimension, pos),
            Thrown::Potion => self.splash(id, &stack, target, owner),
            Thrown::ExperienceBottle => {
                self.world_event(dimension, BlockPos::containing(pos), 2002, 0, None);
                let amount = self.random.between(3, 11);
                let amount = fire!(self, "bottle", id, amount).map_or(amount, |reply| reply.number());
                self.drop_experience(dimension, pos, amount);
            }
            Thrown::Egg => self.crack_egg(id, owner, dimension, pos),
            Thrown::SmallFireball if target.is_none() => {
                let spot = BlockPos::containing(pos);
                let burns = self.world(dimension).block(spot).is_air() && self.level.rule("mobGriefing");
                if burns && self.may_ignite(dimension, spot, "FIREBALL", owner, None) {
                    self.change_block(dimension, spot, crate::data::blocks::BlockState::new(blocks::FIRE, 0));
                }
            }
            Thrown::Snowball => {
                let poof = wire().particles(31, pos, Vec3::ZERO, 0.0, 8, &[]);
                self.send_near(dimension, pos, 32.0, None, poof);
            }
            _ => {}
        }
    }

    fn land_pearl(&mut self, owner: Option<i32>, dimension: crate::world::Dimension, pos: Vec3) {
        let Some(player) = owner.and_then(|owner| self.players.get(&owner)) else {
            return;
        };

        if player.body.dimension != dimension || !player.is_alive() {
            return;
        }

        let id = player.id();
        if !self.go_to(id, dimension, pos, "ENDER_PEARL") {
            return;
        }

        self.body_mut(id).unwrap().fall_distance = 0.0;
        self.hurt(id, Damage::plain(Cause::Pearl, 5.0));
        let mites = mob::exists(MobKind::Endermite);
        if mites && self.random.below(20) == 0 && self.level.rule("doMobSpawning") {
            let mite = Mob::new(MobKind::Endermite, &mut self.random);
            let mite = self.spawn(dimension, pos, Vec3::ZERO, EntityKind::Mob(Box::new(mite)));
            self.announce(mite, "DEFAULT");
        }
    }

    fn crack_egg(&mut self, id: i32, owner: Option<i32>, dimension: crate::world::Dimension, pos: Vec3) {
        let hatches = self.random.below(8) == 0;
        let count = [1, 4][(self.random.below(32) == 0) as usize];
        let thrower = owner.filter(|owner| self.players.contains_key(owner));
        let reply = thrower.and_then(|thrower| fire!(self, "egg", thrower, id, hatches, count));
        let reply = reply.as_ref().and_then(Tag::as_compound);
        let kind = reply.and_then(|reply| mob::by_name(reply.string("kind")?)).unwrap_or(MobKind::Chicken);
        let (hatches, count) = match reply {
            Some(reply) => (reply.int_or("hatching", 0) != 0, reply.int_or("count", 0) as i32),
            None => (hatches, count),
        };
        for _ in 0..[0, count][hatches as usize] {
            let mut chick = Mob::new(kind, &mut self.random);
            chick.growth = -24000;
            let chick = self.spawn(dimension, pos, Vec3::ZERO, EntityKind::Mob(Box::new(chick)));
            self.announce(chick, "EGG");
        }
    }

    fn splash(&mut self, id: i32, stack: &ItemStack, target: Option<i32>, owner: Option<i32>) {
        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.pos);
        self.world_event(dimension, BlockPos::containing(pos), 2002, stack.damage as i32, None);
        let area = crate::world::aabb::Aabb::standing(pos, 0.25, 0.25).grown(4.0, 2.0, 4.0);
        let near =
            self.living_in(dimension, |body| body.aabb().intersects(&area) && body.pos.distance_squared(pos) < 16.0);
        let strength = |near: &i32| match target == Some(*near) {
            true => 1.0,
            false => 1.0 - self.body(*near).unwrap().pos.distance_squared(pos).sqrt() / 4.0,
        };
        let strengths: Vec<f64> = near.iter().map(strength).collect();
        let reply = fire!(self, "splash", id, ids_tag(near.iter().copied()), double_list(&strengths));
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return;
        }

        let strengths = match &reply {
            Some(reply) => reply.as_list().iter().filter_map(Tag::as_f64).collect(),
            None => strengths,
        };
        for (id, strength) in near.into_iter().zip(strengths).filter(|(_, strength)| *strength > 0.0) {
            for effect in effects::from_potion(stack.damage) {
                if effects::is_instant(effect.id) {
                    self.instant_effect(id, effect, strength as f32, owner);
                    continue;
                }

                let duration = (effect.duration as f64 * strength + 0.5) as i32;
                if duration > 20 {
                    self.add_effect(id, effects::Effect { duration, ..effect });
                }
            }
        }
    }
}

fn aim(body: &mut super::entity::Body, motion: Vec3) {
    body.yaw = motion.x.atan2(motion.z).to_degrees() as f32;
    body.pitch = motion.y.atan2(motion.horizontal()).to_degrees() as f32;
}
