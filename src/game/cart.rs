use super::Game;
use super::combat::Damage;
use super::containers::Sink;
use super::entity::{Body, EntityKind, Wobble};
use super::explosion::Blast;
use super::physics::slide;
use super::rails::{edge, exits};
use crate::data::blocks::{self, BlockState};
use crate::data::items;
use crate::item::{ItemStack, Slot};
use crate::nbt::Compound;
use crate::net::packets::{Field, Meta, Metadata};
use crate::version::{rules, wire};
use crate::world::position::{BlockPos, Vec3};
use crate::world::{Dimension, World};

const TOP_SPEED: f64 = 0.4;
const SLOPE_PULL: f64 = 0.007_812_5;
const FUEL_PER_COAL: i32 = 3600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CartKind {
    Empty,
    Chest,
    Furnace,
    Tnt,
    Spawner,
    Hopper,
    Command,
}

pub struct Cart {
    pub kind: CartKind,
    pub wobble: Wobble,
    pub slots: Vec<Slot>,
    pub fuel: i32,
    pub fuse: i32,
    pub push: Vec3,
    pub enabled: bool,
    pub cooldown: i32,
    pub data: Compound,
}

const KINDS: [(CartKind, &str, i16, u16); 7] = [
    (CartKind::Empty, "MinecartRideable", items::MINECART, blocks::AIR),
    (CartKind::Chest, "MinecartChest", items::CHEST_MINECART, blocks::CHEST),
    (CartKind::Furnace, "MinecartFurnace", items::FURNACE_MINECART, blocks::FURNACE),
    (CartKind::Tnt, "MinecartTNT", items::TNT_MINECART, blocks::TNT),
    (CartKind::Spawner, "MinecartSpawner", items::MINECART, blocks::MOB_SPAWNER),
    (CartKind::Hopper, "MinecartHopper", items::HOPPER_MINECART, blocks::HOPPER),
    (CartKind::Command, "MinecartCommandBlock", items::COMMAND_BLOCK_MINECART, blocks::COMMAND_BLOCK),
];

impl CartKind {
    pub fn from_name(name: &str) -> Option<CartKind> {
        let named = KINDS.iter().find(|entry| entry.1.eq_ignore_ascii_case(name));

        named.map(|entry| entry.0).filter(|kind| kind.exists())
    }

    pub fn from_number(number: i64) -> CartKind {
        [CartKind::Empty, CartKind::Chest, CartKind::Furnace][number.clamp(0, 2) as usize]
    }

    fn exists(self) -> bool {
        let numbered = matches!(self, CartKind::Empty | CartKind::Chest | CartKind::Furnace);

        items::exists(KINDS[self as usize].2) && (numbered || !rules().carts_saved_by_number)
    }

    pub fn from_item(item: i16) -> Option<CartKind> {
        KINDS.iter().find(|entry| entry.2 == item).map(|entry| entry.0)
    }

    pub fn name(self) -> &'static str {
        KINDS[self as usize].1
    }

    fn block(self) -> u16 {
        KINDS[self as usize].3
    }

    fn slot_count(self) -> usize {
        match self {
            CartKind::Chest => 27,
            CartKind::Hopper => 5,
            _ => 0,
        }
    }
}

impl Cart {
    pub fn new(kind: CartKind) -> Self {
        Cart {
            kind,
            wobble: Wobble::default(),
            slots: vec![None; kind.slot_count()],
            fuel: 0,
            fuse: -1,
            push: Vec3::ZERO,
            enabled: true,
            cooldown: 0,
            data: Compound::new(),
        }
    }

    pub fn metadata(&self) -> Metadata {
        let mut ret = self.wobble.metadata();
        match self.kind {
            CartKind::Furnace => ret.push((Field::CartFuel, Meta::Byte((self.fuel > 0) as i8))),
            CartKind::Command => {
                ret.push((Field::CartCommand, Meta::Text(self.data.string("Command").unwrap_or("").to_string())));
                ret.push((Field::CartOutput, Meta::Text(self.data.string("LastOutput").unwrap_or("\"\"").to_string())));
            }
            _ => {}
        }

        ret
    }

    pub fn loot(&self) -> Vec<ItemStack> {
        let block = self.kind.block();
        let inner = !matches!(self.kind, CartKind::Empty | CartKind::Spawner | CartKind::Command);
        let shell = ItemStack::new(items::MINECART, 1, 0);

        [shell].into_iter().chain(inner.then(|| ItemStack::new(block as i16, 1, 0))).collect()
    }
}

fn rail_under(world: &World, body: &Body) -> Option<(BlockPos, BlockState)> {
    let pos = body.block();

    [pos.down(), pos].into_iter().map(|pos| (pos, world.block(pos))).find(|(_, state)| state.is_rail())
}

fn along_rail(pos: BlockPos, state: BlockState, spot: Vec3) -> Vec3 {
    let [from, to] = exits(state).map(|exit| edge(pos, exit));
    let line = to - from;
    let flat = line.x * line.x + line.z * line.z;
    let progress = ((spot.x - from.x) * line.x + (spot.z - from.z) * line.z) / flat;

    from + line * progress.clamp(0.0, 1.0)
}

fn flat(motion: Vec3) -> Vec3 {
    Vec3::new(motion.x, 0.0, motion.z)
}

impl Game {
    pub fn tick_cart(&mut self, id: i32) {
        let entity = self.entities.get_mut(&id).unwrap();
        let before = entity.body.pos;
        entity.body.motion.y -= 0.04;
        if let EntityKind::Cart(cart) = &mut entity.kind {
            cart.wobble.settle();
        }

        let (entity, world) = self.entity_and_world(id);
        let rail = rail_under(world, &entity.body);
        match rail {
            Some((pos, state)) => self.follow_rail(id, pos, state),
            None => self.roll_freely(id),
        }

        let Some(entity) = self.entities.get_mut(&id).filter(|entity| !entity.body.removed) else {
            return;
        };

        let step = entity.body.pos - before;
        if step.horizontal() > 0.03 {
            entity.body.yaw = step.z.atan2(step.x).to_degrees() as f32;
        }

        self.bump_cart(id);
        self.work_cart(id, rail);
    }

    fn roll_freely(&mut self, id: i32) {
        let (entity, world) = self.entity_and_world(id);
        let motion = &mut entity.body.motion;
        motion.x = motion.x.clamp(-TOP_SPEED, TOP_SPEED);
        motion.z = motion.z.clamp(-TOP_SPEED, TOP_SPEED);
        if entity.body.on_ground {
            entity.body.motion = entity.body.motion * 0.5;
        }

        slide(world, entity, 0.0);
        if !entity.body.on_ground {
            entity.body.motion = entity.body.motion * 0.95;
        }
    }

    fn follow_rail(&mut self, id: i32, pos: BlockPos, state: BlockState) {
        let steer = self.entities[&id].body.rider.and_then(|rider| self.players.get(&rider));
        let steer = steer.map(|player| (player.steer.1, player.body.yaw));
        let (entity, world) = self.entity_and_world(id);
        let has_rider = entity.body.rider.is_some();
        let ends = exits(state);
        let [from, to] = ends.map(|exit| edge(pos, exit));
        entity.body.fall_distance = 0.0;
        entity.body.on_ground = true;
        let mut motion = flat(entity.body.motion);
        let climb = ends[0].1 != ends[1].1;
        if climb {
            let downhill = [flat(to - from), flat(from - to)][(ends[1].1 > ends[0].1) as usize];
            motion += downhill.normalized() * SLOPE_PULL;
        }

        let line = flat(to - from).normalized();
        let speed = motion.length().min(2.0);
        let forward = motion.x * line.x + motion.z * line.z >= 0.0;
        motion = line * [-speed, speed][forward as usize];
        if let Some((_, yaw)) = steer.filter(|(ahead, _)| *ahead > 0.0 && speed < 0.1) {
            motion += Vec3::looking(yaw, 0.0) * 0.1;
        }

        let golden = state.id() == blocks::GOLDEN_RAIL;
        let powered = state.meta() & 8 != 0;
        if golden && !powered {
            motion = motion * [0.5, 0.0][(motion.length() < 0.03) as usize];
        }

        let start = along_rail(pos, state, entity.body.pos);
        entity.body.pos = start.raised([0.0, 1.0][climb as usize]);
        let share = [1.0, 0.75][has_rider as usize];
        let step = Vec3::new(
            (motion.x * share).clamp(-TOP_SPEED, TOP_SPEED),
            0.0,
            (motion.z * share).clamp(-TOP_SPEED, TOP_SPEED),
        );
        let moved = world.slide(entity.body.aabb(), step);
        entity.body.pos += moved;
        motion.x *= (moved.x == step.x) as i32 as f64;
        motion.z *= (moved.z == step.z) as i32 as f64;
        entity.body.pos.y = start.y;
        self.leave_rail_piece(id, pos, start, motion);
        self.apply_rail_drag(id, has_rider);
        if golden && powered {
            self.boost(id, pos, line);
        }
    }

    fn leave_rail_piece(&mut self, id: i32, pos: BlockPos, start: Vec3, mut motion: Vec3) {
        let (entity, world) = self.entity_and_world(id);
        let now = BlockPos::containing(entity.body.pos.raised(0.1));
        let under = [now.up(), now, now.down()].into_iter().find(|spot| world.block(*spot).is_rail());
        if let Some(rail) = under {
            entity.body.pos.y = along_rail(rail, world.block(rail), entity.body.pos).y;
        }

        let speed = motion.length();
        if speed > 0.0 {
            let gained = (start.y - entity.body.pos.y) * 0.05;
            motion = motion * ((speed + gained).max(0.0) / speed);
        }

        let (dx, dz) = (now.x - pos.x, now.z - pos.z);
        if (dx, dz) != (0, 0) {
            motion = Vec3::new(dx as f64, 0.0, dz as f64).normalized() * motion.length();
        }

        entity.body.motion = motion;
    }

    fn apply_rail_drag(&mut self, id: i32, has_rider: bool) {
        let entity = self.entities.get_mut(&id).unwrap();
        let EntityKind::Cart(cart) = &mut entity.kind else {
            return;
        };

        let push = cart.push;
        if cart.kind == CartKind::Furnace && push.length() > 0.01 {
            entity.body.motion = entity.body.motion * 0.8 + push.normalized() * 0.04;
            let heading = flat(entity.body.motion);
            cart.push = [push, heading][(heading.length() > 0.01) as usize];
        }

        let loaded = cart.slots.iter().flatten().count() > 0;
        let drag = match (has_rider || loaded, cart.kind) {
            (true, _) | (_, CartKind::Chest | CartKind::Hopper) => 0.997,
            (_, CartKind::Furnace) => 0.98,
            _ => 0.96,
        };
        entity.body.motion = entity.body.motion * drag;
    }

    fn boost(&mut self, id: i32, pos: BlockPos, line: Vec3) {
        let (entity, world) = self.entity_and_world(id);
        let motion = entity.body.motion;
        let speed = motion.length();
        if speed > 0.01 {
            entity.body.motion += motion * (rules().early.rail_push / speed);
            return;
        }

        let beside = |sign: f64| world.block(BlockPos::containing(pos.center() + line * sign)).is_cube();
        match (beside(-1.0), beside(1.0)) {
            (true, false) => entity.body.motion = line * 0.02,
            (false, true) => entity.body.motion = line * -0.02,
            _ => {}
        }
    }

    fn bump_cart(&mut self, id: i32) {
        let body = &self.entities[&id].body;
        let (dimension, rider, moving) = (body.dimension, body.rider, body.motion.horizontal() > 0.1);
        let area = body.aabb().grown(0.2, 0.0, 0.2);
        let empty = matches!(&self.entities[&id].kind, EntityKind::Cart(cart) if cart.kind == CartKind::Empty);
        let near = self.living_in(dimension, |other| Some(other.id) != rider && other.aabb().intersects(&area));
        let carts = self.entities.values().filter(|other| {
            let is_cart = matches!(other.kind, EntityKind::Cart(_)) && other.body.id != id;
            is_cart && other.body.dimension == dimension && other.body.aabb().intersects(&area)
        });
        let carts: Vec<i32> = carts.map(|other| other.body.id).collect();
        for other in near {
            let free = self.body(other).unwrap().vehicle.is_none();
            let is_mob = self.entities.contains_key(&other);
            if is_mob && free && moving && empty && rider.is_none() {
                return self.mount(other, id);
            }

            if free {
                self.shove_from(id, other, 0.05);
            }
        }

        for other in carts {
            self.shove_from(id, other, 0.05);
            self.shove_from(other, id, 0.05);
        }
    }

    pub fn shove_from(&mut self, id: i32, other: i32, strength: f64) {
        let gap = flat(self.body(id).unwrap().pos - self.body(other).unwrap().pos);
        let distance = gap.length();
        if distance > 0.01 {
            self.body_mut(id).unwrap().motion += gap * (strength / distance.max(1.0) / distance);
        }
    }

    fn work_cart(&mut self, id: i32, rail: Option<(BlockPos, BlockState)>) {
        let entity = self.entities.get_mut(&id).unwrap();
        let dimension = entity.body.dimension;
        let EntityKind::Cart(cart) = &mut entity.kind else {
            return;
        };

        let kind = cart.kind;
        cart.cooldown = (cart.cooldown - 1).max(0);
        cart.fuel = (cart.fuel - 1).max(0);
        if cart.fuel == 0 {
            cart.push = Vec3::ZERO;
        }

        match rail {
            Some((pos, state)) if state.id() == blocks::DETECTOR_RAIL && state.meta() & 8 == 0 => {
                self.press_rail(dimension, pos, state);
            }
            Some((pos, state)) if state.id() == blocks::ACTIVATOR_RAIL => {
                self.activate_cart(id, pos, state.meta() & 8 != 0);
            }
            _ => {}
        }

        match kind {
            CartKind::Tnt => self.burn_cart_fuse(id),
            CartKind::Hopper => self.fill_hopper_cart(id),
            CartKind::Spawner => self.tick_cart_spawner(id),
            _ => {}
        }
    }

    fn activate_cart(&mut self, id: i32, pos: BlockPos, powered: bool) {
        let entity = self.entities.get_mut(&id).unwrap();
        let (dimension, spot, rider) = (entity.body.dimension, entity.body.pos, entity.body.rider);
        let EntityKind::Cart(cart) = &mut entity.kind else {
            return;
        };

        cart.enabled = !powered;
        if !powered {
            return;
        }

        match cart.kind {
            CartKind::Empty => {
                if let Some(rider) = rider {
                    self.dismount(rider);
                }
            }
            CartKind::Tnt if cart.fuse < 0 => {
                cart.fuse = 80;
                self.send_viewers(id, false, wire().status(id, 10));
                self.sound(dimension, spot, "game.tnt.primed", 1.0, 1.0);
            }
            CartKind::Command if cart.cooldown == 0 => {
                cart.cooldown = 4;
                let command = cart.data.string("Command").unwrap_or("").to_string();
                self.run_block_command(dimension, pos, &command);
            }
            _ => {}
        }
    }

    fn burn_cart_fuse(&mut self, id: i32) {
        let entity = self.entities.get_mut(&id).unwrap();
        let EntityKind::Cart(cart) = &mut entity.kind else {
            return;
        };

        cart.fuse -= (cart.fuse > 0) as i32;
        if cart.fuse == 0 {
            self.blow_up_cart(id);
        }
    }

    fn blow_up_cart(&mut self, id: i32) {
        let speed = self.entities[&id].body.motion.horizontal().min(5.0);
        let extra = self.random.double() * 1.5 * speed;
        let body = &mut self.entities.get_mut(&id).unwrap().body;
        body.removed = true;
        let (dimension, spot) = (body.dimension, body.pos);
        self.explode(Blast {
            dimension,
            spot,
            power: 4.0 + extra as f32,
            fire: false,
            breaks: true,
            source: None,
            by: Some(id),
        });
    }

    fn fill_hopper_cart(&mut self, id: i32) {
        let entity = &self.entities[&id];
        let EntityKind::Cart(cart) = &entity.kind else {
            return;
        };

        if !cart.enabled || cart.cooldown > 0 {
            return;
        }

        let (dimension, pos) = (entity.body.dimension, BlockPos::containing(entity.body.pos.raised(0.5)));
        let pulled = self.pull_in(dimension, pos, Sink::Cart(id));
        let entity = self.entities.get_mut(&id).unwrap();
        if let EntityKind::Cart(cart) = &mut entity.kind {
            cart.cooldown = [0, 4][pulled as usize];
        }
    }

    pub fn use_cart(&mut self, id: i32, target: i32) {
        let held = self.players[&id].inventory.held_id();
        let pos = self.players[&id].body.pos;
        let entity = self.entities.get_mut(&target).unwrap();
        let away = flat(entity.body.pos - pos);
        let EntityKind::Cart(cart) = &mut entity.kind else {
            return;
        };

        match cart.kind {
            CartKind::Empty => self.mount(id, target),
            CartKind::Furnace => {
                cart.push = away;
                if held != items::COAL {
                    return;
                }

                cart.fuel += FUEL_PER_COAL;
                self.players.get_mut(&id).unwrap().use_up_held();
            }
            CartKind::Chest | CartKind::Hopper => self.open_entity(id, target),
            _ => {}
        }
    }

    pub fn place_cart(&mut self, dimension: Dimension, pos: BlockPos, item: &ItemStack) -> bool {
        let state = self.world(dimension).block(pos);
        let Some(kind) = CartKind::from_item(item.id).filter(|_| state.is_rail()) else {
            return false;
        };

        let [from, to] = exits(state).map(|exit| edge(pos, exit));
        let spot = match rules().handling.carts_start_high {
            true => pos.corner() + Vec3::new(0.5, 0.5, 0.5),
            false => (from + to) * 0.5,
        };
        let id = self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Cart(Box::new(Cart::new(kind))));
        self.entities.get_mut(&id).unwrap().body.name = item.display_name().map(str::to_string);
        crate::fire!(self, "vehicle_create", id);

        true
    }

    pub fn break_cart(&mut self, id: i32, damage: &Damage, creative: bool) {
        let entity = self.entities.get_mut(&id).unwrap();
        let (dimension, pos) = (entity.body.dimension, entity.body.block());
        let burning = matches!(damage.cause, super::combat::Cause::Explosion);
        let EntityKind::Cart(cart) = &mut entity.kind else {
            return;
        };

        if cart.kind == CartKind::Tnt && burning {
            return self.blow_up_cart(id);
        }

        let mut loot: Vec<ItemStack> = cart.slots.iter_mut().filter_map(Option::take).collect();
        if !creative {
            loot.extend(cart.loot());
        }

        entity.body.removed = true;
        if self.level.rule("doEntityDrops") {
            loot.into_iter().for_each(|stack| self.scatter_item(dimension, pos, stack));
        }
    }
}
