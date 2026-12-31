use super::Game;
use super::combat::{Cause, Damage};
use super::entity::{EntityKind, Thrown};
use super::physics::slide;
use crate::data::items;
use crate::item::ItemStack;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::generator::nearest_stronghold;
use crate::world::position::{BlockPos, Vec3};
use crate::{fire, refused};

impl Game {
    pub fn strike(&mut self, target: i32, damage: &Damage) -> bool {
        let attacker = damage.attacker.and_then(|attacker| self.players.get(&attacker));
        let creative = attacker.is_some_and(|player| player.is_creative());
        let snaps = creative && !rules().olden.vehicles_take_every_hit;
        let look = attacker.map(|player| player.look());
        let entity = self.entities.get_mut(&target).unwrap();
        if entity.body.removed || !self.may_hit_object(target, damage) {
            return false;
        }

        let by = damage.by.or(damage.attacker);
        let cause = ["ENTITY", "EXPLOSION"][(damage.cause == Cause::Explosion) as usize];
        let entity = self.entities.get_mut(&target).unwrap();
        let broken = match &mut entity.kind {
            EntityKind::Boat { wobble, .. } => wobble.hit(damage.amount) || snaps,
            EntityKind::Cart(cart) => cart.wobble.hit(damage.amount) || snaps,
            EntityKind::Crystal => {
                self.shatter_crystal(target, damage.attacker);
                return true;
            }
            EntityKind::Stand(_) => {
                self.strike_stand(target, damage, creative);
                return true;
            }
            EntityKind::Frame { .. } => {
                self.strike_frame(target, creative, cause, by);
                return true;
            }
            EntityKind::Painting { .. } | EntityKind::Knot { .. } => {
                self.break_hung(target, creative, cause, by);
                return true;
            }
            EntityKind::Thrown { .. } => {
                let Some(look) = look else {
                    return false;
                };
                entity.body.motion = look * 0.5;
                entity.body.push_motion = true;
                entity.owner = damage.attacker;
                return true;
            }
            _ => return false,
        };
        if !broken || refused!(self, "vehicle_destroy", target, by) {
            return true;
        }

        let creative = creative && !rules().handling.vehicles_drop_in_creative;
        if matches!(self.entities[&target].kind, EntityKind::Cart(_)) {
            self.break_cart(target, damage, creative);
            return true;
        }

        let yields = !creative && self.level.rule("doEntityDrops");
        if yields && rules().olden.boats_break_apart {
            self.wreck_boat(target);
            return true;
        }

        let body = &mut self.entities.get_mut(&target).unwrap().body;
        body.removed = true;
        let (dimension, pos) = (body.dimension, body.block());
        if yields {
            self.scatter_item(dimension, pos, ItemStack::new(items::BOAT, 1, 0));
        }

        true
    }

    pub fn launch_rocket(&mut self, dimension: Dimension, spot: Vec3, stack: ItemStack) {
        let flight = stack.tag.as_ref().and_then(|tag| tag.compound("Fireworks")?.int("Flight"));
        let life = 10 * (1 + flight.unwrap_or(1).clamp(0, 10) as i32) + self.random.below(6) + self.random.below(7);
        let motion = Vec3::new(self.random.gaussian() * 0.001, 0.05, self.random.gaussian() * 0.001);
        self.spawn(dimension, spot, motion, EntityKind::Rocket { stack, life });
        self.sound(dimension, spot, "fireworks.launch", 3.0, 1.0);
    }

    pub fn tick_rocket(&mut self, id: i32) {
        let (entity, world) = self.entity_and_world(id);
        entity.body.motion.x *= 1.15;
        entity.body.motion.z *= 1.15;
        entity.body.motion.y += 0.04;
        slide(world, entity, 0.0);
        let age = entity.body.age;
        let EntityKind::Rocket { life, .. } = entity.kind else {
            return;
        };

        if age > life as i64 {
            fire!(self, "rocket", id);
            self.entities.get_mut(&id).unwrap().body.removed = true;
            self.send_viewers(id, false, wire().status(id, 17));
        }
    }

    pub fn throw_eye(&mut self, id: i32) {
        let player = &self.players[&id];
        let (dimension, pos) = (player.body.dimension, player.body.pos.raised(0.9));
        if dimension != Dimension::Overworld || self.config.world.generator != "normal" {
            return;
        }

        let goal = nearest_stronghold(self.level.seed, player.body.block()).center();
        let gap = Vec3::new(goal.x - pos.x, 0.0, goal.z - pos.z);
        let near = match gap.length() > 12.0 {
            true => pos + gap.normalized() * 12.0 + Vec3::new(0.0, 8.0, 0.0),
            false => goal,
        };
        self.players.get_mut(&id).unwrap().use_up_held();
        let breaks = self.random.below(5) == 0;
        let eye = EntityKind::Eye {
            goal: near,
            life: 0,
            breaks,
        };
        self.spawn(dimension, pos, Vec3::ZERO, eye);
        self.sound(dimension, pos, "random.bow", 0.5, 0.4);
        self.world_event(dimension, BlockPos::containing(pos), 1002, 0, None);
    }

    pub fn tick_eye(&mut self, id: i32) {
        let entity = self.entities.get_mut(&id).unwrap();
        let EntityKind::Eye { goal, life, breaks } = &mut entity.kind else {
            return;
        };

        *life += 1;
        let (age, breaks) = (*life, *breaks);
        let gap = *goal - entity.body.pos;
        let flat = Vec3::new(gap.x, 0.0, gap.z);
        let speed = entity.body.motion.horizontal();
        let speed = (speed + (flat.length() - speed) * 0.0025).min(flat.length());
        let rise = [-1.0, 1.0][(entity.body.pos.y < goal.y) as usize];
        entity.body.motion = flat.normalized() * speed;
        entity.body.motion.y += (rise - entity.body.motion.y) * 0.015 + rise * 0.05;
        entity.body.pos += entity.body.motion;
        if age <= 80 {
            return;
        }

        entity.body.removed = true;
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        match breaks {
            true => self.world_event(dimension, BlockPos::containing(pos), 2003, 0, None),
            false => {
                self.drop_item(dimension, pos, Vec3::ZERO, ItemStack::new(items::ENDER_EYE, 1, 0));
            }
        }
    }

    pub fn burst_fireball(&mut self, id: i32, kind: Thrown, target: Option<i32>) {
        let entity = &self.entities[&id];
        let (dimension, spot, owner) = (entity.body.dimension, entity.body.pos, entity.owner);
        let skull = kind == Thrown::WitherSkull;
        if let Some(target) = target {
            let hit = self.hurt(
                target,
                Damage {
                    cause: Cause::Fireball,
                    amount: [6.0, 8.0][skull as usize],
                    attacker: owner,
                    by: Some(id),
                    from: Some(spot),
                },
            );
            let seconds = [0, 0, 10, 40][self.difficulty as usize];
            if hit && skull && seconds > 0 {
                let wither = crate::data::effects::Effect::new(crate::data::effects::WITHER, 1, seconds * 20);
                self.add_effect(target, wither);
            }

            if let Some(owner) = owner.filter(|_| skull && self.living(target).is_none_or(|living| living.is_dead())) {
                self.heal(owner, 5.0, "WITHER");
            }
        }

        self.explode(super::explosion::Blast {
            dimension,
            spot,
            power: 1.0,
            fire: !skull,
            breaks: self.level.rule("mobGriefing"),
            source: owner,
            by: Some(id),
        });
    }
}
