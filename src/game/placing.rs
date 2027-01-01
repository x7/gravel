use super::Game;
use super::block_entity::BlockEntity;
use super::cart::CartKind;
use super::mob;
use super::player::GameMode;
use super::plugins::hooks::{Action, Answer};
use super::plugins::wire::Spot;
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::fire;
use crate::item::ItemStack;
use crate::nbt::{Compound, Tag};
use crate::net::serverbound::Placement;
use crate::version::rules;
use crate::version::wire;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Face, SIDES, Vec3};
use crate::world::shapes::door_halves;
use crate::world::{Dimension, World};

pub const BUCKET_CONTENTS: [(i16, u16); 2] = [
    (items::WATER_BUCKET, blocks::FLOWING_WATER),
    (items::LAVA_BUCKET, blocks::FLOWING_LAVA),
];

const HORIZONTAL: [Face; 4] = [Face::South, Face::West, Face::North, Face::East];
const REACH_SQUARED: f64 = 64.0;

pub fn horizontal(index: u8) -> Face {
    HORIZONTAL[index as usize & 3]
}

struct Aim {
    face: Face,
    height: f32,
    yaw: f32,
    eyes: Vec3,
    pos: BlockPos,
}

impl Aim {
    fn facing(&self) -> Face {
        Face::from_yaw(self.yaw)
    }

    fn is_upper(&self) -> bool {
        self.face == Face::Down || self.face != Face::Up && self.height > 0.5
    }

    fn rotation(&self) -> u8 {
        (((self.yaw as f64 + 180.0) * 16.0 / 360.0 + 0.5).floor() as i64 & 15) as u8
    }

    fn towards_player(&self) -> Face {
        let gap = self.eyes - self.pos.corner();
        let close = (gap.x - 0.5).abs() < 2.0 && (gap.z - 0.5).abs() < 2.0;
        match close {
            true if gap.y > 2.0 => Face::Up,
            true if gap.y < 0.0 => Face::Down,
            _ => self.facing().opposite(),
        }
    }

    fn wall_meta(face: Face) -> u8 {
        match face {
            Face::East => 1,
            Face::West => 2,
            Face::South => 3,
            Face::North => 4,
            _ => 5,
        }
    }
}

fn block_for(item: i16) -> Option<u16> {
    let ret = match item {
        items::REEDS => blocks::REEDS,
        items::CAKE => blocks::CAKE,
        items::REPEATER => blocks::UNPOWERED_REPEATER,
        items::COMPARATOR => blocks::UNPOWERED_COMPARATOR,
        items::REDSTONE => blocks::REDSTONE_WIRE,
        items::STRING => blocks::TRIPWIRE,
        items::BREWING_STAND => blocks::BREWING_STAND,
        items::CAULDRON => blocks::CAULDRON,
        items::FLOWER_POT => blocks::FLOWER_POT,
        items::SKULL => blocks::SKULL,
        items::SIGN => blocks::STANDING_SIGN,
        items::BANNER => blocks::STANDING_BANNER,
        items::WOODEN_DOOR => blocks::WOODEN_DOOR,
        items::IRON_DOOR => blocks::IRON_DOOR,
        427..=431 => item as u16 - 234,
        items::BED => blocks::BED,
        _ => return items::as_block(item),
    };

    Some(ret)
}

fn log_axis(face: Face) -> u8 {
    match face {
        Face::Up | Face::Down => 0,
        Face::East | Face::West => 4,
        _ => 8,
    }
}

fn state_for(block: u16, damage: i16, aim: &Aim) -> Option<BlockState> {
    let plain = BlockState::new(block, damage as u8);
    let face = aim.face;
    let upper = (aim.is_upper() && !rules().olden.steps_never_flip) as u8;
    let back = aim.facing().opposite();
    let meta = match block {
        _ if plain.is_stairs() => {
            let facing = match aim.facing() {
                Face::East => 0,
                Face::West => 1,
                Face::South => 2,
                _ => 3,
            };
            facing | upper << 2
        }
        _ if plain.is_slab() => damage as u8 & 7 | upper << 3,
        _ if plain.is_log() && rules().olden.logs_always_stand => damage as u8 & 3,
        _ if plain.is_log() && rules().handling.logs_follow_eyes => damage as u8 & 3 | log_axis(aim.towards_player()),
        _ if plain.is_log() => damage as u8 & 3 | log_axis(face),
        _ if plain.is_leaves() => (rules().basics.placed_leaves)(damage as u8 & 3),
        _ if plain.is_fence_gate() => aim.facing().horizontal_index(),
        _ if plain.is_rail() => 0,
        blocks::HAY_BLOCK => log_axis(face),
        blocks::QUARTZ_BLOCK if damage == 2 => 2 + log_axis(face) / 4,
        blocks::TORCH | blocks::REDSTONE_TORCH | blocks::UNLIT_REDSTONE_TORCH => Aim::wall_meta(face),
        blocks::LADDER if face.is_horizontal() => face.index(),
        blocks::LADDER => return None,
        blocks::CHEST if !rules().basics.chests_turn => 0,
        blocks::CHEST | blocks::TRAPPED_CHEST | blocks::ENDER_CHEST => back.index(),
        blocks::FURNACE | blocks::LIT_FURNACE => back.index(),
        blocks::BROWN_MUSHROOM_BLOCK | blocks::RED_MUSHROOM_BLOCK => rules().handling.mushroom_cap,
        blocks::DISPENSER if rules().handling.simple_dispensers => back.index(),
        blocks::DISPENSER | blocks::DROPPER | blocks::PISTON | blocks::STICKY_PISTON => aim.towards_player().index(),
        blocks::PUMPKIN | blocks::LIT_PUMPKIN if rules().bare.pumpkins_look_away => aim.facing().horizontal_index(),
        blocks::PUMPKIN | blocks::LIT_PUMPKIN | blocks::END_PORTAL_FRAME => back.horizontal_index(),
        blocks::UNPOWERED_REPEATER | blocks::UNPOWERED_COMPARATOR => back.horizontal_index(),
        blocks::ANVIL => (rules().handling.anvil_side)(aim.facing()).horizontal_index() | ((damage as u8 & 3) << 2),
        blocks::HOPPER if face == Face::Up => 0,
        blocks::HOPPER => face.opposite().index(),
        blocks::LEVER if face == Face::Down && rules().olden.levers_never_hang => return None,
        blocks::LEVER => {
            let sideways = match rules().handling.levers_land_anyhow {
                true => rand::random(),
                false => matches!(aim.facing(), Face::East | Face::West),
            };
            match face {
                Face::Up => [5, 6][sideways as usize],
                Face::Down => [7, 0][sideways as usize],
                _ => Aim::wall_meta(face),
            }
        }
        blocks::STONE_BUTTON | blocks::WOODEN_BUTTON if !face.is_horizontal() && !rules().handling.buttons_lie_flat => {
            return None;
        }
        blocks::STONE_BUTTON | blocks::WOODEN_BUTTON if face == Face::Down => 0,
        blocks::STONE_BUTTON | blocks::WOODEN_BUTTON => Aim::wall_meta(face),
        blocks::TRAPDOOR | blocks::IRON_TRAPDOOR if face.is_horizontal() => {
            (face.index() - 2) | (((aim.height > 0.5 && rules().handling.trapdoors_hang_high) as u8) << 3)
        }
        blocks::TRAPDOOR | blocks::IRON_TRAPDOOR => return None,
        blocks::VINE if face.is_horizontal() => 1 << face.opposite().horizontal_index(),
        blocks::VINE => return None,
        blocks::TRIPWIRE_HOOK if face.is_horizontal() => face.horizontal_index(),
        blocks::TRIPWIRE_HOOK => return None,
        blocks::SKULL if face == Face::Down => return None,
        blocks::SKULL => face.index(),
        blocks::STANDING_SIGN | blocks::STANDING_BANNER => {
            return match face {
                Face::Up => Some(BlockState::new(block, aim.rotation())),
                Face::Down => None,
                _ if block == blocks::STANDING_SIGN => Some(BlockState::new(blocks::WALL_SIGN, face.index())),
                _ => Some(BlockState::new(blocks::WALL_BANNER, face.index())),
            };
        }
        blocks::FLOWING_WATER..=blocks::LAVA | blocks::FIRE | blocks::PORTAL | blocks::END_PORTAL => {
            return rules().handling.liquids_are_items.then_some(BlockState::new(block, 0));
        }
        blocks::CAKE | blocks::REEDS | blocks::FLOWER_POT | blocks::CAULDRON | blocks::BREWING_STAND => 0,
        _ => damage as u8 & 15,
    };

    Some(BlockState::new(block, meta))
}

impl World {
    fn has_player_in(&self, bodies: &[Aabb], pos: BlockPos, state: BlockState) -> bool {
        if !state.blocks_movement() {
            return false;
        }

        let shapes = &state.info().shapes;
        let boxes = shapes.get(state.meta() as usize).or(shapes.first());
        let boxes = boxes.into_iter().flatten().map(|shape| Aabb::in_block(pos, shape));

        boxes.into_iter().any(|area| bodies.iter().any(|body| body.intersects(&area)))
    }
}

fn is_quiet(item: i16) -> bool {
    matches!(
        item,
        items::SIGN
            | items::REDSTONE
            | items::BED
            | items::SKULL
            | items::BANNER
            | items::IRON_DOOR
            | items::WOODEN_DOOR
            | 427..=431
    )
}

fn clings_to(block: u16, found: BlockState) -> bool {
    let picky = rules().bare.fluids_hold_anything;
    let upright = BlockState::new(block, 0).is_door() || block == blocks::STANDING_SIGN;

    picky
        && match found.id() {
            blocks::SNOW_LAYER => upright || block == blocks::REDSTONE_WIRE,
            blocks::FIRE => upright,
            _ => false,
        }
}

fn drops_at_once(block: u16) -> bool {
    matches!(block, blocks::TORCH | blocks::REDSTONE_TORCH | blocks::UNPOWERED_REPEATER)
}

impl Game {
    pub fn place(&mut self, id: i32, placement: Placement) {
        let Some(face) = Game::face(placement.face) else {
            return self.use_in_air(id);
        };

        let player = &self.players[&id];
        let pos = placement.pos;
        let dimension = player.body.dimension;
        let near = player.body.pos.distance_squared(pos.center()) < REACH_SQUARED;
        let ready = player.teleporting.is_none() && player.sleeping.is_none();
        let active = near && ready && !player.is_spectator();
        let answer = self.click_block(id, pos, face, active);
        let done = active && self.use_block(id, pos, face, placement.cursor, answer);
        if player_may_peek(self, id) && near {
            self.open_block(id, pos);
        }

        if done {
            return;
        }

        self.show_again(dimension, pos);
        self.world_mut(dimension).resend(pos.side(face));
        let held = self.players[&id].inventory.held_item();
        let usable = held.as_ref().is_some_and(|stack| {
            let long_use = stack.id == items::BOW || items::is_drink(stack.id);
            long_use || items::is_sword(stack.id) || items::food(stack.id).is_some()
        });
        if !usable || answer.item {
            self.resend_held(id);
        }
    }

    fn click_block(&mut self, id: i32, pos: BlockPos, face: Face, active: bool) -> Answer {
        if !active {
            return Answer::default();
        }

        let answer = self.interact(id, Action::UseBlock, Some(pos), Some(face));
        let custom = &mut self.players.get_mut(&id).unwrap().custom;
        custom.clicked = pos;
        custom.answered = Some((self.tick, answer));

        answer
    }

    fn use_block(&mut self, id: i32, pos: BlockPos, face: Face, cursor: [f32; 3], answer: Answer) -> bool {
        let player = &self.players[&id];
        let sneaks = player.sneaking && rules().handling.sneaking_skips_blocks;
        let skips = answer.block || sneaks && player.inventory.held_item().is_some();
        if !skips && self.interact_block(id, pos) {
            return true;
        }

        if answer.item || !self.may_build(id, pos) {
            return false;
        }

        let Some(stack) = self.players[&id].inventory.held_item().clone() else {
            return false;
        };

        self.use_on_block(id, pos, face, &stack) || self.place_item(id, pos, face, cursor[1], &stack)
    }

    fn use_on_block(&mut self, id: i32, pos: BlockPos, face: Face, stack: &ItemStack) -> bool {
        let dimension = self.players[&id].body.dimension;
        let world = self.world(dimension);
        let state = world.block(pos);
        let beside = pos.side(face);
        let done = match stack.id {
            items::FLINT_AND_STEEL | items::FIRE_CHARGE => {
                return self.light(id, pos, beside, stack.id);
            }
            290..=294 => return self.till(id, pos, face),
            items::DYE if stack.damage == 15 => {
                let grown = self.fertilize(dimension, pos, Some(id));
                if grown {
                    self.world_event(dimension, pos, 2005, 0, None);
                }

                grown
            }
            items::DYE if stack.damage == 3 && face.is_horizontal() => {
                let cocoa = BlockState::new(blocks::COCOA, face.opposite().horizontal_index());
                let fits = world.block(beside).is_air() && world.is_supported(beside, cocoa);
                fits && self.may_put(id, &[(beside, cocoa)]) && self.change_block(dimension, beside, cocoa)
            }
            items::WHEAT_SEEDS
            | items::PUMPKIN_SEEDS
            | items::MELON_SEEDS
            | items::CARROT
            | items::POTATO
            | items::NETHER_WART => {
                let crop = Game::seed_block(stack.id).unwrap();
                let fits = face == Face::Up && world.block(beside).is_air() && world.is_supported(beside, crop);
                fits && self.may_put(id, &[(beside, crop)]) && self.change_block(dimension, beside, crop)
            }
            items::SPAWN_EGG => match mob::by_id(stack.damage as i64) {
                Some(kind) => {
                    let name = stack.display_name().map(str::to_string);
                    match state.id() == blocks::MOB_SPAWNER {
                        true => self.fill_spawner(dimension, pos, kind),
                        false => self.hatch(dimension, beside.middle(), kind, name, "SPAWNER_EGG"),
                    }

                    true
                }
                None => false,
            },
            items::ENDER_EYE if state.id() == blocks::END_PORTAL_FRAME && state.meta() & 4 == 0 => {
                self.change_block(dimension, pos, state.with_meta(state.meta() | 4));
                self.fill_end_frame(dimension, pos);
                true
            }
            items::PAINTING | items::ITEM_FRAME => self.may_build(id, beside) && self.hang(id, beside, face, stack.id),
            items::ARMOR_STAND => face != Face::Down && self.place_stand(id, beside),
            items::FIREWORKS => {
                let spot = pos.corner() + Vec3::new(0.5, 1.0, 0.5);
                self.launch_rocket(dimension, spot, stack.with_count(1));
                true
            }
            items::LEAD if state.is_fence() => return self.tie_to_fence(id, pos),
            _ if CartKind::from_item(stack.id).is_some() => self.place_cart(dimension, pos, stack),
            _ => false,
        };
        if done {
            self.players.get_mut(&id).unwrap().use_up_held();
        }

        done
    }

    fn light(&mut self, id: i32, pos: BlockPos, beside: BlockPos, item: i16) -> bool {
        let dimension = self.players[&id].body.dimension;
        let world = self.world(dimension);
        let is_tnt = world.block(pos).id() == blocks::TNT && !rules().basics.digging_lights_tnt;
        if !is_tnt && !world.block(beside).is_air() {
            return false;
        }

        let cause = ["FIREBALL", "FLINT_AND_STEEL"][(item == items::FLINT_AND_STEEL) as usize];
        if !is_tnt && !self.may_ignite(dimension, beside, cause, Some(id), None) {
            return false;
        }

        self.sound(dimension, beside.center(), "fire.ignite", 1.0, 1.0);
        match item {
            items::FLINT_AND_STEEL => self.wear_held(id, 1),
            _ => self.players.get_mut(&id).unwrap().use_up_held(),
        }

        if is_tnt {
            self.change_block(dimension, pos, BlockState::AIR);
            self.prime_tnt(dimension, pos, 80, Some(id));
            return true;
        }

        if self.light_portal(dimension, beside) {
            return true;
        }

        let fire = BlockState::new(blocks::FIRE, 0);
        if self.world(dimension).is_supported(beside, fire) && self.may_put(id, &[(beside, fire)]) {
            self.change_block(dimension, beside, fire);
        }

        true
    }

    fn till(&mut self, id: i32, pos: BlockPos, face: Face) -> bool {
        let dimension = self.players[&id].body.dimension;
        let world = self.world(dimension);
        let state = world.block(pos);
        let result = match (state.id(), state.meta()) {
            (blocks::GRASS, _) | (blocks::DIRT, 0) => BlockState::new(blocks::FARMLAND, 0),
            (blocks::DIRT, 1) => BlockState::new(blocks::DIRT, 0),
            _ => return false,
        };
        if face == Face::Down || !world.block(pos.up()).is_air() {
            return false;
        }

        self.change_block(dimension, pos, result);
        self.sound(dimension, pos.center(), "dig.gravel", 1.0, 0.8);
        if state.id() == blocks::GRASS && rules().early.hoes_find_seeds && self.random.below(8) == 0 {
            self.scatter_item(dimension, pos.up(), ItemStack::new(items::WHEAT_SEEDS, 1, 0));
        }

        self.wear_held(id, 1);

        true
    }

    fn merge_slab(&mut self, id: i32, pos: BlockPos, face: Face, slab: BlockState) -> bool {
        let dimension = self.players[&id].body.dimension;
        let world = self.world(dimension);
        let kind = slab.meta() & 7;
        let matches = |state: BlockState| state.id() == slab.id() && state.meta() & 7 == kind;
        let state = world.block(pos);
        let open = [Face::Up, Face::Down][(state.meta() & 8 != 0) as usize];
        let target = match matches(state) && face == open {
            true => pos,
            false => pos.side(face),
        };
        let beside = target != pos && rules().olden.steps_never_flip;
        if beside || !matches(world.block(target)) {
            return false;
        }

        let double = BlockState::new(slab.id() - 1, kind);

        self.put_block(id, target, double)
    }

    fn stack_snow(&mut self, id: i32, pos: BlockPos, face: Face) -> bool {
        let world = self.world(self.players[&id].body.dimension);
        let is_snow = |pos: BlockPos| {
            let state = world.block(pos);
            state.id() == blocks::SNOW_LAYER && state.meta() < 7
        };
        let target = [pos.side(face), pos][(face == Face::Up && is_snow(pos)) as usize];
        if !is_snow(target) {
            return false;
        }

        let state = world.block(target);

        self.put_block(id, target, state.with_meta(state.meta() + 1))
    }

    fn place_item(&mut self, id: i32, pos: BlockPos, face: Face, height: f32, stack: &ItemStack) -> bool {
        let Some(block) = block_for(stack.id) else {
            return false;
        };

        let wanted = BlockState::new(block, stack.damage as u8);
        if face != Face::Up && (wanted.is_door() || block == blocks::BED) {
            return false;
        }

        let merged = wanted.is_slab() && self.merge_slab(id, pos, face, wanted)
            || block == blocks::SNOW_LAYER && rules().handling.snow_piles_up && self.stack_snow(id, pos, face);
        if merged {
            return true;
        }

        let player = &self.players[&id];
        let world = self.world(player.body.dimension);
        let replaces = world.block(pos).is_replaceable() && !clings_to(block, world.block(pos));
        let (target, face) = match replaces {
            true => (pos, Face::Up),
            false => (pos.side(face), face),
        };
        let found = world.block(target);
        let fits = found.is_replaceable() && !clings_to(block, found);
        if !(0..rules().build_height).contains(&target.y) || !fits {
            return false;
        }

        let topmost = target.y == rules().build_height - 1 && !rules().early.solid_to_the_top;
        if topmost && wanted.is_solid() {
            return false;
        }

        let aim = Aim {
            face,
            height,
            yaw: player.body.yaw,
            eyes: player.eyes(),
            pos: target,
        };
        match block {
            blocks::BED => self.place_bed(id, target, &aim),
            blocks::DOUBLE_PLANT => {
                let lower = BlockState::new(block, stack.damage as u8 & 7);
                self.put_pair(id, target, lower, target.up(), BlockState::new(block, 8))
            }
            _ if BlockState::new(block, 0).is_door() => self.place_door(id, target, block, &aim),
            _ => self.place_plain(id, target, block, stack, aim),
        }
    }

    fn place_plain(&mut self, id: i32, pos: BlockPos, block: u16, stack: &ItemStack, aim: Aim) -> bool {
        let dimension = self.players[&id].body.dimension;
        let world = self.world(dimension);
        let anyhow = rules().bare.fluids_hold_anything && !world.block(pos).is_air();
        let clicked = aim.face;
        let sides = [clicked].into_iter().chain(SIDES).chain([Face::Up]);
        let finds_wall = block == blocks::STONE_BUTTON && rules().early.switches_land_anyhow;
        let tries_all = matches!(block, blocks::TORCH | blocks::REDSTONE_TORCH) || finds_wall;
        let damage = [stack.damage, 0][rules().olden.plain_blocks.contains(&block) as usize];
        let mut states = sides
            .take([1, 6][tries_all as usize])
            .filter_map(|face| state_for(block, damage, &Aim { face, ..aim }))
            .chain((block == blocks::LEVER && rules().early.switches_land_anyhow).then_some(BlockState::new(block, 0)))
            .chain(anyhow.then_some(BlockState::new(block, 0)));
        let mushroom = matches!(block, blocks::BROWN_MUSHROOM | blocks::RED_MUSHROOM);
        let sprouts = mushroom && rules().olden.mushrooms_sprout_in_light && world.block(pos.down()).is_cube();
        let holds = |state: &BlockState| sprouts || anyhow || world.is_supported(pos, *state);
        let Some(state) = states.find(|state| holds(state) && world.fits_on_ground(pos, *state)) else {
            return false;
        };

        let is_chest = matches!(block, blocks::CHEST | blocks::TRAPPED_CHEST);
        if is_chest && !world.has_room_for_chest(pos, block) {
            return false;
        }

        if !self.put_block(id, pos, state) {
            return false;
        }

        self.add_block_entity(id, pos, state, stack, &aim);
        if is_chest && rules().basics.chests_turn {
            self.align_chests(dimension, pos, state);
        }

        match block {
            blocks::PUMPKIN | blocks::LIT_PUMPKIN => self.build_golem(dimension, pos),
            blocks::SKULL if stack.damage == 1 => self.build_wither(dimension, pos),
            _ if state.is_rail() => self.join_rails(dimension, pos),
            _ => {}
        }

        if anyhow && drops_at_once(block) {
            self.drop_if_loose(dimension, pos);
        }

        true
    }

    fn put_block(&mut self, id: i32, pos: BlockPos, state: BlockState) -> bool {
        let dimension = self.players[&id].body.dimension;
        let bodies = self.living_in(dimension, |body| body.pos.distance_squared(pos.center()) < 36.0);
        let bodies: Vec<Aabb> = bodies.into_iter().map(|id| self.body(id).unwrap().aabb()).collect();
        let free = !self.world(dimension).has_player_in(&bodies, pos, state);
        let free =
            fire!(self, "can_build", Spot(dimension, pos), state.id() as i32, free).map_or(free, |reply| reply.truth());
        if !free || !self.may_build(id, pos) || !self.may_put(id, &[(pos, state)]) {
            return false;
        }

        self.change_block(dimension, pos, state);
        self.placed(id, pos, state);

        true
    }

    fn placed(&mut self, id: i32, pos: BlockPos, state: BlockState) {
        let used = self.players[&id].inventory.held_item().as_ref().map(|stack| stack.id);
        used.into_iter().for_each(|item| self.count_item(id, "useItem", item, 1));
        let player = self.players.get_mut(&id).unwrap();
        player.use_up_held();
        let dimension = player.body.dimension;
        if used.is_some_and(is_quiet) {
            return;
        }

        let noise = state.noise();
        self.sound(dimension, pos.center(), noise.placing, (noise.volume + 1.0) / 2.0, noise.pitch * 0.8);
    }

    fn put_pair(&mut self, id: i32, first: BlockPos, one: BlockState, second: BlockPos, two: BlockState) -> bool {
        let dimension = self.players[&id].body.dimension;
        let world = self.world(dimension);
        let firm = world.is_solid_top(first.down()) || one.id() == blocks::DOUBLE_PLANT;
        let soil = matches!(world.block(first.down()).id(), blocks::GRASS | blocks::DIRT | blocks::FARMLAND);
        let fits = firm && (soil || one.id() != blocks::DOUBLE_PLANT);
        if !fits || !world.block(second).is_replaceable() || !self.may_build(id, second) {
            return false;
        }

        if !self.may_put(id, &[(first, one), (second, two)]) {
            return false;
        }

        self.set_quietly(dimension, first, one);
        self.set_quietly(dimension, second, two);
        self.notify_around(dimension, first);
        self.notify_around(dimension, second);
        self.placed(id, first, one);

        true
    }

    fn place_bed(&mut self, id: i32, pos: BlockPos, aim: &Aim) -> bool {
        let facing = aim.facing();
        let head = pos.side(facing);
        let world = self.world(self.players[&id].body.dimension);
        let meta = facing.horizontal_index();
        let (lower, upper) = (BlockState::new(blocks::BED, meta), BlockState::new(blocks::BED, meta | 8));

        world.is_solid_top(head.down()) && self.put_pair(id, pos, lower, head, upper)
    }

    fn place_door(&mut self, id: i32, pos: BlockPos, block: u16, aim: &Aim) -> bool {
        let world = self.world(self.players[&id].body.dimension);
        let facing = aim.facing();
        let (right, left) = (pos.side(facing.clockwise()), pos.side(facing.clockwise().opposite()));
        let cubes = |pos: BlockPos| world.block(pos).is_cube() as i32 + world.block(pos.up()).is_cube() as i32;
        let door = |pos: BlockPos| world.block(pos).id() == block;
        let hinge = door(left) && !door(right) || cubes(right) > cubes(left);
        let halves = door_halves(facing.clockwise().horizontal_index(), hinge);
        let [lower, upper] = halves.map(|meta| BlockState::new(block, meta));

        self.put_pair(id, pos, lower, pos.up(), upper)
    }

    fn align_chests(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState) {
        let world = self.world(dimension);
        let Some(side) = SIDES.into_iter().find(|side| world.block(pos.side(*side)).id() == state.id()) else {
            return;
        };

        let other = world.block(pos.side(side));
        let across =
            |meta: u8| Face::from_index(meta as i32).is_some_and(|face| face != side && face != side.opposite());
        let meta = match (across(state.meta()), across(other.meta())) {
            (true, _) => state.meta(),
            (_, true) => other.meta(),
            _ => side.clockwise().index(),
        };
        self.set_quietly(dimension, pos, state.with_meta(meta));
        self.set_quietly(dimension, pos.side(side), state.with_meta(meta));
    }

    fn add_block_entity(&mut self, id: i32, pos: BlockPos, state: BlockState, stack: &ItemStack, aim: &Aim) {
        let name = stack.display_name().map(str::to_string);
        let Some(mut entity) = BlockEntity::for_block(state.id(), name) else {
            return;
        };

        if let BlockEntity::Other { data, .. } = &mut entity {
            fill_data(data, state, stack, aim);
        }

        let dimension = self.players[&id].body.dimension;
        let packet = entity.packet(pos);
        self.world_mut(dimension).set_block_entity(pos, entity);
        if let Some(packet) = packet {
            self.send_later(dimension, pos, packet);
        }

        if matches!(state.id(), blocks::STANDING_SIGN | blocks::WALL_SIGN) {
            let player = self.players.get_mut(&id).unwrap();
            player.open_sign = Some(pos);
            player.send(wire().block_change(pos, state));
            player.send(wire().open_sign(pos));
        }
    }

    pub fn send_later(&mut self, dimension: Dimension, pos: BlockPos, packet: bytes::Bytes) {
        let state = self.world(dimension).block(pos);
        self.send_near(dimension, pos.center(), 128.0, None, wire().block_change(pos, state));
        self.send_near(dimension, pos.center(), 128.0, None, packet);
    }

    pub fn pour_bucket(&mut self, dimension: Dimension, pos: BlockPos, block: u16) {
        if dimension == Dimension::Nether && block == blocks::FLOWING_WATER {
            return self.fizz(dimension, pos);
        }

        let current = self.world(dimension).block(pos);
        if !current.is_air() && !current.is_liquid() {
            self.destroy_block(dimension, pos);
        }

        self.change_block(dimension, pos, BlockState::new(block, 0));
    }
}

fn player_may_peek(game: &Game, id: i32) -> bool {
    game.players[&id].mode == GameMode::Spectator
}

fn fill_data(data: &mut Compound, state: BlockState, stack: &ItemStack, aim: &Aim) {
    match state.id() {
        blocks::SKULL => {
            data.set("SkullType", stack.damage as i8);
            let turned = (aim.rotation() + 8) & 15;
            data.set("Rot", [0, turned as i8][(state.meta() == 1) as usize]);
            if let Some(owner) = stack.tag.as_ref().and_then(|tag| tag.get("SkullOwner")) {
                set_owner(data, owner);
            }
        }
        blocks::STANDING_BANNER | blocks::WALL_BANNER => {
            data.set("Base", stack.damage as i32);
            let inner = stack.tag.as_ref().and_then(|tag| tag.compound("BlockEntityTag"));
            if let Some(patterns) = inner.and_then(|inner| inner.get("Patterns")) {
                data.set("Patterns", patterns.clone());
            }
        }
        _ => {}
    }
}

fn set_owner(data: &mut Compound, owner: &Tag) {
    let name = match owner {
        Tag::String(name) => Some(name.as_str()),
        other => other.as_compound().and_then(|owner| owner.string("Name")),
    };

    match (rules().people_by_name, owner) {
        (true, _) => data.set("ExtraType", name.unwrap_or("")),
        (false, Tag::String(name)) => data.set("Owner", Compound::new().with("Name", name.as_str())),
        (false, owner) => data.set("Owner", owner.clone()),
    }
}

impl World {
    fn has_room_for_chest(&self, pos: BlockPos, block: u16) -> bool {
        let same = |pos: BlockPos| self.block(pos).id() == block;
        let beside: Vec<BlockPos> = SIDES.iter().map(|side| pos.side(*side)).filter(|pos| same(*pos)).collect();
        let is_double = |chest: &BlockPos| SIDES.iter().any(|side| same(chest.side(*side)));

        beside.len() < 2 && !beside.iter().any(is_double)
    }
}
