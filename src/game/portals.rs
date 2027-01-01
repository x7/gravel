use super::Game;
use super::entity::EntityKind;
use super::mob::MobKind;
use super::plugins::wire::{Place, spots_tag};
use crate::data::blocks::{self, BlockState};
use crate::nbt::Tag;
use crate::version::rules;
use crate::world::position::{BlockPos, ChunkPos, FACES, Face, Vec3};
use crate::world::{Dimension, World};
use crate::{fire, refused};

const SEARCH: i32 = 32;

fn portal(side: u8) -> BlockState {
    BlockState::new(blocks::PORTAL, [0, side][rules().portals_know_their_side as usize])
}

impl World {
    fn frame_bottom(&self, pos: BlockPos, along: Face) -> Option<(BlockPos, i32, i32)> {
        let open = |pos: BlockPos| matches!(self.block(pos).id(), blocks::AIR | blocks::FIRE | blocks::PORTAL);
        let solid = |pos: BlockPos| self.block(pos).id() == blocks::OBSIDIAN;
        let mut corner = pos;
        (0..21).take_while(|_| open(corner.down())).count();
        for _ in 0..21 {
            corner = [corner, corner.down()][open(corner.down()) as usize];
        }

        for _ in 0..21 {
            let next = corner.side(along.opposite());
            corner = [corner, next][(open(next) && solid(next.down())) as usize];
        }

        let step = |across: i32, up: i32| {
            let (x, _, z) = along.offset();
            corner.offset(x * across, up, z * across)
        };
        let width = (0..22).take_while(|across| open(step(*across, 0)) && solid(step(*across, -1))).count() as i32;
        let height = (0..22).take_while(|up| (0..width).all(|across| open(step(across, *up)))).count() as i32;
        let sides = (0..height).all(|up| solid(step(-1, up)) && solid(step(width, up)));
        let top = (0..width).all(|across| solid(step(across, height)));

        let [widest, tallest] = rules().biggest_portal;

        (sides && top && (2..=widest).contains(&width) && (3..=tallest).contains(&height))
            .then_some((corner, width, height))
    }
}

const PORTALS: [u16; 2] = [blocks::PORTAL, blocks::END_PORTAL];

impl Game {
    pub fn light_portal(&mut self, dimension: Dimension, pos: BlockPos) -> bool {
        if dimension == Dimension::End || self.worlds.len() < 2 || !self.config.world.nether {
            return false;
        }

        for (along, meta) in [(Face::East, 1), (Face::South, 2)] {
            let Some((corner, width, height)) = self.world(dimension).frame_bottom(pos, along) else {
                continue;
            };

            let (x, _, z) = along.offset();
            let cells =
                (0..width * height).map(|cell| corner.offset(x * (cell % width), cell / width, z * (cell % width)));
            let cells: Vec<BlockPos> = cells.collect();
            if refused!(self, "portal_create", spots_tag(dimension, &cells), "FIRE") {
                return false;
            }

            for spot in cells {
                self.set_quietly(dimension, spot, portal(meta));
            }

            return true;
        }

        false
    }

    pub fn lure_pigman(&mut self, dimension: Dimension, pos: BlockPos) {
        let allowed = rules().wild.pigmen_leave_portals && self.level.rule("doMobSpawning");
        if !allowed || dimension != Dimension::Overworld || self.random.below(2000) >= self.difficulty as i32 {
            return;
        }

        let world = self.world(dimension);
        let mut ground = pos;
        while world.block(ground).id() == blocks::PORTAL {
            ground = ground.down();
        }

        if !world.is_solid_top(ground) {
            return;
        }

        let spot = ground.up().middle();
        let pigman = self.wild_mob(dimension, spot, MobKind::PigZombie);
        let id = self.spawn(dimension, spot, Vec3::ZERO, EntityKind::Mob(Box::new(pigman)));
        self.entities.get_mut(&id).unwrap().body.portal_cooldown = 100;
        self.announce(id, "NETHER_PORTAL");
    }

    pub fn portal_holds(&self, dimension: Dimension, pos: BlockPos) -> bool {
        let world = self.world(dimension);
        let beyond = |face: Face| world.block(pos.side(face)).id() == blocks::PORTAL;
        let turned = match world.block(pos).meta() {
            0 => beyond(Face::North) || beyond(Face::South),
            meta => meta == 2,
        };
        let along = [Face::East, Face::South][turned as usize];
        let fits = |face: &Face| {
            let beside = world.block(pos.side(*face)).id();
            let in_plane = matches!(face, Face::Up | Face::Down) || *face == along || *face == along.opposite();
            !in_plane || matches!(beside, blocks::PORTAL | blocks::OBSIDIAN)
        };

        FACES.iter().all(fits)
    }

    pub fn tick_portal(&mut self, id: i32) {
        let body = self.body(id).unwrap();
        let world = self.world(body.dimension);
        let touched = body.touched().blocks().map(|pos| world.block(pos).id());
        let block = touched.filter(|id| PORTALS.contains(id)).last().unwrap_or(blocks::AIR);
        if self.wants("portal_enter") && block != blocks::AIR {
            fire!(self, "portal_enter", id, self.body(id).unwrap().place());
        }

        if block == blocks::END_PORTAL {
            return self.enter_end_portal(id);
        }

        if rules().early.one_world {
            return;
        }

        let creative = self.players.get(&id).is_some_and(|player| !player.mode.is_vulnerable());
        let needed = match (self.players.contains_key(&id), creative) {
            (true, false) => 80,
            _ => 1,
        };
        let body = self.body_mut(id).unwrap();
        if block != blocks::PORTAL {
            body.portal_ticks = (body.portal_ticks - 4).max(0);
            body.portal_cooldown = (body.portal_cooldown - 1).max(0);
            return;
        }

        if body.portal_cooldown > 0 {
            body.portal_cooldown = 20;
            return;
        }

        body.portal_ticks += 1;
        if body.portal_ticks < needed {
            return;
        }

        body.portal_ticks = 0;
        body.portal_cooldown = 100;
        self.enter_nether_portal(id);
    }

    fn enter_nether_portal(&mut self, id: i32) {
        let body = self.body(id).unwrap();
        let (pos, from) = (body.pos, body.dimension);
        let (to, scale) = match from {
            Dimension::Overworld => (Dimension::Nether, 0.125),
            _ => (Dimension::Overworld, 8.0),
        };
        self.award(id, "portal");
        let goal = BlockPos::containing(Vec3::new(pos.x * scale, pos.y.clamp(10.0, 118.0), pos.z * scale));
        self.load_now(to, goal.chunk(), 3);
        let spot = self.find_portal(to, goal).unwrap_or_else(|| self.build_portal(to, goal));

        self.cross(id, to, spot);
    }

    fn cross(&mut self, id: i32, to: Dimension, spot: Vec3) {
        if self.players.contains_key(&id) {
            self.go_to(id, to, spot, "NETHER_PORTAL");
            return;
        }

        let from = self.body(id).unwrap().place();
        let place = Place {
            dimension: to,
            pos: spot,
            ..from
        };
        let reply = fire!(self, "entity_portal", id, from, place);
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return;
        }

        let place = reply.and_then(|reply| reply.as_place()).unwrap_or(place);
        self.forget_viewers(id);
        let body = self.body_mut(id).unwrap();
        (body.dimension, body.pos) = (place.dimension, place.pos);
        body.tracker.viewers.clear();
    }

    pub fn load_now(&mut self, dimension: Dimension, center: ChunkPos, radius: i32) {
        let world = self.world_mut(dimension);
        center.around(radius).for_each(|pos| world.request(pos));
        while center.around(radius).any(|pos| self.world(dimension).chunk(pos).is_none()) {
            let loaded = self.world(dimension).loader.wait_finished();
            self.accept_chunk(dimension, loaded);
        }
    }

    pub fn find_portal(&self, dimension: Dimension, goal: BlockPos) -> Option<Vec3> {
        let world = self.world(dimension);
        let columns =
            (0..(SEARCH * 2 + 1).pow(2)).map(|idx| (idx % (SEARCH * 2 + 1) - SEARCH, idx / (SEARCH * 2 + 1) - SEARCH));
        let spots = columns.flat_map(|(x, z)| (1..128).map(move |y| BlockPos::new(goal.x + x, y, goal.z + z)));
        let is_base = |pos: &BlockPos| {
            world.block(*pos).id() == blocks::PORTAL && world.block(pos.down()).id() == blocks::OBSIDIAN
        };
        let found = spots
            .filter(is_base)
            .min_by_key(|pos| (pos.x - goal.x).pow(2) + (pos.y - goal.y).pow(2) + (pos.z - goal.z).pow(2))?;

        Some(found.middle())
    }

    pub fn build_portal(&mut self, dimension: Dimension, goal: BlockPos) -> Vec3 {
        let world = self.world(dimension);
        let roomy = |y: &i32| {
            let base = BlockPos::new(goal.x, *y, goal.z);
            let clear = (0..12).all(|idx| world.block(base.offset(idx % 4 - 1, idx / 4, 0)).is_air());
            clear && world.block(base.down()).is_cube()
        };
        let y = (10..118).rev().find(roomy).unwrap_or(70);
        let base = BlockPos::new(goal.x, y, goal.z);
        for idx in 0..60 {
            let spot = base.offset(idx % 4 - 1, idx / 4 % 5 - 1, idx / 20 - 1);
            let floor = spot.y == base.y - 1;
            let block = [blocks::AIR, blocks::OBSIDIAN][floor as usize];
            self.set_quietly(dimension, spot, BlockState::new(block, 0));
        }

        for idx in 0..20 {
            let (across, up) = (idx % 4 - 1, idx / 4 - 1);
            let frame = across == -1 || across == 2 || up == -1 || up == 3;
            let state = match frame {
                true => BlockState::new(blocks::OBSIDIAN, 0),
                false => portal(1),
            };
            self.set_quietly(dimension, base.offset(across, up, 0), state);
        }

        base.middle()
    }

    fn enter_end_portal(&mut self, id: i32) {
        let from = self.body(id).unwrap().dimension;
        if !self.config.world.end || !self.players.contains_key(&id) {
            return;
        }

        self.award(id, "theEnd");
        if from == Dimension::End {
            let spot = self.landing_spot();
            self.go_to(id, Dimension::Overworld, spot, "END_PORTAL");
            return;
        }

        let base = BlockPos::new(100, 48, 0);
        self.load_now(Dimension::End, base.chunk(), 2);
        for idx in 0..100 {
            let spot = base.offset(idx % 5 - 2, idx / 25, idx / 5 % 5 - 2);
            let block = [blocks::AIR, blocks::OBSIDIAN][(idx < 25) as usize];
            self.set_quietly(Dimension::End, spot, BlockState::new(block, 0));
        }

        self.go_to(id, Dimension::End, base.middle().raised(1.0), "END_PORTAL");
    }

    pub fn fill_end_frame(&mut self, dimension: Dimension, pos: BlockPos) {
        let world = self.world(dimension);
        let filled = |pos: BlockPos| {
            let state = world.block(pos);
            state.id() == blocks::END_PORTAL_FRAME && state.meta() & 4 != 0
        };
        let corners = (0..49).map(|idx| pos.offset(idx % 7 - 3, 0, idx / 7 - 3));
        let middle = corners.into_iter().find(|middle| {
            (-1..=1).all(|step| {
                filled(middle.offset(step, 0, -2))
                    && filled(middle.offset(step, 0, 2))
                    && filled(middle.offset(-2, 0, step))
                    && filled(middle.offset(2, 0, step))
            })
        });
        let Some(middle) = middle else {
            return;
        };

        for idx in 0..9 {
            let spot = middle.offset(idx % 3 - 1, 0, idx / 3 - 1);
            self.set_quietly(dimension, spot, BlockState::new(blocks::END_PORTAL, 0));
        }
    }
}
