use tokio::sync::mpsc::error::TryRecvError;

use super::Game;
use super::plugins::hooks::Action;
use crate::net::codec::BadPacket;
use crate::net::packets;
use crate::net::serverbound::{EntityUse, Serverbound};
use crate::version::{rules, wire};
use crate::world::position::Face;
use crate::{fire, refused};

const PACKETS_PER_TICK: usize = 400;

impl Game {
    pub fn read_packets(&mut self) {
        let ids: Vec<i32> = self.players.keys().copied().collect();
        for id in ids {
            self.read_player_packets(id);
        }
    }

    fn read_player_packets(&mut self, id: i32) {
        for _ in 0..PACKETS_PER_TICK {
            let Some(player) = self.players.get_mut(&id).filter(|player| player.kicked.is_none()) else {
                return;
            };

            let data = match player.incoming.try_recv() {
                Ok(data) => data,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    player.kicked = Some("disconnected".into());
                    return;
                }
            };

            match wire().read(&data) {
                Ok(packet) => self.handle(id, packet),
                Err(BadPacket(problem)) => self.kick(id, &format!("Bad packet: {problem}")),
            }
        }
    }

    fn handle(&mut self, id: i32, packet: Serverbound) {
        let idle = matches!(
            packet,
            Serverbound::KeepAlive(_)
                | Serverbound::Move {
                    pos: None,
                    look: None,
                    ..
                }
        );
        if !idle {
            self.players.get_mut(&id).unwrap().active = self.tick;
        }

        if !rules().basics.answers_keep_alive {
            self.players.get_mut(&id).unwrap().keep_alive = None;
        }

        match packet {
            Serverbound::KeepAlive(number) => self.answer_keep_alive(id, number),
            Serverbound::Chat(message) => self.chat(id, &message),
            Serverbound::ClientCommand(0) => self.respawn(id),
            Serverbound::ClientCommand(1) => self.send_stats(id),
            Serverbound::ClientCommand(2) => self.award(id, "openInventory"),
            Serverbound::Settings {
                locale,
                view_distance,
                skin,
            } => {
                self.players.get_mut(&id).unwrap().custom.locale = locale;
                self.change_settings(id, view_distance, skin);
            }
            Serverbound::PackStatus(status) => {
                fire!(self, "pack", id, status);
            }
            Serverbound::TabComplete { text } => self.complete(id, &text),
            Serverbound::CloseWindow => {
                if self.players[&id].window.is_none() {
                    self.forget_view(id, true);
                }

                self.close_window(id, false);
            }
            Serverbound::Move { pos, look, on_ground } => self.handle_move(id, pos, look, on_ground),
            other if self.players[&id].is_alive() => self.handle_action(id, other),
            _ => {}
        }
    }

    fn handle_action(&mut self, id: i32, packet: Serverbound) {
        match packet {
            Serverbound::UseEntity { target, action } => self.use_entity(id, target, action),
            Serverbound::Ride { push, look } => self.ride(id, push, look),
            Serverbound::Dig { status, pos, face } => self.dig(id, status, pos, face),
            Serverbound::Place(placement) => self.place(id, placement),
            Serverbound::PlaceItem { item, placement } => {
                self.hold_item(id, item);
                self.place(id, placement);
            }
            Serverbound::HeldSlot(slot) => self.hold_slot(id, slot),
            Serverbound::HeldItem(item) => self.hold_item(id, item),
            Serverbound::Pockets { part, items } => self.believe_pockets(id, part, items),
            Serverbound::Throw { stack, spot, motion } => self.throw_stack(id, stack, spot, motion),
            Serverbound::BlockData { pos, data } => self.believe_block(id, pos, &data),
            Serverbound::Swing => self.swing(id),
            Serverbound::EntityAction { action, strength } => self.entity_action(id, action, strength),
            Serverbound::Steer {
                sideways,
                forward,
                leave,
                ..
            } => self.steer(id, sideways, forward, leave),
            Serverbound::Click(click) => self.click(id, click),
            Serverbound::ConfirmClick { action } => self.confirm_refusal(id, action),
            Serverbound::Creative { slot, item } => self.creative_slot(id, slot, item),
            Serverbound::Enchant { window, option } => self.enchant(id, window, option),
            Serverbound::Sign { pos, lines } => self.write_sign(id, pos, lines),
            Serverbound::Abilities { flags } => self.change_flight(id, flags & 2 != 0),
            Serverbound::PluginMessage { channel, data } => self.plugin_message(id, &channel, &data),
            Serverbound::Spectate(uuid) => self.spectate(id, uuid),
            _ => {}
        }
    }

    fn answer_keep_alive(&mut self, id: i32, number: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let Some((_, sent)) = player.keep_alive.filter(|(expected, _)| *expected == number) else {
            return;
        };

        player.keep_alive = None;
        let ping = sent.elapsed().as_millis() as i32;
        player.ping = match player.ping {
            0 => ping,
            old => (old * 3 + ping) / 4,
        };
    }

    fn change_settings(&mut self, id: i32, view_distance: i8, skin: u8) {
        let limit = self.config.view_distance;
        let player = self.players.get_mut(&id).unwrap();
        let wanted = (view_distance as i32).clamp(2, limit);
        player.skin = skin;
        if wanted != player.view_distance {
            player.view_distance = wanted;
            player.center = None;
        }
    }

    fn swing(&mut self, id: i32) {
        let player = &self.players[&id];
        let reach = [4.5, 5.0][player.is_creative() as usize];
        let eyes = player.eyes();
        let hits_block = || self.world(player.body.dimension).raycast(eyes, eyes + player.look() * reach).is_some();
        if self.wants("interact") && !hits_block() {
            self.interact(id, Action::HitAir, None, None);
        }

        if !refused!(self, "swing", id) {
            self.send_viewers(id, false, wire().animation(id, packets::SWING));
        }
    }

    pub fn hold_slot(&mut self, id: i32, slot: i16) {
        if !(0..9).contains(&slot) {
            return;
        }

        let old = self.players[&id].inventory.held;
        if refused!(self, "held", id, old as i32, slot) {
            return self.players[&id].send(wire().held_slot(old));
        }

        let player = self.players.get_mut(&id).unwrap();
        player.inventory.held = slot as usize;
        player.using = None;
    }

    fn entity_action(&mut self, id: i32, action: i32, strength: i32) {
        let refused = match action {
            0 | 1 => refused!(self, "sneak", id, action == 0),
            3 | 4 => refused!(self, "sprint", id, action == 3),
            _ => false,
        };
        if refused {
            return;
        }

        let player = self.players.get_mut(&id).unwrap();
        match action {
            0 => player.sneaking = true,
            1 => player.sneaking = false,
            2 => self.get_up(id),
            3 => player.sprinting = true,
            4 => player.sprinting = false,
            5 => self.charge_horse(id, strength),
            6 => self.open_ridden_horse(id),
            _ => {}
        }
    }

    fn change_flight(&mut self, id: i32, flying: bool) {
        let player = &self.players[&id];
        if player.can_fly() && player.flying != flying && refused!(self, "flight", id, flying) {
            return self.players[&id].send_abilities();
        }

        let player = self.players.get_mut(&id).unwrap();
        player.flying = flying && player.can_fly();
        if flying && !player.can_fly() {
            player.send_abilities();
        }
    }

    fn open_ridden_horse(&mut self, id: i32) {
        let vehicle = self.players[&id].body.vehicle.and_then(|vehicle| self.entities.get(&vehicle));
        let horse = vehicle.filter(|entity| {
            let horse = entity.mob().and_then(|mob| mob.horse.as_ref());
            horse.is_some_and(|horse| horse.tame)
        });
        if let Some(horse) = horse.map(|horse| horse.body.id) {
            self.open_entity(id, horse);
        }
    }

    fn use_entity(&mut self, id: i32, part: i32, action: EntityUse) {
        let target = self.part_owner(part);
        let player = &self.players[&id];
        let Some(body) = self.body(target).filter(|body| body.dimension == player.body.dimension) else {
            return;
        };

        let sees = self.world(body.dimension).can_see(player.eyes(), body.eyes());
        let reach = [3.0, 6.0][sees as usize] + (body.width / 2.0 - 0.7).max(0.0);
        if target == id || player.body.pos.distance_squared(body.pos) >= reach * reach {
            return;
        }

        if player.is_spectator() {
            if matches!(action, EntityUse::Attack) {
                self.watch(id, target);
            }

            return;
        }

        match action {
            EntityUse::Attack => {
                self.struck_part = part - target;
                self.attack(id, target);
            }
            EntityUse::Interact if rules().clicks_leave_vehicles && self.players[&id].body.vehicle == Some(target) => {
                self.step_off(id);
            }
            EntityUse::Interact if refused!(self, "interact_entity", id, target) => self.show_entity_again(id, target),
            EntityUse::Interact => self.interact_entity(id, target),
            EntityUse::InteractAt(at) if refused!(self, "interact_at", id, target, at) => {
                self.show_entity_again(id, target);
            }
            EntityUse::InteractAt(at) => self.use_stand(id, target, at.y),
        }
    }

    fn show_entity_again(&mut self, id: i32, target: i32) {
        self.resend_held(id);
        if let Some(body) = self.body_mut(target) {
            body.tracker.metadata.clear();
        }
    }

    fn spectate(&mut self, id: i32, uuid: u128) {
        let target = self.players.values().find(|player| player.profile.uuid == uuid);
        let Some((dimension, pos)) = target.map(|player| (player.body.dimension, player.body.pos)) else {
            return;
        };

        if self.players[&id].is_spectator() {
            self.go_to(id, dimension, pos, "SPECTATE");
        }
    }

    pub fn face(index: i8) -> Option<Face> {
        Face::from_index(index as i32)
    }
}
