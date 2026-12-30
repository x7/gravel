use super::wire::{Place, Spot, read_item, replaced_tag};
use crate::data::blocks::BlockState;
use crate::game::Game;
use crate::game::block_entity::BlockEntity;
use crate::game::combat::Damage;
use crate::game::entity::EntityKind;
use crate::item::Slot;
use crate::nbt::Tag;
use crate::world::Dimension;
use crate::world::level::double_list;
use crate::world::position::{BlockPos, FACES, Face, Vec3};
use crate::{fire, refused, values};

const MOVED: f64 = 1.0 / 256.0;
const TURNED: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    HitBlock,
    UseBlock,
    HitAir,
    UseAir,
    Step,
}

#[derive(Clone, Copy, Default)]
pub struct Answer {
    pub block: bool,
    pub item: bool,
}

pub enum Step {
    Go,
    Stay(Place),
    Elsewhere(Place),
}

impl Game {
    pub fn interact(&mut self, id: i32, action: Action, pos: Option<BlockPos>, face: Option<Face>) -> Answer {
        if !self.wants("interact") {
            return Answer::default();
        }

        let dimension = self.players[&id].body.dimension;
        let spot = pos.map(|pos| Spot(dimension, pos));
        let face = face.map_or(-1, |face| face.index() as i32);
        let bits = fire!(self, "interact", id, action as i32, spot, face).map_or(0, |bits| bits.number());

        Answer {
            block: bits & 1 != 0,
            item: bits & 2 != 0,
        }
    }

    pub fn line_for(&mut self, event: &str, id: i32, line: String) -> Option<String> {
        if !self.has_plugins() {
            return Some(line);
        }

        self.ask(event, values![id, line])?.as_str().map(str::to_string)
    }

    pub fn ask_login(&mut self, id: i32, host: &str, refusal: Option<(String, i32)>) -> Option<String> {
        if !self.has_plugins() {
            return refusal.map(|(reason, _)| reason);
        }

        let (reason, kind) = refusal.map_or((None, 0), |(reason, kind)| (Some(reason), kind));
        let player = &self.players[&id];
        let (ip, port) = (player.address.ip().to_string(), player.address.port() as i32);
        let request = values![id, player.name(), ip, port, host, reason, kind];
        let reply = self.ask("login", request)?;

        reply.as_str().map(str::to_string)
    }

    pub fn show_again(&mut self, dimension: Dimension, pos: BlockPos) {
        let world = self.world_mut(dimension);
        world.resend(pos);
        FACES.iter().for_each(|face| world.resend(pos.side(*face)));
        let packet = world.block_entity(pos).and_then(|entity| entity.packet(pos));
        packet.into_iter().for_each(|packet| self.send_later(dimension, pos, packet));
    }

    pub fn may_put(&mut self, id: i32, parts: &[(BlockPos, BlockState)]) -> bool {
        if !self.wants("place") {
            return true;
        }

        let player = &self.players[&id];
        let (dimension, against) = (player.body.dimension, player.custom.clicked);
        let before: Vec<_> = parts.iter().map(|(pos, _)| (*pos, self.world(dimension).block(*pos))).collect();
        for (pos, state) in parts {
            self.set_quietly(dimension, *pos, *state);
            if let Some(entity) = BlockEntity::for_block(state.id(), None) {
                self.world_mut(dimension).set_block_entity(*pos, entity);
            }
        }

        let first = Spot(dimension, parts[0].0);
        let replaced = replaced_tag(dimension, &before);
        let refused = refused!(self, "place", id, first, replaced, Spot(dimension, against), true);
        let mut changed = false;
        for ((pos, state), (_, old)) in parts.iter().zip(before) {
            if self.world(dimension).block(*pos) != *state {
                changed = true;
                continue;
            }

            self.world_mut(dimension).remove_block_entity(*pos);
            self.set_quietly(dimension, *pos, old);
        }

        !refused && !changed
    }

    pub fn may_step(&mut self, id: i32, to: Place) -> Step {
        let last = self.players[&id].custom.stepped.unwrap_or(to);
        let turned = (last.yaw - to.yaw).abs() + (last.pitch - to.pitch).abs() > TURNED;
        let moved = last.pos.distance_squared(to.pos) > MOVED;
        let known = self.players[&id].custom.stepped.is_some() && last.dimension == to.dimension;
        if known && !turned && !moved || !self.wants("move") {
            return Step::Go;
        }

        self.players.get_mut(&id).unwrap().custom.stepped = Some(to);
        if !known {
            return Step::Go;
        }

        let reply = fire!(self, "move", id, last, to);
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return Step::Stay(last);
        }

        reply.and_then(|reply| reply.as_place()).map_or(Step::Go, Step::Elsewhere)
    }

    pub fn altered(&mut self, reply: Option<Tag>, usual: Slot) -> Result<Slot, ()> {
        match reply {
            Some(reply) if reply.is_refusal() => Err(()),
            Some(reply) => Ok(read_item(&reply)),
            None => Ok(usual),
        }
    }

    pub fn may_change(&mut self, event: &str, dimension: Dimension, pos: BlockPos, state: BlockState) -> bool {
        !refused!(self, event, Spot(dimension, pos), state)
    }

    pub fn alter(&mut self, event: &str, dimension: Dimension, pos: BlockPos, state: BlockState) -> bool {
        self.may_change(event, dimension, pos, state) && self.change_block(dimension, pos, state)
    }

    pub fn may_spread(&mut self, dimension: Dimension, pos: BlockPos, from: BlockPos, state: BlockState) -> bool {
        !refused!(self, "spread", Spot(dimension, pos), Spot(dimension, from), state)
    }

    pub fn current(&mut self, dimension: Dimension, pos: BlockPos, old: u8, new: u8) -> u8 {
        let reply = fire!(self, "redstone", Spot(dimension, pos), old as i32, new as i32);

        reply.map_or(new, |reply| reply.number().clamp(0, 15) as u8)
    }

    pub fn may_form(&mut self, dimension: Dimension, pos: BlockPos, state: BlockState, by: Option<i32>) -> bool {
        !refused!(self, "form", Spot(dimension, pos), state, by)
    }

    pub fn may_loose(&mut self, id: i32, bow: &Slot, arrow: i32, force: f32) -> bool {
        let Some(reply) = fire!(self, "bow", id, bow, arrow, force as f64) else {
            return true;
        };

        let swapped = reply.is_refusal() || reply.number() != arrow;
        if let Some(entity) = self.entities.get_mut(&arrow).filter(|_| swapped) {
            entity.body.removed = true;
        }

        !reply.is_refusal()
    }

    pub fn may_ignite(
        &mut self,
        dimension: Dimension,
        pos: BlockPos,
        cause: &str,
        by: Option<i32>,
        from: Option<BlockPos>,
    ) -> bool {
        let from = from.map(|from| Spot(dimension, from));

        !refused!(self, "ignite", Spot(dimension, pos), cause, by, from)
    }

    pub fn aim_dispenser(
        &mut self,
        dimension: Dimension,
        pos: BlockPos,
        stack: &crate::item::ItemStack,
        motion: Vec3,
    ) -> Option<(Slot, Vec3)> {
        let reply = fire!(self, "dispense", Spot(dimension, pos), stack, motion);
        let Some(reply) = reply else {
            return Some((Some(stack.clone()), motion));
        };

        let reply = reply.as_compound()?;
        let item = reply.get("item").and_then(read_item);

        Some((item, reply.get("motion").and_then(Tag::as_vec).unwrap_or(motion)))
    }

    pub fn announce(&mut self, id: i32, reason: &str) -> bool {
        self.keep_unless("spawn", id, reason)
    }

    pub fn keep_unless(&mut self, event: &str, id: i32, detail: &str) -> bool {
        let refused = match detail.is_empty() {
            true => refused!(self, event, id),
            false => refused!(self, event, id, detail),
        };
        if let Some(entity) = self.entities.get_mut(&id).filter(|_| refused) {
            entity.body.removed = true;
        }

        !refused
    }

    pub fn set_target(&mut self, id: i32, target: Option<i32>, reason: &str) {
        const REFUSED: i32 = -2;

        let old = self.mob_of(id).target;
        let reply = match old == target {
            true => None,
            false => fire!(self, "target", id, target, reason),
        };
        let chosen = match reply.map(|reply| reply.number()) {
            Some(REFUSED) => old,
            Some(chosen) => Some(chosen).filter(|chosen| *chosen >= 0),
            None => target,
        };
        self.mob_of(id).target = chosen;
    }

    pub fn may_alter(&mut self, id: i32, pos: BlockPos, state: BlockState) -> bool {
        let dimension = self.body(id).unwrap().dimension;

        !refused!(self, "change_block", id, Spot(dimension, pos), state)
    }

    pub fn may_hit_object(&mut self, target: i32, damage: &Damage) -> bool {
        let entity = &self.entities[&target];
        let by = damage.by.or(damage.attacker);
        if entity.is_vehicle() {
            return !refused!(self, "vehicle_damage", target, by, damage.amount as f64);
        }

        let alone = !matches!(
            entity.kind,
            EntityKind::Painting { .. } | EntityKind::Knot { .. } | EntityKind::Frame { item: None, .. }
        );
        let parts = double_list(&[damage.amount as f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);

        !alone || !refused!(self, "hurt", target, damage.cause.event_name(by), parts, by, None::<Spot>)
    }
}
