use super::Game;
use super::block_entity::BlockEntity;
use super::entity::Thrown;
use super::placing::{BUCKET_CONTENTS, horizontal};
use super::plugins::hooks::Action;
use super::plugins::wire::{Spot, strings_tag};
use crate::data::blocks::{self, BlockState, POTTED};
use crate::data::items;
use crate::data::special;
use crate::item::{ItemStack, Slot};
use crate::nbt::Tag;
use crate::net::codec::PacketReader;
use crate::text;
use crate::version::{rules, wire};
use crate::world::Dimension;
use crate::world::aabb::Aabb;
use crate::world::position::{BlockPos, Face, Vec3};
use crate::{fire, refused, values};

const REACH: f64 = 5.0;
fn is_record(stack: &ItemStack) -> bool {
    items::RECORDS.contains(&stack.id)
}

impl Game {
    fn may_use_in_air(&mut self, id: i32) -> bool {
        let answered = self.players[&id].custom.answered.filter(|(tick, _)| self.tick - tick <= 1);
        if let Some((_, answer)) = answered {
            return !answer.item;
        }

        !self.players[&id].is_spectator() && !self.interact(id, Action::UseAir, None, None).item
    }

    pub fn use_in_air(&mut self, id: i32) {
        if !self.may_use_in_air(id) {
            return self.resend_held(id);
        }

        let player = &self.players[&id];
        let Some(stack) = player.inventory.held_item().clone().filter(|_| !player.is_spectator()) else {
            return;
        };

        let creative = player.is_creative();
        let missiles_fly = rules().primal.missiles_fly;
        let thrown = match stack.id {
            items::SNOWBALL if missiles_fly => Some(Thrown::Snowball),
            items::EGG if rules().primal.eggs_fly => Some(Thrown::Egg),
            items::ENDER_PEARL if !creative => Some(Thrown::Pearl),
            items::EXPERIENCE_BOTTLE => Some(Thrown::ExperienceBottle),
            items::POTION if stack.damage & 0x4000 != 0 => Some(Thrown::Potion),
            _ => None,
        };
        if let Some(kind) = thrown {
            return self.throw(id, kind);
        }

        let basics = &rules().basics;
        match stack.id {
            items::BOW if !missiles_fly => {}
            items::BOW if !basics.bows_draw => self.snap_bow(id),
            _ if !basics.hunger && items::food(stack.id).is_some() => self.eat(id, stack),
            items::FISHING_ROD => self.use_rod(id),
            items::BOAT => self.place_boat(id),
            items::ENDER_EYE => self.throw_eye(id),
            items::MAP => self.start_map(id),
            items::CARROT_ON_A_STICK => self.spur_pig(id),
            items::BUCKET | items::GLASS_BOTTLE => self.scoop(id, stack.id),
            items::WATER_BUCKET | items::LAVA_BUCKET => self.empty_bucket(id, stack.id),
            _ if stack.id == blocks::WATERLILY as i16 => self.float_lily(id),
            _ if items::armor(stack.id).is_some() && !rules().handling.armor_goes_on_by_hand => self.resend_held(id),
            _ if items::armor(stack.id).is_some() => self.put_on(id, stack),
            _ if self.can_keep_using(id, &stack) => {
                self.players.get_mut(&id).unwrap().using.get_or_insert(0);
            }
            _ => {}
        }
    }

    fn can_keep_using(&self, id: i32, stack: &ItemStack) -> bool {
        let player = &self.players[&id];
        match stack.id {
            items::BOW => player.is_creative() || player.inventory.find(items::ARROW).is_some(),
            items::GOLDEN_APPLE => true,
            _ if items::is_drink(stack.id) || items::is_sword(stack.id) => true,
            _ => items::food(stack.id).is_some() && player.food < 20 && !player.is_creative(),
        }
    }

    pub fn release_item(&mut self, id: i32) {
        let player = self.players.get_mut(&id).unwrap();
        let ticks = player.using.take();
        if let Some(ticks) = ticks.filter(|_| player.holds(items::BOW)) {
            self.shoot_bow(id, ticks);
        }
    }

    fn put_on(&mut self, id: i32, stack: ItemStack) {
        let slot = super::inventory::ARMOR + items::armor(stack.id).unwrap().slot;
        let inventory = &mut self.players.get_mut(&id).unwrap().inventory;
        if inventory.slots[slot].is_none() {
            inventory.slots[slot] = inventory.held_mut().take();
        }
    }

    fn looked_at_liquid(&self, id: i32) -> Option<(BlockPos, BlockState)> {
        let player = &self.players[&id];
        let world = self.world(player.body.dimension);
        let hit = world.raycast_liquid(player.eyes(), player.eyes() + player.look() * REACH)?;
        let state = world.block(hit.pos);

        (state.is_liquid() && self.may_build(id, hit.pos)).then_some((hit.pos, state))
    }

    fn scoop(&mut self, id: i32, item: i16) {
        let Some((pos, state)) = self.looked_at_liquid(id) else {
            return self.resend_held(id);
        };

        let dimension = self.players[&id].body.dimension;
        if item == items::GLASS_BOTTLE {
            if state.is_water() {
                self.swap_held(id, ItemStack::new(items::POTION, 1, 0));
            }

            return;
        }

        if state.meta() != 0 {
            return;
        }

        let full = [items::LAVA_BUCKET, items::WATER_BUCKET][state.is_water() as usize];
        let Ok(full) = self.may_use_bucket("bucket_fill", id, pos, item, full) else {
            return;
        };

        self.change_block(dimension, pos, BlockState::AIR);
        full.into_iter().for_each(|full| self.swap_held(id, full));
    }

    fn may_use_bucket(&mut self, event: &str, id: i32, pos: BlockPos, item: i16, left: i16) -> Result<Slot, ()> {
        let dimension = self.players[&id].body.dimension;
        let left = ItemStack::new(left, 1, 0);
        let up = Face::Up.index() as i32;
        let reply = fire!(self, event, id, Spot(dimension, pos), up, item as i32, &left);
        let ret = self.altered(reply, Some(left));
        if ret.is_err() {
            self.show_again(dimension, pos);
            self.resend_held(id);
        }

        ret
    }

    fn empty_bucket(&mut self, id: i32, item: i16) {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let world = self.world(dimension);
        let hit = world.raycast(player.eyes(), player.eyes() + player.look() * REACH);
        let target = hit.map(|hit| match world.block(hit.pos).is_replaceable() {
            true => hit.pos,
            false => hit.pos.side(hit.face),
        });
        let Some(pos) = target.filter(|pos| self.may_build(id, *pos)) else {
            return self.resend_held(id);
        };

        let blocked = self.world(dimension).block(pos).blocks_movement();
        if blocked || !(0..rules().build_height).contains(&pos.y) {
            self.world_mut(dimension).resend(pos);
            return self.resend_held(id);
        }

        let block = BUCKET_CONTENTS.iter().find(|(bucket, _)| *bucket == item).unwrap().1;
        let Ok(left) = self.may_use_bucket("bucket_empty", id, pos, item, items::BUCKET) else {
            return;
        };

        self.pour_bucket(dimension, pos, block);
        left.into_iter().for_each(|left| self.swap_held(id, left));
    }

    fn float_lily(&mut self, id: i32) {
        let Some((pos, state)) = self.looked_at_liquid(id) else {
            return;
        };

        let dimension = self.players[&id].body.dimension;
        let lily = BlockState::new(blocks::WATERLILY, 0);
        let open = self.world(dimension).block(pos.up()).is_air();
        if open && state.is_water() && state.meta() == 0 && self.may_put(id, &[(pos.up(), lily)]) {
            self.change_block(dimension, pos.up(), lily);
            self.players.get_mut(&id).unwrap().use_up_held();
        }
    }

    pub fn open_block(&mut self, id: i32, pos: BlockPos) -> bool {
        let dimension = self.players[&id].body.dimension;
        match self.world(dimension).block(pos).id() {
            blocks::CHEST
            | blocks::TRAPPED_CHEST
            | blocks::FURNACE
            | blocks::LIT_FURNACE
            | blocks::DISPENSER
            | blocks::DROPPER
            | blocks::HOPPER
            | blocks::BREWING_STAND => self.open_container(id, pos),
            blocks::ENDER_CHEST if !self.world(dimension).block(pos.up()).is_cube() => self.open_ender_chest(id, pos),
            blocks::CRAFTING_TABLE => self.open_crafting(id, pos),
            blocks::ENCHANTING_TABLE => self.open_enchanting(id, pos),
            blocks::ANVIL => self.open_anvil(id, pos),
            blocks::BEACON => self.open_beacon(id, pos),
            _ => return false,
        }

        true
    }

    pub fn interact_block(&mut self, id: i32, pos: BlockPos) -> bool {
        if self.open_block(id, pos) {
            return true;
        }

        let dimension = self.players[&id].body.dimension;
        let state = self.world(dimension).block(pos);
        match state.id() {
            blocks::BED => self.lie_down(id, pos, state),
            blocks::LEVER => self.use_switch(dimension, pos, state),
            blocks::CAKE => return self.eat_cake(id, pos, state),
            blocks::NOTEBLOCK => self.tune(dimension, pos),
            blocks::JUKEBOX => return self.use_jukebox(id, pos, state),
            blocks::CAULDRON => return self.use_cauldron(id, pos, state),
            blocks::FLOWER_POT if rules().pots_are_numbered => return self.fill_numbered_pot(id, pos, state),
            blocks::FLOWER_POT => return self.fill_pot(id, pos),
            blocks::DRAGON_EGG => self.move_dragon_egg(dimension, pos),
            blocks::UNPOWERED_REPEATER | blocks::POWERED_REPEATER => {
                self.change_block(dimension, pos, state.with_meta((state.meta() + 4) & 15));
            }
            blocks::UNPOWERED_COMPARATOR | blocks::POWERED_COMPARATOR => {
                self.change_block(dimension, pos, state.with_meta(state.meta() ^ 4));
            }
            blocks::DAYLIGHT_DETECTOR | blocks::DAYLIGHT_DETECTOR_INVERTED => {
                let other = blocks::DAYLIGHT_DETECTOR + blocks::DAYLIGHT_DETECTOR_INVERTED - state.id();
                self.change_block(dimension, pos, BlockState::new(other, state.meta()));
            }
            _ if state.is_fence() => return self.tie_to_fence(id, pos),
            _ if state.is_button() => self.use_switch(dimension, pos, state),
            _ if state.is_door() && state.id() != blocks::IRON_DOOR => self.swing_door(id, pos, state),
            _ if state.is_fence_gate() || state.id() == blocks::TRAPDOOR => self.swing_flap(id, pos, state),
            _ => return false,
        }

        true
    }

    fn swing_door(&mut self, id: i32, pos: BlockPos, state: BlockState) {
        let dimension = self.players[&id].body.dimension;
        let lower = [pos, pos.down()][(state.meta() & 8 != 0) as usize];
        if self.world(dimension).block(lower).id() == state.id() {
            self.turn_door(dimension, lower, Some(id));
        }
    }

    fn swing_flap(&mut self, id: i32, pos: BlockPos, state: BlockState) {
        let dimension = self.players[&id].body.dimension;
        let opening = state.meta() & 4 == 0;
        let looking = Face::from_yaw(self.players[&id].body.yaw);
        let turned = state.is_fence_gate() && opening && horizontal(state.meta()) == looking.opposite();
        let meta = match turned {
            true => looking.horizontal_index() | 4,
            false => state.meta() ^ 4,
        };
        self.set_quietly(dimension, pos, state.with_meta(meta));
        self.world_event(dimension, pos, [1006, 1003][opening as usize], 0, Some(id));
    }

    fn eat_cake(&mut self, id: i32, pos: BlockPos, state: BlockState) -> bool {
        let player = &self.players[&id];
        let full = match rules().basics.hunger {
            true => player.food >= 20,
            false => player.living.health >= player.living.max_health,
        };
        if full && !player.is_creative() {
            return false;
        }

        let dimension = player.body.dimension;
        self.feed(id, rules().basics.cake, 0.4);
        let left = match state.meta() {
            6.. => BlockState::AIR,
            bites => state.with_meta(bites + 1),
        };

        self.change_block(dimension, pos, left)
    }

    fn tune(&mut self, dimension: Dimension, pos: BlockPos) {
        if let Some(BlockEntity::Other { data, .. }) = self.world_mut(dimension).block_entity_mut(pos) {
            let note = (data.int_or("note", 0) + 1) % 25;
            data.set("note", note as i8);
        }

        self.play_note(dimension, pos);
    }

    fn use_jukebox(&mut self, id: i32, pos: BlockPos, state: BlockState) -> bool {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        if state.meta() != 0 {
            return self.eject_record(dimension, pos);
        }

        let Some(record) = player.inventory.held_item().clone().filter(is_record) else {
            return false;
        };

        self.insert_record(dimension, pos, record.with_count(1));
        self.players.get_mut(&id).unwrap().use_up_held();

        true
    }

    pub fn record_in(&self, dimension: Dimension, pos: BlockPos) -> Slot {
        let world = self.world(dimension);
        if rules().early.jukeboxes_keep_no_data {
            let meta = world.block(pos).meta() as i16;
            return (meta > 0).then(|| ItemStack::new(items::RECORDS.start() - 1 + meta, 1, 0));
        }

        match world.block_entity(pos) {
            Some(BlockEntity::Other { data, .. }) => data.compound("RecordItem").and_then(ItemStack::from_nbt),
            _ => None,
        }
    }

    pub fn eject_record(&mut self, dimension: Dimension, pos: BlockPos) -> bool {
        let Some(record) = self.record_in(dimension, pos) else {
            return false;
        };

        if let Some(BlockEntity::Other { data, .. }) = self.world_mut(dimension).block_entity_mut(pos) {
            data.remove("RecordItem");
        }

        self.world_event(dimension, pos, 1005, 0, None);
        self.set_quietly(dimension, pos, BlockState::new(blocks::JUKEBOX, 0));
        self.scatter_item(dimension, pos.up(), record);

        true
    }

    pub fn insert_record(&mut self, dimension: Dimension, pos: BlockPos, record: ItemStack) {
        if let Some(BlockEntity::Other { data, .. }) = self.world_mut(dimension).block_entity_mut(pos) {
            data.set("RecordItem", record.to_nbt());
        }

        let meta = match rules().early.jukeboxes_keep_no_data {
            true => (record.id - items::RECORDS.start() + 1) as u8,
            false => 1,
        };
        self.set_quietly(dimension, pos, BlockState::new(blocks::JUKEBOX, meta));
        let sound = [0, record.id as i32][is_record(&record) as usize];
        self.world_event(dimension, pos, 1005, sound, None);
    }

    fn use_cauldron(&mut self, id: i32, pos: BlockPos, state: BlockState) -> bool {
        let dimension = self.players[&id].body.dimension;
        let level = state.meta() & 3;
        if level > 0 && self.wash(id) {
            return self.change_block(dimension, pos, state.with_meta(level - 1));
        }

        let (left, given) = match self.players[&id].inventory.held_id() {
            items::WATER_BUCKET if level < 3 => (3, items::BUCKET),
            items::GLASS_BOTTLE if level > 0 => (level - 1, items::POTION),
            _ => return rules().handling.cauldrons_take_every_click,
        };
        self.swap_held(id, ItemStack::new(given, 1, 0));

        self.change_block(dimension, pos, state.with_meta(left))
    }

    fn wash(&mut self, id: i32) -> bool {
        let Some(stack) = self.players[&id].inventory.held_item().clone() else {
            return false;
        };

        if stack.id == items::BANNER {
            let mut patterns = special::banner_patterns(&stack);
            let drawn = patterns.pop().is_some();
            if drawn {
                self.swap_held(id, special::with_patterns(&stack, patterns));
            }

            return drawn;
        }

        let mut tag = special::tag_of(&stack);
        let mut display = tag.compound("display").cloned().unwrap_or_default();
        let dyed = (298..=301).contains(&stack.id) && display.int("color").is_some();
        display.remove("color");
        tag.set("display", display);
        if dyed {
            *self.players.get_mut(&id).unwrap().inventory.held_mut() = Some(ItemStack {
                tag: Some(tag.into()),
                ..stack
            });
        }

        dyed
    }

    fn fill_numbered_pot(&mut self, id: i32, pos: BlockPos, state: BlockState) -> bool {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let held = player.inventory.held_item().as_ref();
        let number = held.and_then(|stack| {
            let plant = BlockState::new(stack.id as u16, stack.damage as u8);
            POTTED.iter().position(|known| *known == plant)
        });
        let Some(number) = number.filter(|_| state.meta() == 0) else {
            return false;
        };

        self.change_block(dimension, pos, state.with_meta(number as u8 + 1));
        self.players.get_mut(&id).unwrap().use_up_held();

        true
    }

    fn fill_pot(&mut self, id: i32, pos: BlockPos) -> bool {
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        let Some(stack) = player.inventory.held_item().clone() else {
            return false;
        };

        let plant = matches!(
            stack.id as u16,
            blocks::YELLOW_FLOWER
                | blocks::RED_FLOWER
                | blocks::CACTUS
                | blocks::BROWN_MUSHROOM
                | blocks::RED_MUSHROOM
                | blocks::SAPLING
                | blocks::DEAD_BUSH
        ) || (stack.id as u16, stack.damage) == (blocks::TALL_GRASS, 2);
        let Some(entity) = self.world_mut(dimension).block_entity_mut(pos) else {
            return false;
        };

        let BlockEntity::Other { data, .. } = entity else {
            return false;
        };

        let empty = data.get("Item").and_then(items::from_saved).is_none_or(|item| item == 0);
        if !plant || !empty {
            return false;
        }

        data.set("Item", items::to_saved(stack.id));
        data.set("Data", stack.damage as i32);
        let packet = entity.packet(pos);
        packet.into_iter().for_each(|packet| self.send_later(dimension, pos, packet));
        self.players.get_mut(&id).unwrap().use_up_held();

        true
    }

    fn lie_down(&mut self, id: i32, pos: BlockPos, state: BlockState) {
        let facing = horizontal(state.meta() & 3);
        let head = match state.meta() & 8 {
            0 => pos.side(facing),
            _ => pos,
        };
        let player = &self.players[&id];
        let dimension = player.body.dimension;
        if dimension != Dimension::Overworld {
            return self.blow_up_bed(dimension, pos, head);
        }

        if self.world(dimension).block(head).meta() & 4 != 0 {
            return self.deny_sleep(id, "This bed is occupied");
        }

        let gap = player.body.pos - head.corner();
        let far = gap.x.abs() > 3.0 || gap.y.abs() > 2.0 || gap.z.abs() > 3.0;
        let night = self.is_night() || self.level.thundering;
        if !night {
            return self.deny_sleep(id, "You can only sleep at night");
        }

        if far {
            return;
        }

        if !rules().olden.beds_bring_nightmares && self.monsters_lurk(dimension, head) {
            return self.deny_sleep(id, "You may not rest now, there are monsters nearby");
        }

        if refused!(self, "bed_enter", id, Spot(dimension, head)) {
            return;
        }

        let block = self.world(dimension).block(head);
        self.set_quietly(dimension, head, block.with_meta(block.meta() | 4));
        let player = self.players.get_mut(&id).unwrap();
        player.sleeping = Some(head);
        player.sleep_ticks = 0;
        player.body.pos = head.corner() + Vec3::new(0.5, 0.6875, 0.5);
        self.send_viewers(id, true, wire().use_bed(id, head));
    }

    fn deny_sleep(&self, id: i32, excuse: &str) {
        if !rules().early.beds_speak_for_themselves {
            self.players[&id].tell(excuse);
        }
    }

    fn monsters_lurk(&self, dimension: Dimension, bed: BlockPos) -> bool {
        let corner = bed.corner();
        let near = Aabb::new(corner, corner).grown(8.0, 5.0, 8.0);

        self.entities.values().any(|entity| {
            let hostile = entity.mob().is_some_and(|mob| mob.info().hostile);
            hostile && entity.body.dimension == dimension && entity.body.aabb().intersects(&near)
        })
    }

    fn blow_up_bed(&mut self, dimension: Dimension, pos: BlockPos, head: BlockPos) {
        self.set_quietly(dimension, pos, BlockState::AIR);
        self.set_quietly(dimension, head, BlockState::AIR);
        self.explode(super::explosion::Blast {
            dimension,
            spot: head.center(),
            power: 5.0,
            fire: true,
            breaks: true,
            source: None,
            by: None,
        });
    }

    pub fn bed_exit(&mut self, bed: BlockPos) -> Option<Vec3> {
        self.load_now(Dimension::Overworld, bed.chunk(), 1);
        let world = self.world(Dimension::Overworld);
        let state = world.block(bed);
        if state.id() != blocks::BED {
            return None;
        }

        let (toes_x, _, toes_z) = horizontal(state.meta() & 3).offset();
        let mut spots = (0..18).map(|idx| {
            let half = idx / 9;
            bed.offset(idx / 3 % 3 - 1 - toes_x * half, 0, idx % 3 - 1 - toes_z * half)
        });
        let open = |pos: &BlockPos| {
            let clear = |pos: BlockPos| !world.block(pos).blocks_movement() && !world.block(pos).is_liquid();
            world.is_solid_top(pos.down()) && clear(*pos) && clear(pos.up())
        };

        spots.find(open).map(|spot| spot.corner() + Vec3::new(0.5, 0.1, 0.5))
    }

    pub fn beside_bed(&mut self, bed: BlockPos) -> Vec3 {
        self.bed_exit(bed).unwrap_or(bed.corner() + Vec3::new(0.5, 1.1, 0.5))
    }

    pub fn write_sign(&mut self, id: i32, pos: BlockPos, lines: [String; 4]) {
        let player = self.players.get_mut(&id).unwrap();
        if player.open_sign.take() != Some(pos) {
            return;
        }

        let dimension = player.body.dimension;
        let lines = lines.map(|line| text::strip(&text::plain_from_json(&line)).chars().take(50).collect::<String>());
        if !matches!(self.world(dimension).block(pos).id(), blocks::STANDING_SIGN | blocks::WALL_SIGN) {
            return;
        }

        let reply = fire!(self, "sign", id, Spot(dimension, pos), strings_tag(&lines));
        if reply.as_ref().is_some_and(Tag::is_refusal) {
            return;
        }

        let changed: Vec<&str> = reply.iter().flat_map(Tag::as_list).filter_map(Tag::as_str).collect();
        let lines = std::array::from_fn(|idx| text::json(changed.get(idx).copied().unwrap_or(&lines[idx])));
        let sign = BlockEntity::Sign(lines);
        let packet = sign.packet(pos);
        self.world_mut(dimension).set_block_entity(pos, sign);
        packet.into_iter().for_each(|packet| self.send_later(dimension, pos, packet));
    }

    pub fn plugin_message(&mut self, id: i32, channel: &str, data: &[u8]) {
        let mut reader = PacketReader::new(data);
        match channel {
            "MC|ItemName" => {
                let name = reader.string(255).unwrap_or_default();
                self.rename_in_anvil(id, &name);
            }
            "MC|BEdit" | "MC|BSign" => {
                if let Ok(Some(book)) = reader.slot() {
                    self.write_book(id, &book, channel == "MC|BSign");
                }
            }
            "MC|TrSel" => {
                if let Ok(index) = reader.i32() {
                    self.select_trade(id, index);
                }
            }
            "MC|Beacon" => {
                if let (Ok(primary), Ok(secondary)) = (reader.i32(), reader.i32()) {
                    self.set_beacon(id, primary, secondary);
                }
            }
            "MC|AdvCdm" => {
                self.edit_command_block(id, &mut reader);
            }
            _ => self.hear_channel(id, channel, data),
        }
    }

    fn hear_channel(&mut self, id: i32, channel: &str, data: &[u8]) {
        let channels = &mut self.players.get_mut(&id).unwrap().custom.channels;
        let names = String::from_utf8_lossy(data);
        let names = names.split('\0').filter(|name| !name.is_empty()).map(str::to_string);
        match channel {
            "REGISTER" => channels.extend(names),
            "UNREGISTER" => names.for_each(|name| {
                channels.remove(&name);
            }),
            _ => {
                self.ask("person.message", values![id, channel, data.to_vec()]);
            }
        }
    }

    fn write_book(&mut self, id: i32, book: &ItemStack, sign: bool) {
        let player = self.players.get_mut(&id).unwrap();
        let author = player.profile.name.clone();
        let slot = player.inventory.held;
        let Some(mut held) = player.inventory.held_item().clone().filter(|held| held.id == items::WRITABLE_BOOK) else {
            return;
        };

        let before = held.clone();
        let Some(written) = book.tag.as_ref() else {
            return;
        };

        let pages = written.list("pages").iter().filter_map(Tag::as_str).take(50).map(|page| {
            let page: String = page.chars().take(256).collect();
            Tag::String(match sign && !rules().plain_texts {
                true => text::json(&page),
                false => page,
            })
        });
        let mut tag = held.tag.as_deref().cloned().unwrap_or_default();
        tag.set("pages", pages.collect::<Vec<_>>());
        if sign {
            let title: String = written.string("title").unwrap_or("Book").chars().take(16).collect();
            tag.set("title", title);
            tag.set("author", author);
            held.id = items::WRITTEN_BOOK;
        }

        held.tag = Some(tag.into());
        let reply = fire!(self, "book", id, slot as i32, &before, &held, sign);
        match self.altered(reply, Some(held)) {
            Ok(book) => self.players.get_mut(&id).unwrap().inventory.slots[slot] = book,
            Err(()) => self.resend_held(id),
        }
    }
}
