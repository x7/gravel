use crate::data::effects;
use crate::random::Random;

pub type Bite = (u8, u8, i32);

pub struct Strike {
    pub weapon: f32,
    pub strength: i32,
    pub weakness: i32,
    pub sharpness: i32,
    pub fitting: i32,
    pub critical: bool,
}

pub struct Protection {
    pub general: Shield,
    pub fire: Shield,
    pub fall: Shield,
    pub blast: Shield,
    pub projectile: Shield,
}

#[derive(Clone, Copy)]
pub struct Shield {
    pub factor: f32,
    pub times: i32,
}

impl Shield {
    const fn new(factor: f32, times: i32) -> Self {
        Shield { factor, times }
    }

    pub fn points(self, level: i32) -> i32 {
        let base = (6 + level * level) as f32 / 3.0;

        (base * self.factor).floor() as i32 * self.times
    }
}

pub const PROTECTION: Protection = Protection {
    general: Shield::new(0.75, 1),
    fire: Shield::new(1.25, 1),
    fall: Shield::new(2.5, 1),
    blast: Shield::new(1.5, 1),
    projectile: Shield::new(1.5, 1),
};

pub const STRONG_PROTECTION: Protection = Protection {
    general: Shield::new(1.5, 1),
    fire: Shield::new(1.5, 1),
    fall: Shield::new(1.5, 2),
    blast: Shield::new(1.5, 1),
    projectile: Shield::new(1.5, 1),
};

pub struct Fight {
    pub protection: Protection,
    pub armor_perks: bool,
    pub strike: fn(&Strike, &mut Random) -> (f32, f32),
    pub whole_hearts: bool,
    pub hurt_zombies_rage: bool,
    pub blasts_hit_back: bool,
    pub regeneration_every: i32,
    pub instant_health: f32,
    pub healing_tires: f32,
    pub golden_apple: &'static [Bite],
    pub enchanted_apple: &'static [Bite],
}

pub const MODERN: Fight = Fight {
    protection: PROTECTION,
    armor_perks: true,
    strike: modern_strike,
    whole_hearts: false,
    hurt_zombies_rage: false,
    blasts_hit_back: true,
    regeneration_every: 50,
    instant_health: 4.0,
    healing_tires: 3.0,
    golden_apple: &[(effects::REGENERATION, 1, 100), (effects::ABSORPTION, 0, 2400)],
    enchanted_apple: &[
        (effects::REGENERATION, 4, 600),
        (effects::RESISTANCE, 0, 6000),
        (effects::FIRE_RESISTANCE, 0, 6000),
        (effects::ABSORPTION, 0, 2400),
    ],
};

fn modern_strike(strike: &Strike, _random: &mut Random) -> (f32, f32) {
    let base = (1.0 + strike.weapon - strike.weakness as f32 * 0.5).max(0.0);
    let damage = base * (1.0 + strike.strength as f32 * 1.3) * [1.0, 1.5][strike.critical as usize];

    (damage, strike.sharpness as f32 * 1.25 + strike.fitting as f32 * 2.5)
}
