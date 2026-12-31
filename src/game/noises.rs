use super::Game;
use super::mob::{ELDER, Mob, MobKind};
use super::movement::in_water;
use crate::data::blocks::{self, BlockState};
use crate::random::Random;
use crate::version::{rules, wire};
use crate::world::World;
use crate::world::position::{BlockPos, Vec3};

const HORSES: [&str; 5] = [
    "horse",
    "horse.donkey",
    "horse.donkey",
    "horse.zombie",
    "horse.skeleton",
];
const WEAK_WOLF: f32 = 10.0;

struct Voice {
    idle: &'static str,
    hurt: &'static str,
    death: &'static str,
    step: &'static str,
    volume: f32,
}

const SILENT: Voice = Voice {
    idle: "",
    hurt: "",
    death: "",
    step: "",
    volume: 1.0,
};

fn voice_of(kind: MobKind) -> Voice {
    let (idle, hurt, death, step) = match kind {
        MobKind::Creeper => ("", "creeper.say", "creeper.death", ""),
        MobKind::Skeleton => ("skeleton.say", "skeleton.hurt", "skeleton.death", "skeleton.step"),
        MobKind::Spider | MobKind::CaveSpider => ("spider.say", "spider.say", "spider.death", "spider.step"),
        MobKind::Zombie => ("zombie.say", "zombie.hurt", "zombie.death", "zombie.step"),
        MobKind::PigZombie => ("zombiepig.zpig", "zombiepig.zpighurt", "zombiepig.zpigdeath", "zombie.step"),
        MobKind::Enderman => ("endermen.idle", "endermen.hit", "endermen.death", ""),
        MobKind::Blaze => ("blaze.breathe", "blaze.hit", "blaze.death", ""),
        MobKind::Ghast => ("ghast.moan", "ghast.scream", "ghast.death", ""),
        MobKind::Silverfish | MobKind::Endermite => ("silverfish.say", "silverfish.hit", "silverfish.kill", ""),
        MobKind::Witch if rules().wild.witches_cackle => ("witch.idle", "witch.hurt", "witch.death", ""),
        MobKind::Pig => ("pig.say", "pig.say", "pig.death", "pig.step"),
        MobKind::Sheep => ("sheep.say", "sheep.say", "sheep.say", "sheep.step"),
        MobKind::Cow | MobKind::Mooshroom => ("cow.say", "cow.hurt", "cow.hurt", "cow.step"),
        MobKind::Chicken => ("chicken.say", "chicken.hurt", "chicken.hurt", "chicken.step"),
        MobKind::Wolf => ("wolf.bark", "wolf.hurt", "wolf.death", "wolf.step"),
        MobKind::Ocelot => ("cat.meow", "cat.hitt", "cat.hitt", ""),
        MobKind::IronGolem => ("", "irongolem.hit", "irongolem.death", "irongolem.walk"),
        MobKind::Villager => ("villager.idle", "villager.hit", "villager.death", ""),
        MobKind::Rabbit => ("rabbit.idle", "rabbit.hurt", "rabbit.death", ""),
        MobKind::Bat => ("bat.idle", "bat.hurt", "bat.death", ""),
        MobKind::Dragon => ("enderdragon.growl", "enderdragon.hit", "", ""),
        MobKind::Wither => ("wither.idle", "wither.hurt", "wither.death", ""),
        _ => return SILENT,
    };
    let volume = match kind {
        MobKind::Ghast => 10.0,
        MobKind::Dragon => 5.0,
        MobKind::Cow | MobKind::Mooshroom | MobKind::Wolf | MobKind::Ocelot => 0.4,
        MobKind::Bat => 0.1,
        _ => 1.0,
    };

    Voice {
        idle,
        hurt,
        death,
        step,
        volume,
    }
}

fn idle_name(mob: &Mob, health: f32, random: &mut Random) -> &'static str {
    let tame = mob.owner.is_some();
    match mob.kind {
        MobKind::Wolf if mob.target.is_some() && !tame => "wolf.growl",
        MobKind::Wolf if random.below(3) > 0 => "wolf.bark",
        MobKind::Wolf if tame && health < WEAK_WOLF => "wolf.whine",
        MobKind::Wolf => "wolf.panting",
        MobKind::Ocelot if !tame => "",
        MobKind::Ocelot if mob.love > 0 => "cat.purr",
        MobKind::Ocelot if random.below(4) == 0 => "cat.purreow",
        MobKind::Enderman if mob.target.is_some() => "endermen.scream",
        _ => voice_of(mob.kind).idle,
    }
}

fn guardian_name(mob: &Mob, wet: bool, event: &str) -> String {
    let event = [event, "idle"][(event == "say") as usize];

    match (wet, mob.variant == ELDER) {
        (false, _) => format!("guardian.land.{event}"),
        (true, true) => format!("guardian.elder.{event}"),
        (true, false) => format!("guardian.{event}"),
    }
}

fn slime_size(mob: &Mob) -> &'static str {
    ["small", "big"][(mob.size > 1) as usize]
}

fn talk_pause(kind: MobKind) -> i32 {
    match kind {
        MobKind::Horse => 400,
        MobKind::Guardian => 160,
        MobKind::Squid | MobKind::IronGolem | MobKind::SnowMan => 120,
        _ if kind.is_animal() => 120,
        _ => 80,
    }
}

fn floor_under(world: &World, pos: Vec3) -> BlockState {
    let spot = BlockPos::containing(pos.raised(-0.2));
    let (floor, below) = (world.block(spot), world.block(spot.down()));

    match floor.is_air() && (below.is_fence() || below.is_fence_gate() || below.id() == blocks::COBBLESTONE_WALL) {
        true => below,
        false => floor,
    }
}

fn water_speed(moved: Vec3) -> f32 {
    ((moved.x * moved.x + moved.z * moved.z) * 0.2 + moved.y * moved.y).sqrt() as f32
}

impl Game {
    pub fn wobble(&mut self, spread: f32) -> f32 {
        1.0 + (self.random.float() - self.random.float()) * spread
    }

    pub fn voice(&mut self, target: i32, event: &str) {
        let body = self.body(target).unwrap();
        if body.silent {
            return;
        }

        let (dimension, pos) = (body.dimension, body.pos);
        let wet = in_water(self.world(dimension), body);
        let pitch = self.wobble(0.2);
        let health = self.living(target).map_or(0.0, |living| living.health);
        let Some(mob) = self.entities.get(&target).and_then(|entity| entity.mob()) else {
            return self.player_sound(target, &format!("game.player.{event}"), 1.0, pitch);
        };

        let voice = voice_of(mob.kind);
        let (name, volume) = match (mob.kind, &mob.horse) {
            (MobKind::Slime | MobKind::MagmaCube, _) if event == "say" => return,
            (MobKind::Slime | MobKind::MagmaCube, _) => (format!("slime.{}", slime_size(mob)), 0.4 * mob.size as f32),
            (MobKind::Guardian, _) => (guardian_name(mob, wet, event), 1.0),
            (_, Some(horse)) => {
                let event = ["death", "hit", "idle"][match event {
                    "death" => 0,
                    "hurt" => 1,
                    _ => 2,
                }];
                (format!("{}.{event}", HORSES[horse.breed as usize % HORSES.len()]), 0.8)
            }
            _ if event == "say" => (idle_name(mob, health, &mut self.random).to_string(), voice.volume),
            _ => ([voice.hurt, voice.death][(event == "death") as usize].to_string(), voice.volume),
        };
        let youth = [0.0, 0.5][mob.is_baby() as usize];
        if !name.is_empty() {
            self.sound(dimension, pos, &format!("mob.{name}"), volume, pitch + youth);
        }
    }

    pub fn chatter(&mut self, id: i32) {
        let roll = self.random.below(1000);
        let mob = self.mob_of(id);
        let speaks = roll < mob.quiet;
        mob.quiet += 1;
        if speaks {
            mob.quiet = -talk_pause(mob.kind);
            self.voice(id, "say");
        }

        let mob = self.mob_of(id);
        let snarls = mob.grudge == 1;
        mob.grudge = (mob.grudge - 1).max(0);
        if snarls {
            let pitch = self.wobble(0.2);
            let body = &self.entities[&id].body;
            self.sound(body.dimension, body.pos, "mob.zombiepig.zpigangry", 2.0, pitch * 1.8);
        }
    }

    pub fn hold_grudge(&mut self, id: i32) {
        let delay = self.random.below(40) + 1;
        let mob = self.mob_of(id);
        if mob.kind == MobKind::PigZombie && mob.target.is_some() {
            mob.grudge = delay;
        }
    }

    pub fn bounce_sound(&mut self, id: i32, landing: bool) {
        let mob = self.entities[&id].mob().unwrap();
        let lands = mob.size > 2 || mob.kind == MobKind::MagmaCube;
        let leaps = mob.size > 1 || !rules().wild.tiny_slimes_hop_quietly;
        if !mob.is_slime() || ![leaps, lands][landing as usize] {
            return;
        }

        let base = ["slime", "magmacube"][(mob.kind == MobKind::MagmaCube) as usize];
        let (name, volume) = (format!("mob.{base}.{}", slime_size(mob)), 0.4 * mob.size as f32);
        let pitch = self.wobble(0.2);
        let body = &self.entities[&id].body;
        self.sound(body.dimension, body.pos, &name, volume, [pitch * 0.8, pitch / 0.8][landing as usize]);
    }

    fn player_sound(&self, id: i32, name: &str, volume: f32, pitch: f32) {
        let body = self.body(id).unwrap();
        let except = (!rules().handling.hears_own_noises).then_some(id);
        self.sound_except(body.dimension, body.pos, name, volume, pitch, except);
    }

    fn manner(&self, id: i32) -> &'static str {
        let mob = self.entities.get(&id).and_then(|entity| entity.mob());
        let floats = |kind| matches!(kind, MobKind::Slime | MobKind::MagmaCube | MobKind::Ghast);

        match mob {
            None if self.entities.contains_key(&id) => "neutral",
            None => "player",
            Some(mob) if mob.info().hostile && !floats(mob.kind) => "hostile",
            Some(_) => "neutral",
        }
    }

    pub fn splash_down(&mut self, id: i32, moved: Vec3) -> bool {
        let body = self.body(id).unwrap();
        let wet = in_water(self.world(body.dimension), body);
        let entered = wet && !body.was_wet && body.age > 1;
        let is_player = self.players.contains_key(&id);
        let body = self.body_mut(id).unwrap();
        body.was_wet = wet;
        body.push_motion |= entered && !is_player;
        if entered {
            self.water_sound(id, "swim.splash", (water_speed(moved) * 0.2).min(1.0));
        }

        wet
    }

    pub fn footsteps(&mut self, id: i32, moved: Vec3) {
        let mob = self.entities.get(&id).and_then(|entity| entity.mob()).map(|mob| mob.kind);
        let sneaks = self.players.get(&id).is_some_and(|player| player.sneaking && player.body.on_ground);
        let floats = matches!(
            mob,
            Some(MobKind::Bat | MobKind::Squid | MobKind::Silverfish | MobKind::Endermite | MobKind::Guardian)
        );
        let wet = self.splash_down(id, moved);
        let body = self.body(id).unwrap();
        let world = self.world(body.dimension);
        let (floor, on_top) = (floor_under(world, body.pos), world.block(body.block()));
        let climbs = floor.is_climbable();
        let distance = [moved.horizontal(), moved.length_squared().sqrt()][climbs as usize] as f32 * 0.6;
        if floats || sneaks {
            return;
        }

        let touches = body.on_ground && !rules().olden.ore_needs_a_step;
        let body = self.body_mut(id).unwrap();
        body.walked += distance;
        let steps = body.walked > body.next_step && !floor.is_air();
        if touches || steps {
            self.light_underfoot(id);
        }

        if !steps {
            return;
        }

        let body = self.body_mut(id).unwrap();
        body.next_step = body.walked.floor() + 1.0;
        self.wear_crops(id);
        if wet {
            self.water_sound(id, "swim", (water_speed(moved) * 0.35).min(1.0));
        }

        let snowy = on_top.id() == blocks::SNOW_LAYER;
        if snowy || !floor.is_liquid() {
            self.step_sound(id, mob, [floor, on_top][snowy as usize]);
        }
    }

    fn step_sound(&mut self, id: i32, mob: Option<MobKind>, floor: BlockState) {
        let own = mob.map_or("", |kind| voice_of(kind).step);
        let steed = mob == Some(MobKind::Horse);
        let ground = floor.noise();
        let (name, volume, pitch) = match own {
            _ if steed => {
                (["mob.horse.soft", "mob.horse.wood"][(ground.step == "step.wood") as usize].into(), 0.15, 1.0)
            }
            "irongolem.walk" => (format!("mob.{own}"), 1.0, 1.0),
            name if name.is_empty() || !rules().wild.own_footsteps => {
                (ground.step.to_string(), ground.volume * 0.15, ground.pitch)
            }
            _ => (format!("mob.{own}"), 0.15, 1.0),
        };
        if mob.is_none() {
            return self.player_sound(id, &name, volume, pitch);
        }

        let body = self.body(id).unwrap();
        self.sound(body.dimension, body.pos, &name, volume, pitch);
    }

    fn water_sound(&mut self, id: i32, event: &str, volume: f32) {
        let pitch = self.wobble(0.4);
        let name = format!("game.{}.{event}", self.manner(id));

        self.player_sound(id, &name, volume, pitch);
    }

    pub fn landing_sound(&mut self, id: i32, amount: f32) {
        let size = ["small", "big"][(amount > 4.0) as usize];
        let name = format!("game.{}.hurt.fall.{size}", self.manner(id));
        self.player_sound(id, &name, 1.0, 1.0);
        let body = self.body(id).unwrap();
        let floor = floor_under(self.world(body.dimension), body.pos);
        if !floor.is_air() {
            let ground = floor.noise();
            self.player_sound(id, ground.step, ground.volume * 0.5, ground.pitch * 0.75);
        }
    }

    pub fn landing_dust(&self, id: i32, distance: f32) {
        let body = self.body(id).unwrap();
        let floor = floor_under(self.world(body.dimension), body.pos);
        let height = (distance - 3.0).ceil() as i32;
        if height > 0 && !floor.is_air() {
            self.send_near(body.dimension, body.pos, 64.0, None, wire().landing_dust(body.pos, floor, height));
        }
    }
}
