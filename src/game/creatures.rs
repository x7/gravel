use super::Game;
use super::combat::{Cause, Damage};
use super::enchanting;
use super::entity::EntityKind;
use super::mob::{Mob, MobKind, WITHER_SKELETON, ZOMBIE_VILLAGER};
use super::mobs::looks_at;
use super::movement::in_water;
use super::player::Player;
use crate::data::blocks::{self, BlockState};
use crate::data::effects::{self, Effect};
use crate::data::items;
use crate::item::ItemStack;
use crate::refused;
use crate::version::{Gear, Place, rules, wire};
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, FACES, Vec3};

const ENDERMITE_LIFE: i64 = 2400;
const STARE_TICKS: i32 = 5;
const STRAY_TICKS: i32 = 30;

fn can_carry(state: BlockState) -> bool {
    matches!(
        state.id(),
        blocks::GRASS
            | blocks::DIRT
            | blocks::SAND
            | blocks::GRAVEL
            | blocks::YELLOW_FLOWER
            | blocks::RED_FLOWER
            | blocks::BROWN_MUSHROOM
            | blocks::RED_MUSHROOM
            | blocks::TNT
            | blocks::CACTUS
            | blocks::CLAY
            | blocks::PUMPKIN
            | blocks::MELON_BLOCK
            | blocks::MYCELIUM
    )
}

pub fn egg_block(state: BlockState) -> Option<BlockState> {
    let id = match state.id() {
        blocks::STONE if state.meta() == 0 => 0,
        blocks::COBBLESTONE => 1,
        blocks::STONE_BRICK if state.meta() < 4 => 2 + state.meta(),
        _ => return None,
    };

    Some(BlockState::new(blocks::MONSTER_EGG, id))
}

fn egg_shell(state: BlockState) -> BlockState {
    match state.meta() {
        0 => BlockState::new(blocks::STONE, 0),
        1 => BlockState::new(blocks::COBBLESTONE, 0),
        kind => BlockState::new(blocks::STONE_BRICK, kind - 2),
    }
}

impl Game {
    pub fn mob_of(&mut self, id: i32) -> &mut Mob {
        self.entities.get_mut(&id).unwrap().mob_mut().unwrap()
    }

    pub fn tick_habits(&mut self, id: i32) {
        match self.mob_of(id).kind {
            MobKind::Enderman => self.tick_enderman(id),
            MobKind::Silverfish => self.hide_in_stone(id),
            MobKind::Endermite => {
                let old = self.entities[&id].body.age > ENDERMITE_LIFE && !self.mob_of(id).persistent;
                self.entities.get_mut(&id).unwrap().body.removed |= old;
            }
            MobKind::SnowMan => self.tick_snowman(id),
            MobKind::Sheep if !rules().wild.sheep_never_graze => self.graze(id),
            MobKind::Zombie => self.tick_cure(id),
            MobKind::Villager => self.tick_villager(id),
            MobKind::Witch => self.heal_witch(id),
            MobKind::Blaze => {
                let wet = in_water(self.world(self.entities[&id].body.dimension), &self.entities[&id].body);
                if wet && self.tick % 10 == 0 {
                    self.hurt(id, Damage::plain(Cause::Drowning, 1.0));
                }
            }
            MobKind::Horse => self.tick_horse(id),
            _ => {}
        }
    }

    fn graze(&mut self, id: i32) {
        const CHEW: i8 = 10;

        let every = [1000, 50][self.mob_of(id).is_baby() as usize];
        if self.random.below(every) != 0 {
            return;
        }

        let body = &self.entities[&id].body;
        let (dimension, pos) = (body.dimension, body.block());
        let world = self.world(dimension);
        let tall = world.block(pos) == BlockState::new(blocks::TALL_GRASS, 1);
        if !tall && world.block(pos.down()).id() != blocks::GRASS {
            return;
        }

        self.send_viewers(id, false, wire().status(id, CHEW));
        let (spot, left) = match tall {
            true => (pos, BlockState::AIR),
            false => (pos.down(), BlockState::new(blocks::DIRT, 0)),
        };
        if self.level.rule("mobGriefing") && self.may_alter(id, spot, left) {
            self.change_block(dimension, spot, left);
        }

        let sheep = self.mob_of(id);
        if sheep.is_baby() {
            sheep.growth = (sheep.growth + 1200).min(0);
        }

        if self.mob_of(id).sheared && !refused!(self, "regrow", id) {
            self.mob_of(id).sheared = false;
        }
    }

    fn tick_enderman(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.pos);
        let world = self.world(dimension);
        let rained_on = self.rains_on(dimension, entity.body.block());
        let wet = in_water(world, &entity.body) || rained_on;
        let sunny = world.sees_sky(entity.body.block()) && self.sky_darkness() < 4;
        let target = entity.mob().unwrap().target.and_then(|target| self.body(target)).map(|body| body.pos);
        if wet {
            self.hurt(id, Damage::plain(Cause::Drowning, 1.0));
            self.teleport_away(id, 32.0);
        }

        if sunny && target.is_none() && self.random.below(600) == 0 {
            self.teleport_away(id, 32.0);
        }

        self.meet_stares(id);
        let near = target.is_some_and(|spot| spot.distance_squared(pos) < 16.0);
        if near && self.is_stared_down(id) {
            self.teleport_away(id, 32.0);
        }

        let far = target.filter(|spot| spot.distance_squared(pos) > 256.0);
        let mob = self.mob_of(id);
        mob.strayed = [0, mob.strayed + 1][far.is_some() as usize];
        let strayed = mob.strayed;
        if let Some(spot) = far.filter(|_| strayed > STRAY_TICKS) {
            let ahead = (spot - pos).normalized() * 16.0;
            let mut wobble = || self.random.double() * 8.0 - 4.0;
            let goal = pos + ahead + Vec3::new(wobble(), 0.0, wobble());
            self.teleport_mob(id, goal);
        }

        if self.level.rule("mobGriefing") {
            self.carry_blocks(id);
        }
    }

    fn is_watched_by(&self, id: i32, player: &Player) -> bool {
        let body = &self.entities[&id].body;
        let near = player.body.dimension == body.dimension && player.body.pos.distance_squared(body.pos) < 4096.0;
        let open = player.mode.is_vulnerable() && player.is_alive();

        near && open
            && looks_at(player, body.pos.raised(body.height / 2.0))
            && self.world(body.dimension).can_see(body.eyes(), player.eyes())
    }

    pub fn is_stared_down(&self, id: i32) -> bool {
        let mob = self.entities[&id].mob().unwrap();
        let target = mob.target.filter(|_| mob.kind == MobKind::Enderman);

        target
            .and_then(|target| self.players.get(&target))
            .is_some_and(|player| self.is_watched_by(id, player))
    }

    fn meet_stares(&mut self, id: i32) {
        let watcher = self.players.values().find(|player| self.is_watched_by(id, player)).map(|player| player.id());
        let mob = self.mob_of(id);
        if mob.target.is_some() {
            return;
        }

        if watcher.is_none() {
            mob.stared = 0;
            return;
        }

        mob.stared += 1;
        let stared = mob.stared;
        if stared == 1 && rules().wild.endermen_gasp {
            self.sound_from(id, "mob.endermen.stare");
        }

        if stared > STARE_TICKS {
            self.set_target(id, watcher, "CLOSEST_PLAYER");
        }
    }

    fn carry_blocks(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        let carried = entity.mob().unwrap().carried;
        let every = [2000, 20][carried.is_air() as usize];
        if self.random.below(every) != 0 {
            return;
        }

        let spot = pos.offset(self.random.between(-2, 2), self.random.between(0, 2), self.random.between(-2, 2));
        let found = self.world(dimension).block(spot);
        if carried.is_air() && can_carry(found) {
            if !self.may_alter(id, spot, BlockState::AIR) {
                return;
            }

            self.change_block(dimension, spot, BlockState::AIR);
            self.mob_of(id).carried = found;
            return;
        }

        let world = self.world(dimension);
        let fits = found.is_air() && world.block(spot.down()).is_cube() && world.is_supported(spot, carried);
        if !carried.is_air() && fits && self.may_alter(id, spot, carried) {
            self.change_block(dimension, spot, carried);
            self.mob_of(id).carried = BlockState::AIR;
        }
    }

    pub fn teleport_away(&mut self, id: i32, range: f64) -> bool {
        for _ in 0..16 {
            let mut shift = |range: f64| (self.random.double() - 0.5) * 2.0 * range;
            let goal = self.entities[&id].body.pos + Vec3::new(shift(range), shift(range), shift(range));
            if self.teleport_mob(id, goal) {
                return true;
            }
        }

        false
    }

    pub fn teleport_mob(&mut self, id: i32, goal: Vec3) -> bool {
        let body = &self.entities[&id].body;
        let (dimension, from, size) = (body.dimension, body.pos, (body.width, body.height));
        let world = self.world(dimension);
        let start = BlockPos::containing(goal);
        if !world.is_loaded(start) {
            return false;
        }

        let floor = (0..32)
            .map(|down| start.offset(0, -down, 0))
            .find(|spot| world.block(spot.down()).blocks_movement());
        let Some(floor) = floor.filter(|floor| floor.y > 0) else {
            return false;
        };

        let spot = floor.middle();
        let area = Aabb::standing(spot, size.0, size.1);
        if !world.is_free(&area) || area.blocks().any(|pos| world.block(pos).is_liquid()) {
            return false;
        }

        if !self.go_to(id, dimension, spot, "UNKNOWN") {
            return false;
        }

        let trail = wire().particles(24, from.raised(1.0), Vec3::new(0.5, 1.0, 0.5), 0.1, 40, &[]);
        self.send_near(dimension, from, 32.0, None, trail);
        self.sound(dimension, from, "mob.endermen.portal", 1.0, 1.0);
        self.sound(dimension, spot, "mob.endermen.portal", 1.0, 1.0);

        true
    }

    fn hide_in_stone(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        if entity.mob().unwrap().target.is_some() || self.random.below(200) != 0 || !self.level.rule("mobGriefing") {
            return;
        }

        let near = FACES.iter().map(|face| pos.side(*face)).find_map(|spot| {
            let egg = egg_block(self.world(dimension).block(spot))?;
            Some((spot, egg))
        });
        if let Some((spot, egg)) = near
            && self.may_alter(id, spot, egg)
        {
            self.change_block(dimension, spot, egg);
            self.entities.get_mut(&id).unwrap().body.removed = true;
        }
    }

    pub fn release_silverfish(&mut self, dimension: Dimension, pos: BlockPos) {
        let spot = pos.middle();
        let fish = Mob::new(MobKind::Silverfish, &mut self.random);
        let fish = self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Mob(Box::new(fish)));
        self.announce(fish, "SILVERFISH_BLOCK");
    }

    pub fn wake_silverfish(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let (dimension, middle) = (body.dimension, body.block());
        for idx in 0..21 * 11 * 21 {
            let pos = middle.offset(idx % 21 - 10, idx / 441 - 5, idx / 21 % 21 - 10);
            let state = self.world(dimension).block(pos);
            if state.id() != blocks::MONSTER_EGG {
                continue;
            }

            self.change_block(dimension, pos, egg_shell(state));
            self.destroy_block(dimension, pos);
            self.release_silverfish(dimension, pos);
            if self.random.below(2) == 0 {
                return;
            }
        }
    }

    fn tick_snowman(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        let world = self.world(dimension);
        let hot = matches!(world.biome(pos.x, pos.z), 2 | 8 | 17 | 35..=39);
        let melts = hot && !rules().olden.snowmen_never_melt;
        let wet = in_water(world, &entity.body) || self.rains_on(dimension, pos);
        if (melts || wet) && self.tick % 10 == 0 {
            self.hurt(id, Damage::plain([Cause::Drowning, Cause::Burning][melts as usize], 1.0));
        }

        let snow = BlockState::new(blocks::SNOW_LAYER, 0);
        let world = self.world(dimension);
        let free = !hot && world.block(pos).is_air() && world.is_supported(pos, snow);
        if free && self.level.rule("mobGriefing") && self.may_form(dimension, pos, snow, Some(id)) {
            self.change_block(dimension, pos, snow);
        }
    }

    fn tick_cure(&mut self, id: i32) {
        let mob = self.mob_of(id);
        if mob.timer <= 0 {
            return;
        }

        mob.timer -= 1;
        if mob.timer > 0 {
            return;
        }

        self.sound_from(id, "mob.zombie.unfect");
        let cured = Mob::new(MobKind::Villager, &mut self.random);
        let villager = self.replace_mob(id, cured, "CURED");
        self.add_effect(villager, Effect::new(effects::NAUSEA, 0, 200));
    }

    pub fn sound_from(&mut self, id: i32, name: &str) {
        let body = &self.entities[&id].body;

        self.sound(body.dimension, body.pos, name, 1.0, 1.0);
    }

    fn replace_mob(&mut self, id: i32, mut mob: Mob, reason: &str) -> i32 {
        let entity = self.entities.get_mut(&id).unwrap();
        entity.body.removed = true;
        let (dimension, pos, name) = (entity.body.dimension, entity.body.pos, entity.body.name.take());
        mob.growth = entity.mob().unwrap().growth;
        mob.persistent = true;
        let ret = self.spawn(dimension, pos, Vec3::ZERO, EntityKind::Mob(Box::new(mob)));
        self.entities.get_mut(&ret).unwrap().body.name = name;
        self.announce(ret, reason);

        ret
    }

    pub fn infect(&mut self, villager: i32) {
        let chance = [0, 0, 1, 2][self.difficulty as usize];
        if rules().wild.zombies_infect && self.random.below(2) < chance {
            let zombie = Mob::with_variant(MobKind::Zombie, ZOMBIE_VILLAGER, &mut self.random);
            let zombie = self.replace_mob(villager, zombie, "INFECTION");
            self.sound_from(zombie, "mob.zombie.infect");
        }
    }

    fn heal_witch(&mut self, id: i32) {
        let living = self.living(id).unwrap();
        if living.health < living.max_health && self.random.below(100) == 0 {
            self.sound_from(id, "random.drink");
            self.heal(id, 4.0, "ENDER_CRYSTAL");
        }
    }

    pub fn strike_by_lightning(&mut self, id: i32) {
        let Some(kind) = self.entities.get(&id).and_then(|entity| entity.mob()).map(|mob| mob.kind) else {
            return;
        };

        match kind {
            MobKind::Creeper if refused!(self, "creeper_power", id) => {}
            MobKind::Creeper => self.mob_of(id).variant = 1,
            MobKind::Pig => {
                let pigman = Mob::new(MobKind::PigZombie, &mut self.random);
                let pigman = self.replace_mob(id, pigman, "LIGHTNING");
                if refused!(self, "pig_zap", id, pigman) {
                    self.entities.get_mut(&pigman).unwrap().body.removed = true;
                    self.entities.get_mut(&id).unwrap().body.removed = false;
                }
            }
            MobKind::Villager if rules().wild.lightning_makes_witches => {
                let witch = Mob::new(MobKind::Witch, &mut self.random);
                self.replace_mob(id, witch, "LIGHTNING");
            }
            _ => {}
        }
    }

    fn gear_odds(&self, dimension: Dimension, spot: Vec3) -> (f32, [f32; 3]) {
        let level = self.difficulty as usize;
        let measure = match &rules().wild.gear {
            Gear::ByDifficulty(odds) => {
                let odds = [odds.armor, odds.enchanted_armor, odds.enchanted_weapon].map(|odds| odds[level]);
                return (level as f32 / 3.0, odds);
            }
            Gear::ByPlace(measure) => measure,
            Gear::Bare => return (0.0, [0.0; 3]),
        };

        let chunk = self.world(dimension).chunk(BlockPos::containing(spot).chunk());
        let danger = measure(&Place {
            difficulty: self.difficulty,
            day_time: self.level.day_time,
            inhabited: chunk.map_or(0, |chunk| chunk.inhabited),
            moonlight: self.moonlight(),
        });

        (danger, [0.15, 0.5, 0.25].map(|odds| odds * danger))
    }

    pub fn moonlight(&self) -> f32 {
        let phase = self.level.day_time / 24000 % 8;

        (phase - 4).abs() as f32 / 4.0
    }

    pub fn outfit(&mut self, mob: &mut Mob, dimension: Dimension, spot: Vec3) {
        if matches!(rules().wild.gear, Gear::Bare) {
            return;
        }

        let hard = (self.difficulty == 3) as usize;
        let wears = matches!(mob.kind, MobKind::Zombie | MobKind::Skeleton) && mob.variant != WITHER_SKELETON;
        let (danger, [armor, enchanted_armor, enchanted_weapon]) = self.gear_odds(dimension, spot);
        if mob.kind == MobKind::Zombie && self.random.float() < [0.01, 0.05][hard] {
            let tool = [items::IRON_SWORD, items::IRON_SHOVEL][(self.random.below(3) != 0) as usize];
            mob.gear[0] = Some(ItemStack::new(tool, 1, 0));
        }

        if (wears || mob.kind == MobKind::PigZombie) && self.random.float() < enchanted_weapon {
            mob.gear[0].iter_mut().for_each(|weapon| self.enchant_gear(weapon, danger));
        }

        if !wears || self.random.float() >= armor {
            return;
        }

        let better = (0..3).filter(|_| self.random.float() < 0.095).count() as i32;
        let set = [298, 314, 302, 306, 310][(self.random.below(2) + better).min(4) as usize];
        for piece in 0..4 {
            if piece > 0 && self.random.float() < [0.25, 0.1][hard] {
                break;
            }

            let mut stack = ItemStack::new(set + piece, 1, 0);
            if self.random.float() < enchanted_armor {
                self.enchant_gear(&mut stack, danger);
            }

            mob.gear[4 - piece as usize] = Some(stack);
        }
    }

    fn enchant_gear(&mut self, stack: &mut ItemStack, danger: f32) {
        let power = 5 + (danger * self.random.below(18) as f32) as i32;
        self.enchant_randomly(stack, power);
    }

    pub fn enchant_randomly(&mut self, stack: &mut ItemStack, power: i32) {
        let list = enchanting::choose(&mut self.random, stack.id, power);
        *stack = enchanting::enchanted(stack, &list);
    }

    pub fn build_golem(&mut self, dimension: Dimension, head: BlockPos) {
        let world = self.world(dimension);
        let is = |pos: BlockPos, block: u16| world.block(pos).id() == block;
        if !matches!(world.block(head).id(), blocks::PUMPKIN | blocks::LIT_PUMPKIN) {
            return;
        }

        let (chest, feet) = (head.down(), head.down().down());
        let snow = is(chest, blocks::SNOW) && is(feet, blocks::SNOW);
        let arms = [(1, 0), (0, 1)].into_iter().map(|(x, z)| [chest.offset(x, 0, z), chest.offset(-x, 0, -z)]);
        let mut iron = arms.filter(|arms| arms.iter().all(|arm| is(*arm, blocks::IRON_BLOCK)));
        let iron = iron.next().filter(|_| is(chest, blocks::IRON_BLOCK) && is(feet, blocks::IRON_BLOCK));
        let (kind, extra) = match (snow, iron) {
            (true, _) => (MobKind::SnowMan, Vec::new()),
            (_, Some(arms)) if !rules().missing_mobs.contains(&MobKind::IronGolem) => {
                (MobKind::IronGolem, arms.to_vec())
            }
            _ => return,
        };
        for pos in [head, chest, feet].into_iter().chain(extra) {
            self.change_block(dimension, pos, BlockState::AIR);
        }

        let golem = self.spawn_mob(dimension, feet.middle().raised(0.05), kind);
        let reason = ["BUILD_SNOWMAN", "BUILD_IRONGOLEM"][(kind == MobKind::IronGolem) as usize];
        self.announce(golem, reason);
    }

    pub fn build_wither(&mut self, dimension: Dimension, skull: BlockPos) {
        if self.difficulty == 0 || skull.y < 2 {
            return;
        }

        let world = self.world(dimension);
        let is_skull = |pos: BlockPos| {
            let kind = match world.block_entity(pos) {
                Some(super::block_entity::BlockEntity::Other { data, .. }) => data.int_or("SkullType", 0),
                _ => 0,
            };
            world.block(pos).id() == blocks::SKULL && kind == 1
        };
        let is_sand = |pos: BlockPos| world.block(pos).id() == blocks::SOUL_SAND;
        let shapes = [(1, 0), (0, 1)].into_iter().flat_map(|(x, z)| (-1..=1).map(move |shift| (x, z, shift)));
        let found = shapes.map(|(x, z, shift)| (x, z, skull.offset(x * shift, 0, z * shift))).find(|(x, z, top)| {
            let across = |up: i32| (-1..=1).map(move |side| top.offset(x * side, up, z * side));
            across(0).all(is_skull) && across(-1).all(is_sand) && is_sand(top.offset(0, -2, 0))
        });
        let Some((x, z, top)) = found else {
            return;
        };

        let parts = (0..9).map(|idx| top.offset(x * (idx % 3 - 1), -(idx / 3), z * (idx % 3 - 1)));
        parts.for_each(|pos| {
            self.world_mut(dimension).remove_block_entity(pos);
            self.change_block(dimension, pos, BlockState::AIR);
        });
        self.summon_wither(dimension, top.offset(0, -2, 0).corner() + Vec3::new(0.5, 0.05, 0.5));
    }
}
