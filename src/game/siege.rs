use std::f64::consts::TAU;

use super::Game;
use super::entity::EntityKind;
use super::mob::MobKind;
use crate::version::rules;
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Vec3};

const MIDNIGHT: i64 = 18000;
const SIZE: i32 = 20;
const VILLAGE_REACH: f64 = 48.0;
const FEWEST_VILLAGERS: usize = 20;
const FEWEST_DOORS: usize = 10;
const EDGE: f64 = 0.9;

pub struct Siege {
    spot: Vec3,
    middle: Vec3,
    left: i32,
}

impl Game {
    pub fn tick_siege(&mut self) {
        if self.level.day_time.rem_euclid(24000) == MIDNIGHT && self.level.rule("doMobSpawning") {
            let hunted = self.difficulty > 0 && !rules().wild.mobs_ignore_villages;
            let starts = hunted && self.config.world.monsters && self.random.below(10) == 0;
            self.siege = starts.then(|| self.plan_siege()).flatten();
        }

        let Some(siege) = self.siege.as_mut().filter(|_| self.tick % 2 == 0) else {
            return;
        };

        siege.left -= 1;
        let (spot, middle) = (siege.spot, siege.middle);
        if siege.left <= 0 {
            self.siege = None;
        }

        self.send_besieger(spot, middle);
    }

    fn villagers_near(&self, spot: Vec3) -> Vec<(i32, Vec3)> {
        let near = self.entities.values().filter(|entity| {
            let villager = entity.mob().is_some_and(|mob| mob.kind == MobKind::Villager);
            villager
                && entity.body.dimension == Dimension::Overworld
                && entity.body.pos.distance_squared(spot) < VILLAGE_REACH * VILLAGE_REACH
        });

        near.map(|entity| (entity.body.id, entity.body.pos)).collect()
    }

    fn plan_siege(&mut self) -> Option<Siege> {
        let players = self.players.values().filter(|player| !player.is_spectator());
        let here = players.filter(|player| player.body.dimension == Dimension::Overworld);
        let middle = here.into_iter().find_map(|player| {
            let villagers = self.villagers_near(player.body.pos);
            let sum = villagers.iter().fold(Vec3::ZERO, |sum, (_, pos)| sum + *pos);
            (villagers.len() >= FEWEST_VILLAGERS).then(|| sum * (1.0 / villagers.len() as f64))
        })?;
        if self.doors_around(Dimension::Overworld, BlockPos::containing(middle), 32) < FEWEST_DOORS {
            return None;
        }

        for _ in 0..10 {
            let angle = self.random.double() * TAU;
            let edge = middle + Vec3::new(angle.cos(), 0.0, angle.sin()) * (32.0 * EDGE);
            if let Some(spot) = self.siege_spot(edge) {
                return Some(Siege {
                    spot,
                    middle,
                    left: SIZE,
                });
            }
        }

        None
    }

    fn siege_spot(&mut self, around: Vec3) -> Option<Vec3> {
        for _ in 0..10 {
            let (dx, dz) = (self.random.between(-8, 8), self.random.between(-8, 8));
            let column = BlockPos::containing(around).offset(dx, 0, dz);
            let world = self.world(Dimension::Overworld);
            let pos = BlockPos::new(column.x, world.height(column.x, column.z), column.z);
            let spot = pos.middle();
            let firm = world.is_loaded(pos) && world.block(pos.down()).is_cube();
            if firm && world.is_free(&Aabb::standing(spot, 0.6, 1.95)) {
                return Some(spot);
            }
        }

        None
    }

    fn send_besieger(&mut self, spot: Vec3, middle: Vec3) {
        let Some(spot) = self.siege_spot(spot) else {
            return;
        };

        let villagers = self.villagers_near(middle);
        let mut zombie = self.wild_mob(Dimension::Overworld, spot, MobKind::Zombie);
        zombie.variant = 0;
        let id = self.spawn(Dimension::Overworld, spot, Vec3::ZERO, EntityKind::Mob(Box::new(zombie)));
        if !self.announce(id, "VILLAGE_INVASION") {
            return;
        }

        let pick = self.random.below(villagers.len() as i32) as usize;
        self.mob_of(id).target = villagers.get(pick).map(|(villager, _)| *villager);
    }
}
