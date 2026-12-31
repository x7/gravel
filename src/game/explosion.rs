use super::Game;
use super::combat::{Cause, Damage, enchant};
use super::entity::EntityKind;
use super::plugins::wire::{Place, Spot, spots_tag};
use crate::data::blocks::{self, BlockState};
use crate::fire;
use crate::nbt::Tag;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::QuickSet;
use crate::world::position::{BlockPos, Vec3};

pub struct Blast {
    pub dimension: Dimension,
    pub spot: Vec3,
    pub power: f32,
    pub fire: bool,
    pub breaks: bool,
    pub source: Option<i32>,
    pub by: Option<i32>,
}

struct Shove {
    id: i32,
    push: Vec3,
    before: Vec3,
    hurt: bool,
    flies: bool,
}

fn rays() -> impl Iterator<Item = Vec3> {
    let cells = (0..4096).map(|idx| (idx & 15, idx >> 4 & 15, idx >> 8));
    let edge = |value: i32| value == 0 || value == 15;
    let axis = |value: i32| value as f64 / 15.0 * 2.0 - 1.0;
    let outer = cells.filter(move |(x, y, z)| edge(*x) || edge(*y) || edge(*z));

    outer.map(move |(x, y, z)| Vec3::new(axis(x), axis(y), axis(z)).normalized())
}

impl Game {
    pub fn prime_tnt(&mut self, dimension: Dimension, pos: BlockPos, fuse: i32, owner: Option<i32>) {
        let angle = self.random.double() * std::f64::consts::TAU;
        let motion = Vec3::new(-angle.sin() * 0.02, 0.2, -angle.cos() * 0.02);
        let spot = pos.middle();
        let id = self.spawn(dimension, spot, motion, EntityKind::Tnt { fuse });
        self.entities.get_mut(&id).unwrap().owner = owner;
        self.sound(dimension, spot, "game.tnt.primed", 1.0, 1.0);
    }

    fn primed(&mut self, mut blast: Blast) -> Option<Blast> {
        let by = blast.by.filter(|by| self.entities.contains_key(by));
        let Some(by) = by else {
            return Some(blast);
        };

        blast.power = self.entities[&by].blast.unwrap_or(blast.power);
        let Some(reply) = fire!(self, "prime", by, blast.power as f64, blast.fire) else {
            return Some(blast);
        };

        let reply = reply.as_compound()?;
        blast.power = reply.number("power").unwrap_or(0.0) as f32;
        blast.fire = reply.int_or("fire", 0) != 0;

        Some(blast)
    }

    fn agreed(&mut self, blast: &Blast, broken: Vec<BlockPos>) -> Option<(Vec<BlockPos>, f32)> {
        let yields = 1.0 / blast.power;
        let spots = spots_tag(blast.dimension, &broken);
        let place = Place {
            dimension: blast.dimension,
            pos: blast.spot,
            yaw: 0.0,
            pitch: 0.0,
        };
        let reply = match blast.by {
            Some(by) => fire!(self, "explode", by, place, spots, yields as f64),
            None => {
                let spot = Spot(blast.dimension, BlockPos::containing(blast.spot));
                fire!(self, "block_explode", spot, spots, yields as f64)
            }
        };
        let Some(reply) = reply else {
            return Some((broken, yields));
        };

        let reply = reply.as_compound()?;
        let broken = reply.get("blocks").map_or(Vec::new(), Tag::as_spots);

        Some((broken, reply.number("yield").unwrap_or(0.0) as f32))
    }

    pub fn explode(&mut self, blast: Blast) -> bool {
        let Some(blast) = self.primed(blast) else {
            return false;
        };

        let broken = match blast.breaks {
            true => self.blasted_blocks(&blast),
            false => Vec::new(),
        };
        let shoves = self.hurt_by_blast(&blast);
        let Some((broken, yields)) = self.agreed(&blast, broken) else {
            return false;
        };

        let volume = 4.0;
        let pitch = self.wobble(0.2) * 0.7;
        self.sound(blast.dimension, blast.spot, "random.explode", volume, pitch);
        let near = self.players.values().filter(|player| {
            player.body.dimension == blast.dimension && player.body.pos.distance_squared(blast.spot) < 4096.0
        });
        for player in near {
            let shove = shoves.iter().find(|shove| shove.id == player.id() && !shove.flies);
            let push = shove.map_or(Vec3::ZERO, |shove| shove.push);
            player.send(wire().explosion(blast.spot, blast.power, &broken, push));
        }

        for shove in shoves.iter().filter(|shove| shove.hurt) {
            self.send_player_knockback(shove.id, shove.before);
        }

        self.break_blasted(&blast, broken, yields);

        true
    }

    fn blasted_blocks(&mut self, blast: &Blast) -> Vec<BlockPos> {
        let mut hit: QuickSet<BlockPos> = QuickSet::default();
        for direction in rays() {
            let mut strength = blast.power * (0.7 + self.random.float() * 0.6);
            let mut spot = blast.spot;
            while strength > 0.0 {
                let pos = BlockPos::containing(spot);
                let state = self.world(blast.dimension).block(pos);
                if !state.is_air() {
                    strength -= (state.info().resistance + 0.3) * 0.3;
                }

                if strength > 0.0 && !state.is_air() && (0..256).contains(&pos.y) {
                    hit.insert(pos);
                }

                spot += direction * 0.3;
                strength -= 0.225;
            }
        }

        hit.into_iter().collect()
    }

    fn exposure(&self, blast: &Blast, id: i32) -> f64 {
        let area = self.body(id).unwrap().aabb();
        let world = self.world(blast.dimension);
        let size = area.max - area.min;
        let steps = [size.x, size.y, size.z].map(|length| (length * 2.0 + 1.0).ceil() as i32);
        let total = steps[0] * steps[1] * steps[2];
        let part = |index: i32, count: i32, length: f64| match count {
            1 => length / 2.0,
            _ => index as f64 / (count - 1) as f64 * length,
        };
        let open = (0..total).filter(|idx| {
            let (x, y, z) = (idx % steps[0], idx / steps[0] % steps[1], idx / steps[0] / steps[1]);
            let offset = Vec3::new(part(x, steps[0], size.x), part(y, steps[1], size.y), part(z, steps[2], size.z));
            world.can_see(area.min + offset, blast.spot)
        });

        open.count() as f64 / total as f64
    }

    fn hurt_by_blast(&mut self, blast: &Blast) -> Vec<Shove> {
        let reach = blast.power as f64 * 2.0;
        let bodies = self.players.values().map(|player| (&player.body, player.eye_height()));
        let others = self.entities.values().map(|entity| (&entity.body, entity.body.height * 0.85));
        let near: Vec<(i32, Vec3, f64)> = bodies
            .chain(others)
            .filter(|(body, _)| body.dimension == blast.dimension && !body.removed)
            .filter(|(body, _)| body.pos.distance_squared(blast.spot) <= reach * reach)
            .map(|(body, eyes)| (body.id, body.pos, eyes))
            .collect();
        let mut shoves = Vec::new();
        for (id, pos, eyes) in near {
            let distance = (pos - blast.spot).length() / reach;
            let away = (pos.raised(eyes) - blast.spot).normalized();
            if away == Vec3::ZERO {
                continue;
            }

            let impact = (1.0 - distance) * self.exposure(blast, id);
            let amount = ((impact * impact + impact) / 2.0 * 8.0 * reach + 1.0) as i32 as f32;
            let Some(before) = self.body(id).map(|body| body.motion) else {
                continue;
            };

            let hurt = self.hurt_thing(id, blast, amount);
            self.push_by_blast(id, blast, away * self.blast_reduction(id, impact), hurt);

            let Some(player) = self.players.get(&id) else {
                continue;
            };

            shoves.push(Shove {
                id,
                push: away * impact,
                before,
                hurt,
                flies: player.is_creative() && player.flying,
            });
        }

        shoves
    }

    fn push_by_blast(&mut self, id: i32, blast: &Blast, push: Vec3, hurt: bool) {
        const HELD_BACK: f64 = 0.546;
        const FALLING: f64 = -0.0784;

        let source = blast.source.and_then(|source| self.body(source)).map(|body| body.pos);
        if let Some(from) = source.filter(|_| hurt && rules().fight.blasts_hit_back) {
            self.knock_back(id, from);
        }

        let Some(body) = self.body_mut(id) else {
            return;
        };

        body.motion += push;
        body.push_motion = true;
        if rules().olden.blasts_push_weakly && hurt {
            body.motion = Vec3::new(body.motion.x * HELD_BACK, FALLING, body.motion.z * HELD_BACK);
        }
    }

    fn blast_reduction(&self, id: i32, impact: f64) -> f64 {
        let level = self.worn_level(id, enchant::BLAST_PROTECTION) as f64;

        impact - (impact * level * 0.15).floor()
    }

    fn hurt_thing(&mut self, id: i32, blast: &Blast, amount: f32) -> bool {
        let solid = self.entities.get(&id).is_some_and(|entity| entity.is_object());
        if self.living(id).is_some() || solid {
            return self.hurt(
                id,
                Damage {
                    cause: Cause::Explosion,
                    amount,
                    attacker: blast.source,
                    by: blast.by,
                    from: Some(blast.spot),
                },
            );
        }

        if let Some(entity) = self.entities.get_mut(&id) {
            entity.body.removed |= matches!(entity.kind, EntityKind::Item { .. } | EntityKind::Orb { .. });
        }

        false
    }

    fn break_blasted(&mut self, blast: &Blast, broken: Vec<BlockPos>, yields: f32) {
        let drops = self.level.rule("doTileDrops");
        for pos in &broken {
            let state = self.world(blast.dimension).block(*pos);
            if state.is_air() {
                continue;
            }

            if state.id() == blocks::TNT {
                self.change_block(blast.dimension, *pos, BlockState::AIR);
                let fuse = 10 + self.random.below(20);
                self.prime_tnt(blast.dimension, *pos, fuse, blast.source);
                continue;
            }

            let lucky = drops && self.random.float() < yields;
            let loot = match lucky && !state.info().needs_tool {
                true => super::drops::drops(state, &super::drops::Tool { stack: None }, &mut self.random),
                false if lucky => blast_loot(state, &mut self.random),
                false => Vec::new(),
            };
            self.change_block(blast.dimension, *pos, BlockState::AIR);
            loot.into_iter().for_each(|stack| self.scatter_item(blast.dimension, *pos, stack));
        }

        for pos in broken.into_iter().filter(|_| blast.fire) {
            let world = self.world(blast.dimension);
            let burns = world.block(pos).is_air() && world.block(pos.down()).is_cube() && self.random.below(3) == 0;
            if burns && self.may_ignite(blast.dimension, pos, "EXPLOSION", blast.by, None) {
                self.change_block(blast.dimension, pos, BlockState::new(blocks::FIRE, 0));
            }
        }
    }
}

fn blast_loot(state: BlockState, random: &mut crate::random::Random) -> Vec<crate::item::ItemStack> {
    let pickaxe = crate::item::ItemStack::new(278, 1, 0);

    super::drops::drops(state, &super::drops::Tool { stack: Some(&pickaxe) }, random)
}
