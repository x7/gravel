use bytes::Bytes;

use super::Game;
use super::entity::{Body, Entity, EntityKind, Thrown};
use super::hanging::ARTS;
use super::player::Player;
use crate::item::Slot;
use crate::net::packets::{Attribute, Metadata, Placed, angle, fixed};
use crate::version::{rules, wire};
use crate::world::position::{ChunkPos, Vec3};

const TELEPORT_EVERY: i32 = 400;

struct Shown {
    metadata: Metadata,
    equipment: [Slot; 5],
}

fn placed(body: &Body) -> Placed {
    Placed {
        spot: body.pos,
        yaw: body.yaw,
        pitch: body.pitch,
        head: body.head,
        motion: body.motion,
    }
}

fn spawn_player(player: &Player, shown: &Shown) -> Vec<Bytes> {
    let held = player.inventory.held_id();
    let spawn = wire().spawn_player(player.id(), &player.profile, &placed(&player.body), held, &shown.metadata);

    vec![spawn]
}

fn lift(kind: &EntityKind) -> f64 {
    let object = match kind {
        EntityKind::Boat { .. } => 1,
        EntityKind::Item { .. } => 2,
        EntityKind::Cart(_) => 10,
        EntityKind::Tnt { .. } => 50,
        EntityKind::Falling { .. } => 70,
        _ => return 0.0,
    };

    wire().lift(object)
}

fn spawn_entity(entity: &Entity, shown: &Shown) -> Vec<Bytes> {
    let (id, owner) = (entity.body.id, entity.owner.unwrap_or(0));
    let object_at = |kind: u8, data: i32, spot: Vec3| {
        let mut place = placed(&entity.body);
        place.spot = spot;
        if matches!(kind, 63 | 64 | 66) {
            place.motion = place.motion.normalized() * 0.1;
        }

        let mut ret = vec![wire().spawn_object(id, kind, &place, data)];
        ret.push(wire().metadata(id, &shown.metadata));

        ret
    };

    let object = |kind: u8, data: i32| object_at(kind, data, entity.body.pos + Vec3::new(0.0, lift(&entity.kind), 0.0));
    match &entity.kind {
        EntityKind::Boat { .. } => object(1, 0),
        EntityKind::Cart(cart) => object(10, cart.kind as i32),
        EntityKind::Frame { hung, .. } => object_at(71, hung.face.horizontal_index() as i32, hung.pos.corner()),
        EntityKind::Painting { hung, art } => {
            vec![wire().spawn_painting(id, ARTS[*art].0, hung.pos, hung.face.horizontal_index())]
        }
        EntityKind::Knot { pos } => object_at(77, 0, pos.corner()),
        EntityKind::Stand(_) => object(78, 0),
        EntityKind::Crystal => object(51, 0),
        EntityKind::Rocket { .. } => object(76, 0),
        EntityKind::Eye { .. } => object(72, 0),
        EntityKind::Item { stack, .. } => {
            let mut place = placed(&entity.body);
            place.spot.y += lift(&entity.kind);

            wire().spawn_item(id, &place, &Some(stack.clone()), &shown.metadata)
        }
        EntityKind::Orb { value, .. } => {
            vec![wire().spawn_orb(id, entity.body.pos, *value as i16)]
        }
        EntityKind::Arrow(_) => object(60, owner.max(1)),
        EntityKind::Hook { .. } => object(90, owner.max(1)),
        EntityKind::Tnt { .. } => object(50, 1),
        EntityKind::Falling { state } => object(70, state.id() as i32 | (state.meta() as i32) << 12),
        EntityKind::Mob(mob) => {
            let health = Attribute {
                name: "generic.maxHealth",
                base: entity.living.as_ref().map_or(mob.max_health(), |living| living.max_health) as f64,
                modifiers: Vec::new(),
            };

            vec![
                wire().spawn_mob(id, mob.info().id, &placed(&entity.body), &shown.metadata),
                wire().attributes(id, &[health]),
            ]
        }
        EntityKind::Thrown { kind, stack } => match kind {
            Thrown::Snowball => object(61, 0),
            Thrown::Egg => object(62, 0),
            Thrown::SmallFireball => object(64, owner.max(1)),
            Thrown::Fireball => object(63, owner.max(1)),
            Thrown::WitherSkull => object(66, owner.max(1)),
            Thrown::Pearl => object(65, 0),
            Thrown::Potion => object(73, stack.damage as i32),
            Thrown::ExperienceBottle => object(75, 0),
        },
    }
}

fn movement(body: &mut Body, lift: f64) -> Vec<Bytes> {
    let spot = [fixed(body.pos.x), fixed(body.pos.y), fixed(body.pos.z)];
    let (yaw, pitch, head) = (angle(body.yaw), angle(body.pitch), angle(body.head));
    let (id, on_ground, riding, tracker) = (body.id, body.on_ground, body.vehicle.is_some(), &mut body.tracker);
    let by: [i32; 3] = std::array::from_fn(|axis| spot[axis].wrapping_sub(tracker.spot[axis]));
    let turned = tracker.turn[0] != yaw || tracker.turn[1] != pitch;
    let moved = by.iter().any(|step| step.abs() >= rules().pace.smallest_step)
        || tracker.since_teleport % 60 == 0 && by != [0; 3];
    let small = by.iter().all(|step| (-128..128).contains(step)) && tracker.since_teleport < TELEPORT_EVERY;
    let moved = moved && !riding;
    let mut ret = Vec::new();
    tracker.since_teleport += 1;
    if riding {
        tracker.since_teleport = TELEPORT_EVERY;
    }

    if head != tracker.turn[2] {
        ret.push(wire().head(id, head));
        tracker.turn[2] = head;
    }

    let step = by.map(|value| value as i8);
    let packet = match (moved, turned) {
        (false, false) => return ret,
        (true, _) if !small => {
            tracker.since_teleport = 1;
            wire().teleport(id, [spot[0], spot[1] + fixed(lift), spot[2]], yaw, pitch, on_ground)
        }
        (true, true) => wire().moved_and_turned(id, step, yaw, pitch, on_ground),
        (true, false) => wire().moved(id, step, on_ground),
        (false, true) => wire().turned(id, yaw, pitch, on_ground),
    };
    ret.push(packet);
    if moved {
        tracker.spot = spot;
    }

    if turned {
        tracker.turn[0] = yaw;
        tracker.turn[1] = pitch;
    }

    ret
}

fn new_metadata(body: &mut Body, metadata: &Metadata) -> Option<Bytes> {
    let known = &body.tracker.metadata;
    let changed: Metadata = metadata.iter().filter(|entry| !known.contains(entry)).cloned().collect();
    if changed.is_empty() {
        return None;
    }

    body.tracker.metadata = metadata.clone();

    Some(wire().metadata(body.id, &changed))
}

fn appearance(body: &mut Body, shown: Shown) -> Vec<Bytes> {
    let mut ret = Vec::from_iter(new_metadata(body, &shown.metadata));
    let (id, tracker) = (body.id, &mut body.tracker);
    for (slot, item) in shown.equipment.iter().enumerate() {
        if *item != tracker.equipment[slot] {
            ret.push(wire().equipment(id, slot as i16, item));
        }
    }

    tracker.equipment = shown.equipment;

    ret
}

fn drift(body: &mut Body) -> Option<Bytes> {
    let change = body.motion - body.tracker.motion;
    if change.length_squared() < 0.0004 && !(body.motion == Vec3::ZERO && change != Vec3::ZERO) {
        return None;
    }

    body.tracker.motion = body.motion;

    Some(wire().velocity(body.id, body.motion))
}

impl Game {
    fn watchers(&self) -> Vec<(i32, usize, Vec3)> {
        let players = self.players.values();

        players.map(|player| (player.id(), player.body.dimension as usize, player.body.pos)).collect()
    }

    pub fn show_newcomers(&mut self) {
        let fresh = |entity: &&Entity| entity.body.age == 0 && entity.body.tracker.viewers.is_empty();
        let fresh: Vec<i32> = self.entities.values().filter(fresh).map(|entity| entity.body.id).collect();
        if fresh.is_empty() {
            return;
        }

        let watchers = self.watchers();
        fresh.into_iter().for_each(|id| self.track_entity(id, &watchers));
    }

    pub fn track_entities(&mut self) {
        let tick = self.tick;
        let watchers = self.watchers();
        let players: Vec<i32> = self.players.keys().copied().collect();
        for id in players {
            let player = &self.players[&id];
            let shown = Shown {
                metadata: player.metadata(),
                equipment: player.equipment(),
            };
            let hidden = player.living.death_ticks >= 20;
            self.update_viewers(id, &watchers, hidden, &shown, |game| spawn_player(&game.players[&id], &shown));
            let player = self.players.get_mut(&id).unwrap();
            if let Some(packet) = new_metadata(&mut player.body, &shown.metadata) {
                player.send(packet.clone());
                self.send_viewers(id, false, packet);
            }

            let player = self.players.get_mut(&id).unwrap();
            let mut packets = appearance(&mut player.body, shown);
            if tick % player.body.tracker.every == 0 {
                packets.extend(movement(&mut player.body, 0.0));
            }

            packets.into_iter().for_each(|packet| self.send_viewers(id, false, packet));
        }

        let entities: Vec<i32> = self.entities.keys().copied().collect();
        for id in entities {
            self.track_entity(id, &watchers);
        }

        self.entities.retain(|_, entity| !entity.body.removed);
    }

    fn track_entity(&mut self, id: i32, watchers: &[(i32, usize, Vec3)]) {
        let entity = &self.entities[&id];
        if entity.body.removed {
            self.release_riders(id);
            self.send_viewers(id, false, wire().destroy(&[id]));
            return;
        }

        let gear = entity.gear().filter(|_| rules().primal.mobs_show_their_gear);
        let equipment = gear.cloned().unwrap_or_default();
        let shown = Shown {
            metadata: entity.metadata(),
            equipment,
        };
        self.update_viewers(id, watchers, false, &shown, |game| spawn_entity(&game.entities[&id], &shown));
        let entity = self.entities.get_mut(&id).unwrap();
        let mut packets = appearance(&mut entity.body, shown);
        let hung = entity.is_hung();
        let due = !hung && (entity.body.age - 1) % entity.body.tracker.every == 0;
        if due || std::mem::take(&mut entity.body.push_motion) {
            packets.extend(drift(&mut entity.body));
            packets.extend(movement(&mut entity.body, lift(&entity.kind)));
        }

        packets.into_iter().for_each(|packet| self.send_viewers(id, false, packet));
    }

    fn update_viewers(
        &mut self,
        id: i32,
        watchers: &[(i32, usize, Vec3)],
        hidden: bool,
        shown: &Shown,
        spawn: impl Fn(&Game) -> Vec<Bytes>,
    ) {
        let body = self.body(id).unwrap();
        let (pos, dimension, chunk) = (body.pos, body.dimension as usize, ChunkPos::containing(body.pos));
        let ghost = self.players.get(&id).is_some_and(Player::is_spectator);
        let sees = |watcher: &(i32, usize, Vec3)| {
            let range = body.tracker.range;
            let near = (watcher.2.x - pos.x).abs() <= range && (watcher.2.z - pos.z).abs() <= range;
            let player = &self.players[&watcher.0];
            let visible = (!ghost || player.is_spectator()) && !player.custom.hidden.contains(&id);
            watcher.0 != id && watcher.1 == dimension && near && !hidden && visible && player.chunks.contains(&chunk)
        };
        let now: Vec<i32> = watchers.iter().filter(|watcher| sees(watcher)).map(|watcher| watcher.0).collect();
        let viewers = &body.tracker.viewers;
        let fresh: Vec<i32> = now.iter().filter(|viewer| !viewers.contains(viewer)).copied().collect();
        let left: Vec<i32> = viewers.iter().filter(|viewer| !now.contains(viewer)).copied().collect();
        for viewer in left.iter().filter_map(|viewer| self.players.get(viewer)) {
            viewer.send(wire().destroy(&[id]));
        }

        if fresh.is_empty() && left.is_empty() {
            return;
        }

        let first = viewers.is_empty();
        let mut intro = spawn(self);
        intro.push(wire().head(id, angle(body.head)));
        if self.entities.get(&id).is_some_and(|entity| entity.living.is_none() && !entity.is_hung()) {
            intro.push(wire().velocity(id, body.motion));
        }

        for (slot, item) in shown.equipment.iter().enumerate().filter(|(_, item)| item.is_some()) {
            intro.push(wire().equipment(id, slot as i16, item));
        }

        let leash = self.entities.get(&id).and_then(|entity| entity.mob()?.leash);
        intro.extend(body.vehicle.map(|vehicle| wire().attach(id, Some(vehicle), false)));
        intro.extend(body.rider.map(|rider| wire().attach(rider, Some(id), false)));
        intro.extend(leash.map(|holder| wire().attach(id, Some(holder), true)));
        for viewer in &fresh {
            intro.iter().for_each(|packet| self.players[viewer].send(packet.clone()));
        }

        let body = self.body_mut(id).unwrap();
        body.tracker.viewers = now.into_iter().collect();
        if first {
            body.tracker.spot = [fixed(body.pos.x), fixed(body.pos.y), fixed(body.pos.z)];
            body.tracker.turn = [angle(body.yaw), angle(body.pitch), angle(body.head)];
            body.tracker.motion = body.motion;
            body.tracker.since_teleport = 1;
            return;
        }

        body.tracker.since_teleport = TELEPORT_EVERY;
    }

    pub fn forget_viewers(&mut self, id: i32) {
        self.send_viewers(id, false, wire().destroy(&[id]));
        let sees = |body: &mut Body| body.tracker.viewers.remove(&id);
        let players = self.players.values_mut().map(|player| &mut player.body);
        let seen: Vec<i32> = players
            .chain(self.entities.values_mut().map(|entity| &mut entity.body))
            .filter_map(|body| sees(body).then_some(body.id))
            .collect();
        if let Some(player) = self.players.get_mut(&id) {
            player.body.tracker.viewers.clear();
            player.send(wire().destroy(&seen));
        }
    }
}
